use v01::ast_nodes::{Expression, Statement};
use v01::codegen::{
    CodegenOptions, IntWidth, ensure_codegen_supported, ensure_codegen_supported_with_options,
    transpile_program_to_c, transpile_program_to_c_with_map,
};
use v01::formatter::format_source;
use v01::lexer::lex;
use v01::parser::parse_program;
use v01::semantic_analysis::semantic_analyze;

fn parse(source: &str) -> v01::ast_nodes::Program {
    parse_program(&lex(source).expect("lex")).expect("parse")
}

#[test]
fn parses_nested_index_expression_and_struct_value() {
    let program = parse("items[offsets[0] + 1] = {value = 42}\n");
    let Statement::IndexAssignment {
        target,
        index,
        value,
        loc,
        ..
    } = &program.statements[0]
    else {
        panic!("expected indexed assignment");
    };
    assert_eq!(target, "items");
    assert!(matches!(index.as_ref(), Expression::BinaryOp { .. }));
    assert!(matches!(
        value.as_ref(),
        Expression::StructConstruction { .. }
    ));
    assert_eq!(loc.line, 1);
}

#[test]
fn rejects_malformed_indexed_assignments() {
    for source in [
        "xs[] = 1\n",
        "xs[0 = 1\n",
        "xs[0] 1\n",
        "xs[0] =\n",
        "xs[0] += 1\n",
    ] {
        let error = parse_program(&lex(source).expect("lex")).expect_err(source);
        assert!(error.starts_with("Parse error"), "{error}");
        assert!(error.contains("SC-PARSE-"), "{error}");
    }
}

#[test]
fn accepts_element_types_and_edit_borrow() {
    let source = r#"
struct Item {
    Int value
}
fn replace_value(edit Int List values) {
    values[0] = values[1]
}
new Int List values = [1, 2]
replace_value(edit values)
new Text List names = ["old"]
names[0] = concat("ne", "w")
new Float List fractions = [0.5]
fractions[0] = 1
new u8 List bytes = [0]
bytes[0] = 255
new Item List items = [{value = 1}]
items[0] = {value = 42}
"#;
    let program = parse(source);
    semantic_analyze(&program).expect("semantic");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("sk_list_int_set(values, __sk_index, __sk_value)"));
    assert!(c.contains("sk_list_int_get(&(*values), 1)"));
    assert!(c.contains("sk_list_text_set(&names, __sk_index, __sk_value)"));
    assert!(c.contains("Item __sk_value = (Item){"));
}

#[test]
fn rejects_wrong_receivers_indexes_values_and_read_only_borrows() {
    let cases = [
        (
            "new Text text = \"abc\"\ntext[0] = 'x'\n",
            "SC-SEM-020",
            "List receiver",
        ),
        ("missing[0] = 1\n", "SC-SEM-012", "missing"),
        (
            "new Int List xs = [1]\nxs[0.5] = 2\n",
            "SC-SEM-020",
            "integer index",
        ),
        (
            "new Int List xs = [1]\nxs[true] = 2\n",
            "SC-SEM-020",
            "integer index",
        ),
        (
            "new Int List xs = [1]\nxs[0] = \"bad\"\n",
            "SC-SEM-020",
            "type mismatch",
        ),
        (
            "new Int List xs = [1]\nxs[missing] = 2\n",
            "SC-SEM-012",
            "missing",
        ),
        (
            "new Int List xs = [1]\nxs[0] = missing\n",
            "SC-SEM-012",
            "missing",
        ),
        (
            "new u8 List xs = [1]\nxs[0] = 256\n",
            "SC-SEM-020",
            "literal",
        ),
        (
            "fn replace(view Int List xs) {\n    xs[0] = 2\n}\n",
            "SC-SEM-040",
            "cannot be modified",
        ),
    ];
    for (source, code, wording) in cases {
        let error = semantic_analyze(&parse(source)).expect_err(source);
        assert!(error.contains(code), "{source}\n{error}");
        assert!(error.contains(wording), "{source}\n{error}");
    }
}

#[test]
fn permits_snapshots_and_forbids_clearing_active_regions() {
    let escape = r#"
new Text List names = ["old"]
Memory scratch = memory(1kb)
place in scratch {
    new Text temporary = concat("te", "mp")
    names[0] = temporary
}
"#;
    semantic_analyze(&parse(escape)).expect("snapshot is allocated in the destination list");
    let source = r#"
fn render(Memory scratch) {
    place in scratch {
        new Int List values = [1]
    }
}
"#;
    semantic_analyze(&parse(source)).expect("ordinary region-local list");
    let source = r#"
Memory scratch = memory(1kb)
place in scratch {
    new Int List values = [1]
    scratch.clear()
    values[0] = 3
}
"#;
    let error = semantic_analyze(&parse(source)).expect_err("must not clear an active region");
    assert!(
        error.contains("SC-SEM-060") && error.contains("in-block clear"),
        "{error}"
    );
}

#[test]
fn formats_indexed_assignment_and_round_trips() {
    let source = "new Int List xs=[1,2]\nxs[ 1+0 ]=xs[0]+3\n";
    let formatted = format_source(source).expect("format");
    assert!(formatted.contains("xs[1 + 0] = xs[0] + 3\n"), "{formatted}");
    assert_eq!(format_source(&formatted).expect("format again"), formatted);
    semantic_analyze(&parse(&formatted)).expect("formatted program");
}

#[test]
fn runtime_features_in_index_and_value_are_discovered() {
    let source = "new Text List names = [\"old\"]\nnames[len(args()) - 1] = input(\"Name: \")\n";
    let program = parse(source);
    semantic_analyze(&program).expect("semantic");
    ensure_codegen_supported(&program).expect("host");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("static SkadiList_text sk_args("));
    assert!(c.contains("sk_input("));
    assert!(c.contains("sk_list_text_set(&names, __sk_index, __sk_value)"));
}

#[test]
fn respects_configured_int_width_for_indexed_values() {
    let options = CodegenOptions {
        int_width: IntWidth::I8,
        ..Default::default()
    };
    for source in [
        "new Int List values = [0]\nvalues[0] = 128\n",
        "fn update(edit Int List values) {\n    values[0] = 128\n}\n",
    ] {
        let program = parse(source);
        semantic_analyze(&program).expect("target-independent semantics");
        let error =
            ensure_codegen_supported_with_options(&program, options).expect_err("i8 overflow");
        assert!(error.contains("SC-CG-302"), "{error}");
    }
}

#[test]
fn preserves_task_lifecycle_in_index_and_value() {
    let program = parse(
        r#"
fn choose_index() returns Int { return 0 }
fn value() returns Int { return 42 }
Task(Int) index_task = run choose_index()
Task(Int) value_task = run value()
new Int List values = [0]
values[wait index_task] = wait value_task
"#,
    );
    semantic_analyze(&program).expect("both task handles are waited");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("sk_list_int_set(&values, __sk_index, __sk_value)"));
    assert!(c.contains("sk_task_await_result"), "{c}");
}

#[test]
fn indexed_assignment_has_a_debugger_source_map_entry() {
    let program = parse("new Int List values = [1]\nvalues[0] = 2\n");
    semantic_analyze(&program).expect("semantic");
    let output = transpile_program_to_c_with_map(&program);
    let entry = output
        .source_map
        .iter()
        .find(|entry| entry.statement_kind == "index_assignment")
        .expect("indexed assignment source map");
    assert_eq!(entry.source_line, 2);
    assert!(entry.generated_end_line >= entry.generated_start_line);
}
