use v01::ast_nodes::{Expression, Statement};
use v01::codegen::{ensure_codegen_supported, transpile_program_to_c};
use v01::lexer::lex;
use v01::parser::parse_program;
use v01::semantic_analysis::{semantic_analyze, semantic_style_warnings};

fn parse_ok(src: &str) -> v01::ast_nodes::Program {
    let tokens = lex(src).expect("lex should succeed");
    parse_program(&tokens).expect("parse should succeed")
}

fn parse_err(src: &str) -> String {
    let tokens = lex(src).expect("lex should succeed");
    parse_program(&tokens).expect_err("parse should fail")
}

fn semantic_ok(src: &str) -> v01::ast_nodes::Program {
    let program = parse_ok(src);
    semantic_analyze(&program).expect("semantic analysis should pass");
    program
}

fn semantic_err(src: &str) -> String {
    let program = parse_ok(src);
    semantic_analyze(&program).expect_err("semantic analysis should fail")
}

#[test]
fn parser_accepts_memory_declaration_place_in_and_clear() {
    let src = r#"
Memory arena = memory(8mb) on error {
    output("oom")
}

place in arena {
    new Text msg = "hello"
} on error {
    output("overflow")
}

arena.reset()
"#;
    let program = parse_ok(src);
    assert_eq!(program.statements.len(), 3);

    match &program.statements[0] {
        Statement::MemoryDecl {
            name,
            size,
            on_error,
            ..
        } => {
            assert_eq!(name, "arena");
            assert!(matches!(
                size.as_ref(),
                Expression::LiteralByteSize {
                    bytes: 8_388_608,
                    magnitude: 8,
                    unit,
                } if unit == "mb"
            ));
            assert!(on_error.is_some());
        }
        _ => panic!("expected MemoryDecl"),
    }

    match &program.statements[1] {
        Statement::PlaceIn {
            memory_name,
            on_error,
            body,
            ..
        } => {
            assert_eq!(memory_name, "arena");
            assert!(on_error.is_some());
            assert_eq!(body.statements.len(), 1);
        }
        _ => panic!("expected PlaceIn"),
    }

    assert!(matches!(
        program.statements[2],
        Statement::MemoryClear { .. }
    ));
}

#[test]
fn parser_and_formatter_cover_memory_policies_child_and_static_regions() {
    let source = r#"
Memory root_memory = memory(8kb, allow grow)
place in root_memory {
    Memory child_memory = memory.child(2kb)
}
Memory fixed_memory = memory.static(4kb)
"#;
    let program = parse_ok(source);
    semantic_analyze(&program).expect("extended Memory surface should be valid");
    let formatted = v01::formatter::format_source(source).expect("format Memory policies");
    assert!(formatted.contains("memory(8kb, allow grow)"));
    assert!(formatted.contains("memory.child(2kb)"));
    assert!(formatted.contains("memory.static(4kb)"));
}

#[test]
fn parser_rejects_removed_allow_drop_for_all_region_forms() {
    for initializer in ["memory", "memory.child", "memory.static"] {
        let source = format!("Memory region = {initializer}(1kb, allow drop)");
        let error = parse_err(&source);
        assert!(
            error.contains("SC-PARSE-166") && error.contains("'allow drop' has been removed"),
            "{error}"
        );
        assert!(v01::formatter::format_source(&source).is_err());
    }
}

#[test]
fn semantic_rejects_invalid_child_static_and_growth_combinations() {
    let child_without_parent = semantic_err("Memory child_memory = memory.child(1kb)");
    assert!(
        child_without_parent.contains("only inside 'place in <parent>"),
        "{child_without_parent}"
    );

    let growing_child = semantic_err(
        r#"
Memory root_memory = memory(8kb)
place in root_memory {
    Memory child_memory = memory.child(1kb, allow grow)
}
"#,
    );
    assert!(
        growing_child.contains("cannot use 'allow grow'"),
        "{growing_child}"
    );

    let dynamic_static_size = semantic_err(
        r#"
new ByteSize capacity = 4kb
Memory fixed_memory = memory.static(capacity)
"#,
    );
    assert!(
        dynamic_static_size.contains("compile-time ByteSize literal"),
        "{dynamic_static_size}"
    );

    let local_static = semantic_err(
        r#"
fn prepare() {
    Memory local_memory = memory.static(1kb)
}
"#,
    );
    assert!(
        local_static.contains("allowed only at program root"),
        "{local_static}"
    );
}

