#[path = "../../../tests/support/mod.rs"]
mod support;
use std::{fs, path::Path};

#[test]
fn canonical_cli_checks_formats_and_runs_checked_write_and_rejects_old_status_style() {
    let workspace = support::Workspace::new();
    fs::write(
        workspace.0.join("Skadi.toml"),
        "[package]\nname = \"checked_write\"\n[build]\nentry = \"main.skd\"\n",
    )
    .unwrap();
    fs::write(workspace.0.join("main.skd"), "write(\"payload.bin\",\"hello\\0world\") on error{return 1}\nwrite(\"missing-parent/file\",\"fail\") on error{output(\"caught\")}\nnew Text value=read(\"payload.bin\") on error{return 2}\noutput(len(value))\n").unwrap();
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
                let stdout = String::from_utf8_lossy(&output.stdout);
                assert!(stdout.lines().any(|line| line == "caught"), "{output:?}");
                assert!(stdout.lines().any(|line| line == "11"), "{output:?}");
                assert_eq!(
                    fs::read(workspace.0.join("payload.bin")).unwrap(),
                    b"hello\0world"
                );
            }
        }
    }
    for (source, wording) in [
        ("new Int status = write(\"file\", \"data\")", "on error"),
        (
            "new Int status = write(\"file\", \"data\") on error { return 1 }",
            "does not return a value",
        ),
    ] {
        fs::write(workspace.0.join("main.skd"), source).unwrap();
        let output = support::execute(binary, &workspace.0, &["check"], "");
        assert!(!output.status.success());
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(
            error.contains("SC-SEM-") && error.contains(wording),
            "{error}"
        );
    }
}
