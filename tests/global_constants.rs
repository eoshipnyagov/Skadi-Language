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
fn top_level_scalar_constants_are_readable_from_functions() {
    let source = "constant Int base = 10\nfn doubled() returns Int {\n    return base * 2\n}\noutput(doubled())\n";
    support::frontend(source).unwrap();
    run(&unicode(source), &["20"]);
}

#[test]
fn top_level_bool_and_float_constants_are_readable_from_functions() {
    let source = "constant Float scale = 2.5\nconstant Bool ready = true\nfn value() returns Float {\n    if ready {\n        return scale\n    }\n    return 0.0\n}\noutput(value())\n";
    support::frontend(source).unwrap();
    run(&unicode(source), &["2.500000"]);
}
