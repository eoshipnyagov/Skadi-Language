#[path = "../../../tests/support/mod.rs"]
mod support;
use std::{fs, path::Path};

#[test]
fn checked_receive_declarations_work_in_projects_single_files_and_imports() {
    let cli =
        Path::new(option_env!("CARGO_BIN_EXE_skadi").unwrap_or(env!("CARGO_BIN_EXE_skadi-cli")));
    let work = support::Workspace::new();
    fs::write(
        work.0.join("skadi.toml"),
        "[package]\nname = \"checked_channel\"\n[build]\nentry = \"main.skd\"\n",
    )
    .unwrap();
    fs::write(
        work.0.join("helper.skd"),
        r#"
fn take(Channel(Int) queue) returns Int {
    new Int result = queue.receive_for(0ns) on error failure {
        output(timed_out, "|", failure.reason == ErrorReason.TimedOut)
        return 7
    }
    return result
}
"#,
    )
    .unwrap();
    fs::write(
        work.0.join("main.skd"),
        r#"
import "./helper.skd" as helper
Channel(Int) messages = channel(1)
messages.send(42)
new Int value = messages.receive_for(0ns) on error { return 1 }
output(value)
output(helper.take(messages))
"#,
    )
    .unwrap();
    for args in [&["format"][..], &["format", "--check"], &["check"]] {
        let result = support::execute(cli, &work.0, args, "");
        assert!(result.status.success(), "{args:?}: {result:?}");
    }
    if support::compiler().is_some() {
        for args in [&["build"][..], &["run"], &["quick-run", "main.skd"]] {
            let result = support::execute(cli, &work.0, args, "");
            assert!(result.status.success(), "{args:?}: {result:?}");
            if args[0] != "build" {
                assert!(
                    String::from_utf8_lossy(&result.stdout)
                        .replace("\r\n", "\n")
                        .contains("42\ntrue|true\n7\n"),
                    "{result:?}"
                );
            }
        }
    }
    fs::write(work.0.join("main.skd"),"Channel(Int) queue=channel(1)\nnew Text value=queue.receive_for(0ns) on error { return 1 }\n").unwrap();
    let result = support::execute(cli, &work.0, &["check"], "");
    let error = String::from_utf8_lossy(&result.stderr);
    assert!(
        !result.status.success()
            && error.contains("SC-SEM-")
            && error.contains("type mismatch in declaration"),
        "{result:?}"
    );
}
