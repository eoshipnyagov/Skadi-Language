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
    let exe = support::build(&cc, c, &workspace.0, &["-O2"])
        .unwrap_or_else(|error| panic!("{error}"));
    support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
}

#[test]
fn void_functions_accept_bare_return() {
    let source = "fn early(Int x) {\n    if x > 0 {\n        return\n    }\n    output(\"after\")\n}\nearly(1)\nearly(0)\nreturn 0\n";
    support::frontend(source).unwrap();
    run(&unicode(source), &["after"]);
    run(&support::generate(source), &["after"]);
}

#[test]
fn void_main_accepts_bare_return() {
    let source = "fn main() {\n    output(1)\n    return\n}\n";
    support::frontend(source).unwrap();
    run(&unicode(source), &["1"]);
}

#[test]
fn void_functions_reject_value_return() {
    let error = support::frontend("fn bad(Int x) {\n    return x\n}\nbad(1)\n").unwrap_err();
    assert!(error.contains("does not produce a value"), "{error}");
}

#[test]
fn void_call_cannot_be_used_as_a_value() {
    let error = support::frontend(
        "fn announce(Int value) {\n    output(value)\n}\nnew Int saved = announce(1)\n",
    )
    .unwrap_err();
    assert!(error.contains("cannot assign NoValue"), "{error}");
}

#[test]
fn value_functions_reject_bare_return() {
    let error = support::frontend(
        "fn bad(Int x) returns Int {\n    if x > 0 {\n        return\n    }\n    return x\n}\nbad(1)\n",
    )
    .unwrap_err();
    assert!(error.contains("must return a value"), "{error}");
}

#[test]
fn void_methods_accept_bare_return() {
    let source = "struct Counter {\n    Int value\n    fn freeze() {\n        if my.value > 0 {\n            return\n        }\n        my.value = 0\n    }\n}\nnew Counter counter = {value = 5}\ncounter.freeze()\noutput(counter.value)\n";
    support::frontend(source).unwrap();
    run(&unicode(source), &["5"]);
}
