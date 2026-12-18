mod support;

use v01::codegen::transpile_unicode_program_to_c_with_options;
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

fn run_failure(c: &str, code: &str) {
    let Some(cc) = support::compiler() else {
        return;
    };
    let workspace = support::Workspace::new();
    let exe =
        support::build(&cc, c, &workspace.0, &["-O2"]).unwrap_or_else(|error| panic!("{error}"));
    let run = support::execute(&exe, &workspace.0, &[], "");
    assert!(!run.status.success(), "expected {code}");
    assert!(
        String::from_utf8_lossy(&run.stderr).contains(code),
        "{run:?}"
    );
}

const READ_WRITE: &str = r#"
new Color c = color(10, 20, 30, 40)
output(c.r, "|", c.g, "|", c.b, "|", c.a)
c.r = 200
c.a = 0
output(c.r, "|", c.a)
new Color copy = c
copy.g = 255
output(c.g, "|", copy.g)
"#;

const READ_WRITE_EQUALITY: &str = r#"
new Color c = color(10, 20, 30, 40)
new Color copy = c
copy.g = 255
output(c.g, "|", copy.g)
output(c == copy)
"#;

#[test]
fn color_channels_read_and_write_on_unicode_backend() {
    run(&unicode(READ_WRITE), &["10|20|30|40", "200|0", "20|255"]);
}

#[test]
fn color_equality_still_compares_fields() {
    run(&unicode(READ_WRITE_EQUALITY), &["20|255", "false"]);
}

#[test]
fn color_channels_read_and_write_on_legacy_backend() {
    run(
        &support::generate(READ_WRITE),
        &["10|20|30|40", "200|0", "20|255"],
    );
}

#[test]
fn color_channel_assignment_rejects_out_of_range_on_both_backends() {
    let source = "new Color c = color(1, 2, 3, 4)\nc.r = 300\noutput(c.r)\n";
    run_failure(&unicode(source), "SC-RT-330");
    run_failure(&support::generate(source), "SC-RT-330");
}

#[test]
fn color_channel_values_match_construction_on_both_backends() {
    let source = "new Color c = color(255, 128, 0, 7)\noutput(c.r + c.g + c.b + c.a)\n";
    run(&unicode(source), &["390"]);
    run(&support::generate(source), &["390"]);
}

#[test]
fn color_fields_are_int_and_checked_by_semantics() {
    support::frontend("new Color c = Color.red\nnew Int r = c.r\nc.r = 5\n").unwrap();

    let float = support::frontend("new Color c = Color.red\nc.r = 1.5\n").unwrap_err();
    assert!(float.contains("cannot assign Float to Int"), "{float}");

    let unknown = support::frontend("new Color c = Color.red\nnew Int x = c.x\n").unwrap_err();
    assert!(unknown.contains("unknown field"), "{unknown}");
}
