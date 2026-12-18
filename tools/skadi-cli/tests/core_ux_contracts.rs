#[path = "../../../tests/support/mod.rs"]
mod support;
use std::{fs, path::Path};
fn cli() -> &'static Path {
    Path::new(option_env!("CARGO_BIN_EXE_skadi").unwrap_or(env!("CARGO_BIN_EXE_skadi-cli")))
}
fn project() -> support::Workspace {
    let workspace = support::Workspace::new();
    fs::write(
        workspace.0.join("Skadi.toml"),
        "[package]\nname = \"core_ux\"\n[build]\nentry = \"main.skd\"\n",
    )
    .unwrap();
    workspace
}
#[test]
fn subcommand_help_prints_usage_without_creating_projects() {
    let workspace = support::Workspace::new();
    for args in [
        &["new", "--help"][..],
        &["check", "--help"],
        &["build", "--help"],
        &["format", "--help"],
    ] {
        let output = support::execute(cli(), &workspace.0, args, "");
        assert!(output.status.success(), "{args:?}: {output:?}");
        assert!(
            String::from_utf8_lossy(&output.stdout).contains("skadi <command> [args]"),
            "{args:?}: {output:?}"
        );
    }
    assert!(!workspace.0.join("--help").exists());
}

#[test]
fn list_main_reset_and_ordinary_clear_share_the_official_workflow() {
    let workspace = project();
    fs::write(
        workspace.0.join("main.skd"),
        r#"
struct Counter {
    Int value
    fn clear() { my.value = 0 }
}
fn main() returns Int {
    new Text List words = ["cat", "dog"]
    output(words)
    Memory scratch = memory(2kb)
    place in scratch { output(concat("region", " used")) }
    scratch.reset()
    new Counter counter = {value = 9}
    counter.clear()
    output(counter.value)
    return 0
}
"#,
    )
    .unwrap();
    for args in [&["format"][..], &["format", "--check"], &["check"]] {
        let output = support::execute(cli(), &workspace.0, args, "");
        assert!(output.status.success(), "{args:?}: {output:?}");
    }
    if support::compiler().is_none() {
        return;
    }
    for args in [&["build"][..], &["run"], &["quick-run", "main.skd"]] {
        let output = support::execute(cli(), &workspace.0, args, "");
        assert!(output.status.success(), "{args:?}: {output:?}");
        if args[0] != "build" {
            let text = String::from_utf8_lossy(&output.stdout);
            assert!(
                text.contains("[\"cat\", \"dog\"]") && text.contains("region used"),
                "{text}"
            );
        }
    }
}
#[test]
fn cli_rejects_mixed_main_explicit_main_and_old_memory_clear() {
    let workspace = project();
    for (source, message) in [
        ("output(1)\nfn main() { pass }", "cannot be mixed"),
        ("fn main() { main() }", "cannot be called explicitly"),
        (
            "Memory scratch = memory(1kb)\nscratch.clear()",
            "Memory.reset()",
        ),
    ] {
        fs::write(workspace.0.join("main.skd"), source).unwrap();
        let output = support::execute(cli(), &workspace.0, &["check"], "");
        assert!(!output.status.success());
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(
            error.contains("SC-SEM-040") && error.contains(message),
            "{error}"
        );
    }
}
#[test]
fn imported_initialization_cannot_bypass_main_mode_and_reports_its_file() {
    let workspace = project();
    fs::write(
        workspace.0.join("module.skd"),
        "output(\"hidden init\")\nfn helper() { pass }\n",
    )
    .unwrap();
    fs::write(
        workspace.0.join("main.skd"),
        "import \"./module.skd\"\nfn main() { pass }\n",
    )
    .unwrap();
    let output = support::execute(cli(), &workspace.0, &["check"], "");
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        error.contains("SC-SEM-040")
            && error.contains("module.skd")
            && error.contains("cannot be mixed"),
        "{error}"
    );
}
