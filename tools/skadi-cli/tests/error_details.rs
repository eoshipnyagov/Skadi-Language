#[path = "../../../tests/support/mod.rs"]
mod support;
use std::{fs, path::Path};

fn cli() -> &'static Path {
    Path::new(option_env!("CARGO_BIN_EXE_skadi").unwrap_or(env!("CARGO_BIN_EXE_skadi-cli")))
}

#[test]
fn named_error_handlers_use_the_official_project_and_single_file_workflow() {
    let work = support::Workspace::new();
    fs::write(
        work.0.join("Skadi.toml"),
        "[package]\nname = \"errors\"\n[build]\nentry = \"main.skd\"\n",
    )
    .unwrap();
    fs::write(
        work.0.join("main.skd"),
        r#"
new Text value = "kept"
value = read("missing.txt") on error failure {
    if failure.reason == ErrorReason.NotFound { output("missing file") }
    output(failure)
}
output(value)
"#,
    )
    .unwrap();
    for args in [&["format"][..], &["format", "--check"], &["check"]] {
        let output = support::execute(cli(), &work.0, args, "");
        assert!(output.status.success(), "{args:?}: {output:?}");
    }
    if support::compiler().is_none() {
        return;
    }
    for args in [&["build"][..], &["run"], &["quick-run", "main.skd"]] {
        let output = support::execute(cli(), &work.0, args, "");
        assert!(output.status.success(), "{args:?}: {output:?}");
        if args[0] != "build" {
            let text = String::from_utf8_lossy(&output.stdout);
            assert!(
                text.contains("missing file")
                    && text.contains("NotFound: file or directory not found")
                    && text.contains("kept"),
                "{text}"
            );
        }
    }
}

#[test]
fn invalid_error_binding_is_reported_by_the_frontend_not_the_c_compiler() {
    let work = support::Workspace::new();
    fs::write(
        work.0.join("main.skd"),
        "write(\"x\",\"x\") on error failure { failure = 1 }",
    )
    .unwrap();
    let output = support::execute(cli(), &work.0, &["quick-run", "main.skd"], "");
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        error.contains("SC-SEM-") && error.contains("constant"),
        "{error}"
    );
}

#[test]
fn imported_handlers_keep_user_error_identity_and_local_binding_names() {
    let work = support::Workspace::new();
    fs::write(
        work.0.join("helper.skd"),
        r#"
label ErrorCode { Ok = 0
InvalidInput = 1 }
danger fn reject() returns Int { return error InvalidInput }
fn report() {
    new Int value = 7
    value = reject() on error failure {
        output(failure.matches(ErrorCode.InvalidInput))
    }
    output(value)
}
"#,
    )
    .unwrap();
    fs::write(
        work.0.join("main.skd"),
        "import \"./helper.skd\" as helper\nhelper.report()\n",
    )
    .unwrap();
    if support::compiler().is_none() {
        return;
    }
    let output = support::execute(cli(), &work.0, &["quick-run", "main.skd"], "");
    assert!(output.status.success(), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stdout)
            .replace("\r\n", "\n")
            .contains("true\n7\n"),
        "{output:?}"
    );
}
