#[path = "../../../tests/support/mod.rs"]
mod support;
use std::{fs, path::Path};

#[test]
fn applied_algebra_showcase_runs_through_official_workflow() {
    let workspace = support::Workspace::new();
    fs::write(
        workspace.0.join("Skadi.toml"),
        "[package]\nname = \"algebra\"\n[build]\nentry = \"main.skd\"\n",
    )
    .unwrap();
    fs::write(
        workspace.0.join("main.skd"),
        include_str!("../../../examples/applied-algebra/main.skd"),
    )
    .unwrap();
    let binary =
        Path::new(option_env!("CARGO_BIN_EXE_skadi").unwrap_or(env!("CARGO_BIN_EXE_skadi-cli")));
    for args in [&["format"][..], &["format", "--check"], &["check"]] {
        let output = support::execute(binary, &workspace.0, args, "");
        assert!(output.status.success(), "{args:?}: {output:?}");
    }
    if support::compiler().is_some() {
        for args in [&["build"][..], &["run"], &["quick-run", "main.skd"]] {
            let output = support::execute(binary, &workspace.0, args, "");
            assert!(output.status.success(), "{args:?}: {output:?}");
            if args[0] != "build" {
                let text = String::from_utf8_lossy(&output.stdout);
                assert!(
                    text.contains("turn (deg):") && text.contains("display position:"),
                    "{text}"
                );
                assert!(text.contains("compact: 16ms | 20deg | (0.96, "), "{text}");
                assert!(text.contains("position: (0.96, "), "{text}");
            }
        }
    }
    fs::write(
        workspace.0.join("main.skd"),
        "new Duration value = duration_from_seconds(0.25)",
    )
    .unwrap();
    let output = support::execute(binary, &workspace.0, &["check"], "");
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        error.contains("SC-SEM-") && error.contains("on error"),
        "{error}"
    );
}
