#[path = "../../../tests/support/mod.rs"]
mod support;
use std::{fs, path::Path};

#[test]
fn cli_formats_checks_builds_and_runs_nested_writes() {
    if support::compiler().is_none() {
        return;
    }
    let workspace = support::Workspace::new();
    fs::write(
        workspace.0.join("Skadi.toml"),
        "[package]\nname = \"nested_index\"\n[build]\nentry = \"main.skd\"\n",
    )
    .unwrap();
    fs::write(
        workspace.0.join("main.skd"),
        "new Int List List matrix=[[1,2],[3,4]]\nmatrix[0][1]=99\noutput(matrix[0][1])\n",
    )
    .unwrap();
    let binary =
        Path::new(option_env!("CARGO_BIN_EXE_skadi").unwrap_or(env!("CARGO_BIN_EXE_skadi-cli")));
    for args in [
        &["format"][..],
        &["format", "--check"],
        &["check"],
        &["build"],
        &["run"],
        &["quick-run", "main.skd"],
    ] {
        let output = support::execute(binary, &workspace.0, args, "");
        assert!(output.status.success(), "{args:?}: {output:?}");
        if args[0] == "run" || args[0] == "quick-run" {
            assert!(
                String::from_utf8_lossy(&output.stdout)
                    .lines()
                    .any(|line| line.trim() == "99"),
                "{output:?}"
            );
        }
    }
    assert!(
        fs::read_to_string(workspace.0.join("main.skd"))
            .unwrap()
            .contains("matrix[0][1] = 99")
    );
}
