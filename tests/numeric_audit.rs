mod support;

use v01::codegen::transpile_unicode_program_to_c_with_options;
use v01::lexer::lex;
use v01::parser::parse_program;

fn unicode(source: &str) -> Result<String, String> {
    let program = parse_program(&lex(source).unwrap()).unwrap();
    transpile_unicode_program_to_c_with_options(&program, Default::default()).map(|output| output.c_code)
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
fn percent_points_to_mod_instead_of_unknown_type() {
    let error = unicode("output(7 % 2)\n").unwrap_err();
    assert!(error.contains("use 'mod' for the remainder"), "{error}");
    assert!(!error.contains("Unknown"), "{error}");
}

#[test]
fn div_and_mod_truncate_toward_zero() {
    let source = "output(-7 div 2, \"|\", -7 mod 2, \"|\", 7 mod -2)\n";
    run(&unicode(source).unwrap_or_else(|error| panic!("{error}")), &["-3|-1|1"]);
}
