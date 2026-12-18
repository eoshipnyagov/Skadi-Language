mod support;

use v01::codegen::transpile_unicode_program_to_c_with_options;
use v01::formatter::format_source;
use v01::lexer::lex;
use v01::parser::parse_program;

fn unicode(source: &str) -> String {
    let program = parse_program(&lex(source).unwrap()).unwrap();
    transpile_unicode_program_to_c_with_options(&program, Default::default())
        .map(|output| output.c_code)
        .unwrap_or_else(|error| panic!("{error}\n{source}"))
}

fn run(c: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    let workspace = support::Workspace::new();
    let exe =
        support::build(&cc, c, &workspace.0, &["-O2"]).unwrap_or_else(|error| panic!("{error}"));
    support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
}

fn long_text_list() -> String {
    let items = (1..=12)
        .map(|index| format!("\"item-number-{index}\""))
        .collect::<Vec<_>>()
        .join(", ");
    format!("new Text List parts = [{items}]\noutput(len(parts))\nreturn 0\n")
}

#[test]
fn multiline_literals_parse_and_canonicalize_to_one_line() {
    let source = "struct Point {\n    Int x\n    Int y\n}\nnew Point p = {\n    x = 1,\n    y = 2\n}\nnew Int List values = [\n    10,\n    20,\n    30\n]\noutput(p.x + p.y + values[0])\nreturn 0\n";
    support::frontend(source).unwrap();
    let formatted = format_source(source).unwrap();
    assert!(
        formatted.contains("new Point p = {x = 1, y = 2}"),
        "{formatted}"
    );
    assert!(
        formatted.contains("new Int List values = [10, 20, 30]"),
        "{formatted}"
    );
}

#[test]
fn long_literals_break_one_item_per_line_and_stay_stable() {
    let formatted = format_source(&long_text_list()).unwrap();
    assert!(
        formatted.contains("new Text List parts = [\n    \"item-number-1\","),
        "{formatted}"
    );
    assert!(
        formatted.contains("\n    \"item-number-12\"\n]"),
        "{formatted}"
    );
    assert_eq!(format_source(&formatted).unwrap(), formatted);
}

#[test]
fn literals_up_to_120_columns_stay_on_one_line() {
    let items = (1..=10)
        .map(|index| format!("\"value-{index:02}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let source = format!("new Text List parts = [{items}]\noutput(len(parts))\nreturn 0\n");
    let formatted = format_source(&source).unwrap();
    assert!(!formatted.contains("[\n"), "{formatted}");
}

#[test]
fn long_struct_literals_break_one_field_per_line() {
    let source = "new Pair pair = {left = \"first-very-long-field-value-that-crosses-the-limit\", right = \"second-very-long-field-value-that-crosses-the-limit\"}\n";
    let formatted = format_source(source).unwrap();
    assert!(formatted.contains("new Pair pair = {\n"), "{formatted}");
    assert!(
        formatted.contains("    left = \"first-very-long-field-value-that-crosses-the-limit\","),
        "{formatted}"
    );
    assert!(formatted.contains("\n}"), "{formatted}");
}

#[test]
fn multiline_literal_program_runs_on_both_backends() {
    let source = "struct Point {\n    Int x\n    Int y\n}\nnew Point p = {\n    x = 1,\n    y = 2\n}\nnew Int List values = [\n    10,\n    20,\n    30\n]\noutput(p.x + p.y + values[0])\nreturn 0\n";
    run(&unicode(source), &["13"]);
    run(&support::generate(source), &["13"]);
}