#[test]
fn codegen_lowers_memory_policies_to_distinct_runtime_initializers() {
    let program = semantic_ok(
        r#"
Memory root_memory = memory(8kb, allow grow)
place in root_memory {
    Memory child_memory = memory.child(2kb)
    place in child_memory {
        new Text message = concat("child", "-region")
        output(message)
    }
}
Memory fixed_memory = memory.static(4kb)
"#,
    );
    let c = transpile_program_to_c(&program);
    assert!(c.contains("sk_mem_region_init(root_memory"), "{c}");
    assert!(c.contains("sk_mem_region_init(root_memory, (size_t)root_memory_capacity, true)"));
    assert!(!c.contains("allow_drop"));
    assert!(
        c.contains("sk_mem_region_init_child(child_memory, sk_mem_current()"),
        "{c}"
    );
    assert!(c.contains("static unsigned char fixed_memory_buffer[4096]"));
    assert!(c.contains("sk_mem_region_init_external(fixed_memory"));
    assert!(c.contains("= (SkMemoryRegion**)&root_memory;"));
    assert!(c.contains("sk_mem_region_destroy(*__sk_cleanup_"));
}

#[test]
fn parser_rejects_empty_memory_size() {
    let err = parse_err("Memory arena = memory()\n");
    assert!(err.contains("SC-PARSE-166"));
}

#[test]
fn parser_rejects_place_without_body() {
    let err = parse_err("place in arena\n");
    assert!(err.contains("SC-PARSE-173"));
}

#[test]
fn parser_rejects_legacy_place_in_on_error_order() {
    let err = parse_err(
        r#"
place in arena on error {
    output("overflow")
} {
    new Text msg = "hello"
}
"#,
    );
    assert!(err.contains("SC-PARSE-172"));
    assert!(err.contains("legacy placement syntax removed"));
}

#[test]
fn semantic_allows_return_from_external_memory_place_block() {
    let src = r#"
fn build(Memory arena) Text {
    place in arena {
        new Text msg = "hello"
        return msg
    }
}
"#;
    let program = parse_ok(src);
    semantic_analyze(&program).expect("semantic analysis should pass");
}

#[test]
fn semantic_allows_local_memory_when_values_do_not_escape() {
    let src = r#"
fn warmup() Int {
    Memory scratch = memory(4mb)
    place in scratch {
        new Text msg = "hello"
        output(msg)
    } on error {
        scratch.reset()
        return 1
    }
    scratch.reset()
    return 0
}
"#;
    let program = parse_ok(src);
    semantic_analyze(&program).expect("semantic analysis should pass");
}

#[test]
fn semantic_rejects_return_from_local_memory() {
    let src = r#"
fn build() Text {
    Memory scratch = memory(4mb)
    place in scratch {
        new Text msg = "hello"
        return msg
    }
}
"#;
    let program = parse_ok(src);
    let err = semantic_analyze(&program).expect_err("semantic analysis should fail");
    assert!(err.contains("SC-SEM-061"));
    assert!(err.contains("local Memory"));
}

#[test]
fn semantic_accepts_snapshotting_local_region_text_into_struct_fields() {
    let src = r#"
struct Stored { Text text }
fn build() Int {
    Memory scratch = memory(4mb)
    new Stored result = {text = ""}
    place in scratch {
        new Text tmp = concat("hel", "lo")
        result.text = tmp
    }
    return 0
}
"#;
    let program = parse_ok(src);
    semantic_analyze(&program).expect("field snapshot uses the destination allocator");
}

#[test]
fn semantic_rejects_obvious_use_after_clear() {
    let src = r#"
fn make_frame(Memory arena) returns Text {
    place in arena {
        new Text frame = concat("hel", "lo")
        return frame
    }
}
fn render(Memory arena) Int {
    new Text frame = make_frame(arena)
    arena.reset()
    output(frame)
    return 0
}
"#;
    let program = parse_ok(src);
    let err = semantic_analyze(&program).expect_err("semantic analysis should fail");
    assert!(err.contains("SC-SEM-061"));
    assert!(err.contains("use-after-clear"));
}

#[test]
fn semantic_rejects_clear_inside_active_place_block() {
    let src = r#"
fn render(Memory frame_memory) Int {
    place in frame_memory {
        frame_memory.reset()
    }
    return 0
}
"#;
    let program = parse_ok(src);
    let err = semantic_analyze(&program).expect_err("semantic analysis should fail");
    assert!(err.contains("SC-SEM-060"));
    assert!(err.contains("forbidden in-block clear"));
}

