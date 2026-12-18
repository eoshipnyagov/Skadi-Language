mod support;

fn parse(source: &str) -> v01::ast_nodes::Program {
    v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap()
}
fn generate(source: &str) -> String {
    v01::codegen::transpile_unicode_carrier_slice(&parse(source), Default::default())
        .unwrap_or_else(|error| panic!("{error}\n{source}"))
}
fn checked(c: &str) -> String {
    let c = support::check_heap_allocations_at_exit(c).replace("if (sk_test_allocations)","if (sk_test_allocations || sk_temp_current || sk_text_readers || sk_mem_current() || __sku_pending())");
    format!(
        "static int __sku_pending(void);\n{c}\nstatic int __sku_pending(void) {{ return sk_unicode_failure.kind != SK_UNICODE_FAILURE_NONE; }}\n"
    )
}
fn run_c(c: &str, lines: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(
            &cc,
            c,
            &workspace.0,
            &[
                opt,
                "-Werror=implicit-function-declaration",
                "-Werror=incompatible-pointer-types",
                "-Werror=discarded-qualifiers",
            ],
        )
        .unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), lines);
    }
}
fn run(source: &str, lines: &[&str]) {
    run_c(&checked(&generate(source)), lines);
}

#[test]
fn methods_read_rebind_fields_and_return_independent_utf8_nul_text() {
    run(
        r#"
struct Row {
    Text name
    Int count
    fn get() returns Text { return my.name }
    fn set(Text value) { my.name = value
        my.count = my.count + 1 }
}
new Row row = {name = "Я\0中", count = 0}
new Text saved = row.get()
row.set(concat("new", " value"))
output(saved, "|", row.get(), "|", row.count)
"#,
        &["Я\0中|new value|1"],
    );
}

#[test]
fn read_only_and_transitively_read_only_methods_use_const_receivers() {
    let source = r#"
struct Row {
    Text name
    fn first() returns Int { return my.second() }
    fn second() returns Int { return len(my.name) }
    fn change() { my.name = "new" }
}
fn size(view Row row) returns Int { return row.first() }
constant Row row = {name = "Я中"}
output(size(view row), "|", row.first())
"#;
    let c = generate(source);
    assert!(c.contains("const SkUnicodeRecord_0 *"));
    assert!(c.contains("SkUnicodeRecord_0 *"));
    run_c(&checked(&c), &["2|2"]);
}

#[test]
fn recursive_methods_forward_declarations_and_type_scoped_names_work() {
    run(
        r#"
struct First {
    Text name
    fn get() returns Text { return my.name }
    fn sum(Int n) returns Int {
        if n == 0 { return 0 }
        return n + my.sum(n - 1)
    }
}
struct Second { Text name fn get() returns Text { return concat(my.name, "!") } }
new First first = {name = "first"}
new Second second = {name = "second"}
output(first.get(), "|", second.get(), "|", first.sum(5))
"#,
        &["first|second!|15"],
    );
}

#[test]
fn method_arguments_capture_text_before_later_receiver_mutation() {
    run(
        r#"
struct Row {
    Text name
    fn change() returns Text { my.name = concat("new", " value")
        return "tail" }
    fn combine(Text first, Text second) returns Text { return concat(first, second) }
}
new Row row = {name = concat("old", " value")}
output(row.combine(row.name, row.change()), "|", row.name)
"#,
        &["old valuetail|new value"],
    );
}

#[test]
fn methods_return_lists_records_paths_and_copy_whole_receiver() {
    run(
        r#"
struct Item {
    Text name
    Text List names
    Path directory
    Path List paths
    fn names_copy() returns Text List { return my.names }
    fn paths_copy() returns Path List { return my.paths }
    fn path() returns Path { return fs.join(my.directory, "file") }
    fn copy() returns Item { return my }
    fn replace(Text name) { my.name = name }
}
new Item item = {name = "old", names = ["Я", "中"], directory = "root", paths = ["one", "two"]}
new Item saved = item.copy()
item.replace("new")
new Text List names = item.names_copy()
names[0] = "changed"
new Text List original = item.names
new Path List paths = item.paths_copy()
paths[0] = "changed"
new Path List original_paths = item.paths
output(saved.name, "|", item.name, "|", original[0], "|", original_paths[0])
new Path result = item.path()
output(len(result))
output(len([item.path()]))
"#,
        &["old|new|Я|one", "9", "1"],
    );
}

#[test]
fn nested_records_methods_and_borrows_preserve_value_semantics() {
    run(
        r#"
struct Inner { Text name fn get() returns Text { return my.name } }
struct Outer {
    Inner inner
    fn read() returns Text { new Inner item = my.inner
        return item.get() }
    fn replace(Text text) { new Inner item = {name = text}
        my.inner = item }
}
fn update(edit Outer value) { value.replace("updated") }
new Inner child = {name = "original"}
new Outer outer = {inner = child}
new Outer copy = outer
update(edit outer)
output(copy.read(), "|", outer.read())
"#,
        &["original|updated"],
    );
}

