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

const LOOP_CONTROL_PROGRAM: &str = "label ErrorCode { Ok = 0 Bad = 1 }\ndanger fn read_value(Int x) returns Int {\n    if x == 2 {\n        return error Bad\n    }\n    return x\n}\nfn total_continue() returns Int {\n    new Int sum = 0\n    new Int i = 0\n    while i < 4 {\n        new Int value = read_value(i) on error {\n            i = i + 1\n            continue\n        }\n        sum = sum + value\n        i = i + 1\n    }\n    return sum\n}\nfn total_break() returns Int {\n    new Int sum = 0\n    new Int i = 0\n    while i < 4 {\n        new Int value = read_value(i) on error {\n            break\n        }\n        sum = sum + value\n        i = i + 1\n    }\n    return sum\n}\noutput(total_continue())\noutput(total_break())\n";

#[test]
fn fallible_declaration_handlers_allow_loop_control() {
    support::frontend(LOOP_CONTROL_PROGRAM).unwrap();
    run(&unicode(LOOP_CONTROL_PROGRAM), &["4", "1"]);
}

#[test]
fn fallible_declaration_loop_control_works_on_legacy_backend() {
    run(&support::generate(LOOP_CONTROL_PROGRAM), &["4", "1"]);
}

#[test]
fn owned_target_cleanup_survives_continue() {
    let source = "label ErrorCode { Ok = 0 Bad = 1 }\ndanger fn read_text(Int x) returns Text {\n    if x == 1 {\n        return error Bad\n    }\n    return concat(\"v\", to_text(x))\n}\nfn total_len() returns Int {\n    new Int sum = 0\n    new Int i = 0\n    while i < 3 {\n        new Text value = read_text(i) on error {\n            i = i + 1\n            continue\n        }\n        sum = sum + len(value)\n        i = i + 1\n    }\n    return sum\n}\noutput(total_len())\n";
    let c = unicode(source);
    run(&c, &["4"]);
}

#[test]
fn nested_loop_control_does_not_terminate_the_handler() {
    let source = "label ErrorCode { Ok = 0 Bad = 1 }\ndanger fn read_value(Int x) returns Int {\n    if x == 2 {\n        return error Bad\n    }\n    return x\n}\nnew Int i = 0\nwhile i < 2 {\n    new Int value = read_value(i) on error {\n        while true {\n            continue\n        }\n    }\n    output(value)\n    i = i + 1\n}\n";
    let error = support::frontend(source).unwrap_err();
    assert!(
        error.contains("terminate with return, return error, break, or continue"),
        "{error}"
    );
}

#[test]
fn pass_still_does_not_terminate_the_handler() {
    let source = "label ErrorCode { Ok = 0 Bad = 1 }\ndanger fn read_value(Int x) returns Int {\n    if x == 2 {\n        return error Bad\n    }\n    return x\n}\nnew Int i = 0\nwhile i < 2 {\n    new Int value = read_value(i) on error {\n        pass\n    }\n    output(value)\n    i = i + 1\n}\n";
    let error = support::frontend(source).unwrap_err();
    assert!(
        error.contains("terminate with return, return error, break, or continue"),
        "{error}"
    );
}

#[test]
fn loop_control_outside_a_loop_is_still_rejected() {
    let source = "label ErrorCode { Ok = 0 Bad = 1 }\ndanger fn read_value(Int x) returns Int {\n    if x == 2 {\n        return error Bad\n    }\n    return x\n}\nnew Int value = read_value(0) on error {\n    continue\n}\noutput(value)\n";
    let error = support::frontend(source).unwrap_err();
    assert!(
        error.contains("continue") && error.contains("loop"),
        "{error}"
    );
}
