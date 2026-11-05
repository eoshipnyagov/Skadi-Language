mod support;

fn generate(source: &str) -> String {
    let ast = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap();
    v01::codegen::transpile_unicode_program_to_c_with_options(&ast, Default::default())
        .unwrap_or_else(|error| panic!("{error}\n{source}"))
        .c_code
}

fn capacities(c: &str) -> Vec<usize> {
    assert!(!c.contains("/* SK-GUARD-FRAME "));
    c.lines()
        .filter_map(|line| line.strip_prefix("SkTempFrame "))
        .map(|line| {
            let (_, rest) = line.split_once("SkTempEntry ").unwrap();
            let (_, rest) = rest.split_once('[').unwrap();
            rest.split_once(']').unwrap().0.parse().unwrap()
        })
        .collect()
}

fn run(c: &str, lines: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    let c = support::check_heap_allocations_at_exit(c).replace(
        "if (sk_test_allocations)",
        "if (sk_test_allocations || sk_temp_current || sk_text_readers || sk_mem_current())",
    );
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), lines);
    }
}

#[test]
fn scalar_and_owned_only_work_need_no_reader_frames() {
    let c = generate(
        r#"
struct Row { Int value }
fn count(view Row List rows) returns Int {
    new Int result = 0
    iterate rows as row { result = result + row.value }
    iterate [2, 3] as value { result = result + value }
    if result == 9 and len(rows) == 2 { return result }
    return 0
}
new Row List rows = [{value = 1}, {value = 3}]
new Text literal = "only metadata is read"
output(count(view rows) + len(literal))
"#,
    );
    assert!(capacities(&c).is_empty());
    assert!(!c.contains("\nsk_temp_end(&"));
    run(&c, &["30"]);
}

#[test]
fn literal_and_variable_text_indices_do_not_register_readers() {
    let c = generate(
        r#"
fn first(view Text text, Int index) returns Symbol { return text[index] }
new Text text = concat("Я", "🙂")
new Int i = 1
new Symbol saved = text[i]
new Symbol head = text[0]
new Symbol borrowed = first(view text, i)
text = "replacement"
output(symbol_code(head), "|", symbol_code(saved), "|", symbol_code(borrowed))
"#,
    );
    // Only concat and the two output separators need reader frames.
    assert_eq!(capacities(&c), [2, 2]);
    run(&c, &["1071|128578|128578"]);
}

#[test]
fn effectful_text_index_keeps_the_original_snapshot_alive() {
    let c = generate(
        r#"
fn change_text(edit Text text) returns Int {
    text = "new"
    return 1
}
fn replace_list(edit Text List values) returns Int {
    values = ["new"]
    return 1
}
new Text text = concat("Я", "🙂")
new Symbol saved = text[change_text(edit text)]
new Text List values = ["Я🙂"]
new Symbol from_list = values[0][replace_list(edit values)]
output(symbol_code(saved), "|", symbol_code(from_list), "|", text, "|", values[0])
"#,
    );
    assert!(!capacities(&c).is_empty());
    run(&c, &["128578|128578|new|new"]);
}

#[test]
fn wide_construction_reserves_only_the_emitted_readers() {
    for width in [8, 256] {
        let fields = (0..width)
            .map(|i| format!("Int f{i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let values = (0..width)
            .map(|i| format!("f{i} = 1"))
            .collect::<Vec<_>>()
            .join(", ");
        let c = generate(&format!(
            r#"
struct Row {{ Text name
{fields}
}}
fn make() returns Row {{ return {{name = concat("a", "b"), {values}}} }}
new Row row = make()
output(len(row.name) + row.f0)
"#
        ));
        assert_eq!(capacities(&c), [2]);
        run(&c, &["3"]);
    }
}

#[test]
fn deferred_frames_preserve_nested_reads_and_unwind_before_first_guard() {
    let c = generate(
        r#"
fn compare(Text first, Text second) returns Bool { return first == second }
fn change(Text before, edit Text target) returns Bool {
    target = concat("n", "ew")
    return before == "old"
}
new Text saved = concat("o", "ld")
output(change(saved, edit saved))
Memory tiny = memory(1b)
place in tiny {
    if true and to_text(123) == saved { return 1 }
} on error { output("rhs caught") }
tiny.reset()
place in tiny {
    if compare(saved, to_text(123)) { return 1 }
} on error { output("argument caught") }
new Path List paths = ["original"]
iterate paths as path {
    paths = ["replacement"]
    when path { is "original" { output(saved, path) } else { return 1 } }
    break
}
"#,
    );
    assert!(capacities(&c).contains(&1));
    assert!(capacities(&c).contains(&2));
    run(
        &c,
        &["true", "rhs caught", "argument caught", "neworiginal"],
    );
}
