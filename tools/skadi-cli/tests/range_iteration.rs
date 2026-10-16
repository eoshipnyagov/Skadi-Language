#[path = "../../../tests/support/mod.rs"]
mod support;
use std::{fs, path::Path};

#[test]
fn range_project_uses_official_format_check_build_run_and_quick_run() {
    let workspace = support::Workspace::new();
    fs::write(
        workspace.0.join("Skadi.toml"),
        include_str!("../../../examples/range-counting/Skadi.toml"),
    )
    .unwrap();
    fs::write(
        workspace.0.join("main.skd"),
        include_str!("../../../examples/range-counting/main.skd"),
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
                    text.contains("sum: 10")
                        && text.contains("last square: 25")
                        && text.contains("tick: 1"),
                    "{text}"
                );
            }
        }
    }
    fs::write(
        workspace.0.join("main.skd"),
        "iterate range(0, 4, 0) as i { pass }",
    )
    .unwrap();
    let output = support::execute(binary, &workspace.0, &["check"], "");
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        error.contains("SC-SEM-") && error.contains("step must not be zero"),
        "{error}"
    );
}
