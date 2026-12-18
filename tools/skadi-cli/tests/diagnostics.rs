#[path = "../../../tests/support/mod.rs"]
mod support;

use std::fs;
use std::path::Path;

fn check_source(name: &str, source: &str) -> String {
    let cli =
        Path::new(option_env!("CARGO_BIN_EXE_skadi").unwrap_or(env!("CARGO_BIN_EXE_skadi-cli")));
    let work = support::Workspace::new();
    fs::write(
        work.0.join("Skadi.toml"),
        format!("[package]\nname = \"{name}\"\n[build]\nentry = \"main.skd\"\n"),
    )
    .unwrap();
    fs::write(work.0.join("main.skd"), source).unwrap();
    let result = support::execute(cli, &work.0, &["check"], "");
    assert!(!result.status.success(), "check unexpectedly succeeded");
    String::from_utf8_lossy(&result.stderr).into_owned()
}

#[test]
fn semantic_errors_report_line_column_and_source_file() {
    let error = check_source(
        "semantic_location",
        "new Int total = 1\noutput(total + missing_name)\n",
    );
    assert!(error.contains("Semantic error at line 2, col 1"), "{error}");
    assert!(error.contains("missing_name"), "{error}");
    assert!(
        error.contains("source:") && error.contains("main.skd:2:1"),
        "{error}"
    );
}

#[test]
fn text_plus_text_hint_points_at_concat() {
    let error = check_source("hint_text_plus", "output(\"a\" + \"b\")\n");
    assert!(error.contains("concat(left, right)"), "{error}");
    assert!(!error.contains("follow Unicode Text/Path"), "{error}");
}

#[test]
fn reserved_word_hint_is_explicit() {
    let error = check_source("hint_reserved", "new Int pass = 0\noutput(pass)\n");
    assert!(error.contains("reserved word"), "{error}");
    assert!(!error.contains("follow Unicode Text/Path"), "{error}");
}

#[test]
fn call_result_field_hint_suggests_binding() {
    let error = check_source(
        "hint_call_field",
        "struct P { Text name }\nfn make() returns P {\n    return {name = \"x\"}\n}\noutput(make().name)\n",
    );
    assert!(
        error.contains("bind the result to a named value"),
        "{error}"
    );
}

#[test]
fn fixed_width_to_int_hint_mentions_checked_conversion() {
    let error = check_source(
        "hint_i32_to_int",
        "external fn c_read() returns i32\nnew Int value = c_read()\noutput(value)\n",
    );
    assert!(error.contains("explicit checked conversion"), "{error}");
}
