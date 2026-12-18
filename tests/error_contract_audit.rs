mod support;

use v01::codegen::transpile_unicode_program_to_c_with_options;
use v01::lexer::lex;
use v01::parser::parse_program;

fn unicode(source: &str) -> Result<String, String> {
    let program = parse_program(&lex(source).unwrap()).unwrap();
    transpile_unicode_program_to_c_with_options(&program, Default::default())
        .map(|output| output.c_code)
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

const HEADER: &str =
    "label ErrorCode { Ok = 0 Bad = 1 }\ndanger fn make() returns Int {\n    return error Bad\n}\n";

#[test]
fn fallible_declaration_requires_a_direct_danger_call() {
    let source =
        format!("{HEADER}new Int value = make() + 1 on error {{ return 1 }}\noutput(value)\n");
    let error = unicode(&source).unwrap_err();
    assert!(error.contains("direct danger fn call"), "{error}");
}

#[test]
fn field_assignment_preserves_the_old_value_on_failure() {
    let source = format!(
        "{HEADER}struct Box {{ Int value }}\nnew Box box = {{value = 42}}\nbox.value = make() on error {{ output(\"caught\") }}\noutput(box.value)\n"
    );
    let c = unicode(&source).unwrap_or_else(|error| panic!("{error}"));
    run(&c, &["caught", "42"]);
}

#[test]
fn index_assignment_rejects_on_error_with_a_clear_diagnostic() {
    let source =
        format!("{HEADER}new Int List values = [0]\nvalues[0] = make() on error {{ pass }}\n");
    let tokens = lex(&source).unwrap();
    let error = parse_program(&tokens).unwrap_err();
    assert!(
        error.contains("indexed assignment does not accept 'on error'"),
        "{error}"
    );
}

#[test]
fn error_info_can_be_passed_to_an_ordinary_function() {
    let source = "fn report(ErrorInfo failure) {\n    output(failure.reason == ErrorReason.NotFound)\n}\nnew Text value = \"old\"\nvalue = read(\"missing.txt\") on error failure {\n    report(failure)\n}\noutput(value)\n";
    let c = unicode(source).unwrap_or_else(|error| panic!("{error}"));
    run(&c, &["true", "old"]);
}

#[test]
fn constant_cannot_be_initialized_by_a_fallible_operation() {
    let source =
        format!("{HEADER}constant Int value = make() on error {{ return 1 }}\noutput(value)\n");
    let error = unicode(&source).unwrap_err();
    assert!(
        error.contains("constant cannot be initialized by an operation that may fail"),
        "{error}"
    );
}

#[test]
fn specialized_forms_accept_named_handlers() {
    let source = "Memory region = memory(64b) on error failure { return 1 }\nplace in region {\n    new Int value = 1\n} on error failure { pass }\n";
    let _ = unicode(source).unwrap_or_else(|error| panic!("{error}"));
}
