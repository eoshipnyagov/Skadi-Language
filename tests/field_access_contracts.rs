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

#[test]
fn call_result_fields_are_read_as_values() {
    let source = "struct Point {\n    Int x\n    Int y\n}\nfn make() returns Point {\n    return {x = 7, y = 9}\n}\noutput(make().x)\noutput(make().y + 1)\n";
    support::frontend(source).unwrap();
    run(&unicode(source), &["7", "10"]);
}

#[test]
fn builtin_value_fields_are_read_from_call_results() {
    let source = "fn vec() returns Vec2 {\n    return {x = 1.5, y = 2.5}\n}\noutput(vec().x)\n";
    support::frontend(source).unwrap();
    run(&unicode(source), &["1.500000"]);
}

#[test]
fn owning_struct_temporaries_require_a_named_value() {
    let error = support::frontend(
        "struct Payload {\n    Text name\n    Int size\n}\nfn payload() returns Payload {\n    return {name = \"x\", size = 1}\n}\noutput(payload().size)\n",
    )
    .unwrap_err();
    assert!(
        error.contains("read-only and limited to value-only types"),
        "{error}"
    );
}

#[test]
fn hidden_fields_stay_hidden_through_temporaries() {
    let error = support::frontend(
        "struct Secret {\n    hide Int token\n}\nfn make() returns Secret {\n    return {token = 1}\n}\noutput(make().token)\n",
    )
    .unwrap_err();
    assert!(error.contains("is hidden"), "{error}");
}

#[test]
fn writing_to_a_call_result_is_not_an_expression_place() {
    let source = "struct Point {\n    Int x\n}\nfn make() returns Point {\n    return {x = 7}\n}\nmake().x = 1\n";
    let tokens = lex(source).unwrap();
    assert!(parse_program(&tokens).is_err());
}

#[test]
fn formatter_preserves_call_result_field_access() {
    let formatted = format_source("output(make().x)\n").unwrap();
    assert!(formatted.contains("output(make().x)"), "{formatted}");
}