#[test]
fn danger_methods_preserve_target_but_do_not_roll_back_receiver_edits() {
    run(
        r#"
label ErrorCode { Ok = 0 Failed = 7 }
struct Row {
    Text name
    danger fn change(Bool fail) returns Text {
        my.name = "changed"
        new Text data = concat("Я", "\0中")
        if fail { return error ErrorCode.Failed }
        return data
    }
}
new Row row = {name = "initial"}
new Text saved = "old"
saved = row.change(true) on error { output("caught") }
output(saved, "|", row.name)
new Text value = row.change(false) on error { return 1 }
output(value)
row.change(false) on error { return 2 }
"#,
        &["caught", "old|changed", "Я\0中"],
    );
}

#[test]
fn self_method_error_calls_restore_outer_handler_and_cleanup() {
    run(
        r#"
label ErrorCode { Ok = 0 Failed = 1 }
struct Row {
    Text name
    danger fn first() returns Text {
        new Text data = my.second() on error { return error ErrorCode.Failed }
        return data
    }
    danger fn second() returns Text {
        new Text prepared = concat(my.name, "!")
        return error ErrorCode.Failed
    }
}
new Row row = {name = "Я"}
new Text saved = "old"
saved = row.first() on error { output("caught") }
output(saved)
"#,
        &["caught", "old"],
    );
}

#[test]
fn region_receiver_rebinding_keeps_destination_and_escaping_results_survive_clear() {
    run(
        r#"
struct Row {
    Text name
    fn get() returns Text { return my.name }
    fn set(Text text) { my.name = text }
}
Memory arena = memory(32kb)
new Row outer = {name = "old"}
new Text saved = "old"
place in arena {
    new Row inside = {name = concat("Я", "中")}
    inside.set("🙂")
    outer.set(inside.get())
    saved = inside.get()
} on error { return 1 }
arena.reset()
output(outer.get(), "|", saved)
"#,
        &["🙂|🙂"],
    );
}

#[test]
fn readonly_method_metadata_access_has_no_allocation_or_text_rescan() {
    let c = generate(
        r#"
struct Row {
    Text name
    fn bytes() returns Int { return len(my.name) }
    fn test(Int n) returns Int { new Int result = 0
        new Int i = 0
        while i < n { result = result + my.bytes()
            i++ }
        return result }
}
new Row row = {name = "Я中🙂"}
output(row.test(1000))
"#,
    )
    .replace(
        "void *allocation = sk_alloc_bytes_in(region, bytes);",
        "abort();\nvoid *allocation = sk_alloc_bytes_in(region, bytes);",
    );
    assert!(!c[c.find("bool __sku_").unwrap()..].contains("strlen("));
    run_c(&checked(&c), &["3000"]);
}

#[test]
fn readonly_hidden_fields_remain_private_and_mutating_calls_are_rejected() {
    for source in [
        "struct Row { Text name fn set() { my.name = \"new\" } }\nfn inspect(view Row row) { row.set() }",
        "struct Row { Text name fn first() { my.second() } fn second() { my.name = \"new\" } }\nfn inspect(view Row row) { row.first() }",
        "struct Row { Text name fn set() { my.name = \"new\" } }\nconstant Row row = {name = \"old\"}\nrow.set()",
        "struct Row { Text name fn get() returns Text { return my.name } }\nnew Row row = {name = \"old\"}\nrow.missing()",
        "struct Row { hide Text name fn get() returns Text { return my.name } }\nnew Row row = {name = \"old\"}\noutput(row.name)",
    ] {
        let error =
            v01::codegen::transpile_unicode_carrier_slice(&parse(source), Default::default())
                .unwrap_err();
        assert!(
            error.contains("Semantic error") && error.contains("SC-SEM-"),
            "{error}"
        );
    }
}

#[test]
fn hidden_fields_and_whole_receiver_edit_use_the_shared_borrow_contract() {
    run(
        r#"
struct Row {
    hide Text name
    fn get() returns Text { return my.name }
    fn replace(Text text) { my.name = text }
}
fn update(edit Row row, Text value) { new Row next = {name = value}
    row = next
    row.replace(value) }
new Row row = {name = "old"}
new Text saved = row.get()
update(edit row, "Я\0中")
output(saved, "|", row.get())
"#,
        &["old|Я\0中"],
    );
}

