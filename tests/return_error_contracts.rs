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
fn ok_cannot_be_returned_as_an_error() {
    let source = "label ErrorCode { Ok = 0 Bad = 1 }\ndanger fn fail() returns Int {\n    return error Ok\n}\nnew Int value = 0\nvalue = fail() on error { output(\"unexpected\") }\noutput(value)\n";
    let error = support::frontend(source).unwrap_err();
    assert!(
        error.contains("ErrorCode value 0 is the success status"),
        "{error}"
    );
}

#[test]
fn qualified_ok_is_also_rejected() {
    let source = "label ErrorCode { Ok = 0 Bad = 1 }\ndanger fn fail() returns Int {\n    return error ErrorCode.Ok\n}\nnew Int value = 0\nvalue = fail() on error { output(\"unexpected\") }\noutput(value)\n";
    let error = support::frontend(source).unwrap_err();
    assert!(
        error.contains("ErrorCode value 0 is the success status"),
        "{error}"
    );
}

#[test]
fn nonzero_error_still_reaches_the_handler() {
    let source = "label ErrorCode { Ok = 0 Bad = 1 }\ndanger fn fail() returns Int {\n    return error Bad\n}\nnew Int value = 42\nvalue = fail() on error { output(\"caught\") }\noutput(value)\n";
    let c = unicode(source);
    run(&c, &["caught", "42"]);
}
