mod support;

use std::fs;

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

#[test]
fn working_and_executable_directories_are_real_directories() {
    let source = "fn probe() returns Int {\n    new Path cwd = fs.working_directory() on error { return 1 }\n    new Path exe = fs.executable_directory() on error { return 2 }\n    output(fs.is_dir(cwd))\n    output(fs.is_dir(exe))\n    output(fs.is_dir(fs.join(exe, \"..\")))\n    return 0\n}\nprobe()\n";
    let c = unicode(source).unwrap_or_else(|error| panic!("{error}"));
    run(&c, &["true", "true", "true"]);
}

#[test]
fn directory_queries_require_on_error() {
    let error = unicode("new Path cwd = fs.working_directory()\n").unwrap_err();
    assert!(error.contains("on error"), "{error}");
}

#[test]
fn executable_directory_can_be_joined_with_assets() {
    let source = "new Path exe = \"\"\nexe = fs.executable_directory() on error { return 1 }\nnew Path asset = fs.join(exe, \"assets/yard.rgba\")\noutput(fs.is_dir(fs.join(exe, \"assets\")))\n";
    let c = unicode(source).unwrap_or_else(|error| panic!("{error}"));
    run(&c, &["false"]);
}

#[test]
fn directories_preserve_non_ascii_components() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let source = "fn probe() returns Int {\n    new Path cwd = fs.working_directory() on error { return 1 }\n    new Path exe = fs.executable_directory() on error { return 2 }\n    output(fs.is_dir(cwd))\n    output(fs.is_dir(exe))\n    return 0\n}\nprobe()\n";
    let c = unicode(source).unwrap_or_else(|error| panic!("{error}"));
    let workspace = support::Workspace::new();
    let exe =
        support::build(&cc, &c, &workspace.0, &["-O2"]).unwrap_or_else(|error| panic!("{error}"));
    let nested = workspace.0.join("рабочий");
    fs::create_dir(&nested).unwrap();
    let moved = nested.join("app.exe");
    fs::copy(&exe, &moved).unwrap();
    support::assert_lines(
        &support::execute(&moved, &nested, &[], ""),
        &["true", "true"],
    );
}