#[test]
fn method_allocation_failures_keep_destination_and_unwind_nested_calls() {
    let source = r#"
label ErrorCode { Ok = 0 Failed = 1 }
struct Row {
    Text name
    Text List names
    fn prepare(Text first, Text second) returns Text List {
        new Text combined = concat(first, second)
        new Text List values = [combined, my.name]
        return values
    }
    danger fn result() returns Text List {
        return my.prepare(concat("Я", "中"), concat("a", "b"))
    }
}
new Row row = {name = "original", names = []}
new Text List saved = ["old"]
saved = row.result() on error { output("caught") }
output(saved[0], "|", row.name)
"#;
    // Start fault injection after the pre-existing destination has been created.
    let c = generate(source).replace(
        "static void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
        "static size_t __sku_budget;\nstatic bool __sku_inject;\nstatic void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
    ).replace(
        "void *allocation = sk_alloc_bytes_in(region, bytes);",
        "if (__sku_inject) { if (!__sku_budget) { if (region) region->failed = true; return NULL; } --__sku_budget; }\nvoid *allocation = sk_alloc_bytes_in(region, bytes);",
    ).replace(
        "int main(void) {",
        "int main(int argc, char **argv) {\n__sku_budget = argc > 1 ? (size_t)strtoull(argv[1],NULL,10) : 0;",
    );
    // The action boundary is identifiable without pinning temporary identifiers.
    let boundary = c.rfind("{ SkUnicodeFailure ").unwrap();
    let c = format!("{}__sku_inject = true;\n{}", &c[..boundary], &c[boundary..]);
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &checked(&c), &workspace.0, &[opt]).unwrap();
        let mut failures = 0;
        let mut success = false;
        for budget in 0..32 {
            let budget = budget.to_string();
            let output = support::execute(&exe, &workspace.0, &[&budget], "");
            if String::from_utf8_lossy(&output.stdout).trim() == "Я中ab|original" {
                support::assert_lines(&output, &["Я中ab|original"]);
                success = true;
                break;
            }
            failures += 1;
            support::assert_lines(&output, &["caught", "old|original"]);
        }
        assert!(
            success && failures >= 5,
            "insufficient nested method fault coverage"
        );
    }
}

#[test]
fn failure_of_receiver_field_rebinding_preserves_old_field() {
    run(
        r#"
label ErrorCode { Ok = 0 Failed = 1 }
struct Row {
    Text name
    danger fn replace(Text value) { my.name = value
        return }
    fn get() returns Text { return my.name }
}
Memory arena = memory(1b)
place in arena {
    new Row row = {name = "old"}
    row.replace("cannot fit") on error { output("caught") }
    output(row.name)
} on error { output("wrong handler") }
"#,
        &["caught", "old"],
    );
}

#[test]
fn methods_forward_file_borrows_and_preserve_unicode_results() {
    let c = checked(&generate(
        r#"
struct Reader {
    Text prefix
    fn read(edit File file) returns Text {
        new Text contents = file.read_all() on error { return "failed" }
        return concat(my.prefix, contents)
    }
}
new File writer = fs.open("data", FileMode.Write) on error { return 1 }
writer.write("Я\0中") on error { return 2 }
writer.close() on error { return 3 }
new File file = fs.open("data", FileMode.Read) on error { return 4 }
new Reader reader = {prefix = "prefix:"}
output(reader.read(edit file))
file.close() on error { return 5 }
"#,
    ));
    run_c(&c, &["prefix:Я\0中"]);
}

#[test]
fn restored_method_values_use_unicode_and_legacy_reference_abi_stays_distinct() {
    run(
        "struct Row { Symbol List values fn get() returns Symbol List { return my.values } }\nnew Row row = {values = [\"Я\"]}\nnew Symbol List values = row.get()\noutput(values[0])",
        &["Я"],
    );
    run(
        "struct Row { Text name fn get() returns Char { return 'a' } }\nnew Row row = {name = \"old\"}\noutput(row.get())",
        &["a"],
    );
    let source = "struct Row { Text name fn get() returns Text { return my.name } }\nnew Row row = {name = \"old\"}\noutput(row.get())";
    let program = parse(source);
    v01::semantic_analysis::semantic_analyze(&program).unwrap();
    let legacy = v01::codegen::transpile_program_to_c(&program);
    let new = generate(source);
    assert!(legacy.contains("Row_get("));
    assert!(!new.contains("Row_get("));
    assert!(new.contains("const SkUnicodeRecord_0 *"));
    for source in [
        "struct Row { Symbol List values fn get() returns Symbol List { return my.values } }",
        "struct Row { Text name fn get() returns Char { return 'a' } }",
    ] {
        let c = v01::codegen::transpile_unicode_carrier_slice(&parse(source), Default::default())
            .unwrap();
        assert!(c.contains("const SkUnicodeRecord_0 *"));
    }
}

#[test]
fn formatted_methods_and_backend_reserved_names_keep_the_same_behavior() {
    let source = r#"
struct Row {
    Text NULL
    fn errno(Text stdin) returns Text { return concat(my.NULL, stdin) }
    fn get() returns Text { return my.NULL }
}
fn observe(view Row row) returns Text { return row.get() }
new Row value = {NULL = "Я"}
output(observe(view value), "|", value.errno("中"))
"#;
    run(source, &["Я|Я中"]);
    let formatted = v01::formatter::format_source(source).unwrap();
    run(&formatted, &["Я|Я中"]);
}