#[test]
fn semantic_allows_nested_place_in_for_different_memories() {
    let src = r#"
fn load(Memory assets_memory, Memory scratch_memory, Path path) Text {
    place in assets_memory {
        place in scratch_memory {
            new Text preview_text = read(path)
            output(preview_text)
        } on error {
            scratch_memory.reset()
            output("scratch overflow")
        }

        new Text result_text = read(path)
        return result_text
    }
}
"#;
    let program = parse_ok(src);
    semantic_analyze(&program).expect("semantic analysis should pass");
}

#[test]
fn semantic_rejects_nested_place_in_same_memory() {
    let src = r#"
fn invalid_nested(Memory assets_memory) Int {
    place in assets_memory {
        place in assets_memory {
            new Text msg = "bad"
            output(msg)
        }
    }

    return 0
}
"#;
    let program = parse_ok(src);
    let err = semantic_analyze(&program).expect_err("semantic analysis should fail");
    assert!(err.contains("SC-SEM-060"));
    assert!(err.contains("nested place in same Memory is forbidden"));
}

#[test]
fn semantic_rejects_return_memory_handle() {
    let src = r#"
fn leak(Memory frame_memory) Memory {
    return frame_memory
}
"#;
    let program = parse_ok(src);
    let err = semantic_analyze(&program).expect_err("semantic analysis should fail");
    assert!(err.contains("SC-SEM-062"));
    assert!(err.contains("Memory"));
}

#[test]
fn semantic_rejects_memory_in_struct_field() {
    let src = r#"
struct FrameCache {
    Memory frame_memory
}
"#;
    let program = parse_ok(src);
    let err = semantic_analyze(&program).expect_err("semantic analysis should fail");
    assert!(err.contains("SC-SEM-062"));
    assert!(err.contains("struct field type"));
}

#[test]
fn semantic_rejects_memory_list_declaration() {
    let src = r#"
new Memory List arenas = []
"#;
    let program = parse_ok(src);
    let err = semantic_analyze(&program).expect_err("semantic analysis should fail");
    assert!(err.contains("SC-SEM-062"));
    assert!(err.contains("variable declaration type"));
}

#[test]
fn semantic_rejects_memory_handle_assignment_copy() {
    let src = r#"
fn mirror(Memory frame_memory, Memory scratch_memory) Int {
    frame_memory = scratch_memory
    return 0
}
"#;
    let program = parse_ok(src);
    let err = semantic_analyze(&program).expect_err("semantic analysis should fail");
    assert!(err.contains("SC-SEM-062"));
    assert!(err.contains("cannot be reassigned or copied"));
}

#[test]
fn style_warnings_prefer_memory_suffix_names() {
    let src = r#"
Memory frame = memory(4mb)

fn render(Memory arena) Int {
    return 0
}
"#;
    let program = parse_ok(src);
    let warnings = semantic_style_warnings(&program);
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("prefer '_memory' suffix")),
        "expected memory naming warning, got: {:?}",
        warnings
    );
}

#[test]
fn style_warnings_avoid_collapsed_struct_field_init_names() {
    let src = r#"
struct Scene {
    Text raw
}

fn build_scene() returns Scene {
    new Text raw = "hello"
    new Scene scene = {raw = raw}
    return scene
}
"#;
    let program = parse_ok(src);
    let warnings = semantic_style_warnings(&program);
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("avoid collapsed field init")),
        "expected collapsed field init warning, got: {:?}",
        warnings
    );
}

#[test]
fn backend_supports_memory_model_after_semantic_success() {
    let src = r#"
fn warmup(Memory arena) returns Int {
    place in arena {
        new Text msg = "hello"
        output(msg)
    }
    return 0
}
"#;
    let program = parse_ok(src);
    semantic_analyze(&program).expect("semantic analysis should pass");
    ensure_codegen_supported(&program).expect("memory backend support should pass");
    let generated = transpile_program_to_c(&program);
    assert!(generated.contains("#define SK_THREAD_LOCAL"));
    assert!(generated.contains("static SK_THREAD_LOCAL SkMemoryRegion *sk_active_region"));
    assert!(generated.contains("} SkMemoryAlignment;"));
    assert!(generated.contains("sizeof(SkMemoryAlignment)"));
    assert!(!generated.contains("max_align_t"));
    assert!(!generated.contains("static SkMemoryRegion *sk_active_region"));
}
