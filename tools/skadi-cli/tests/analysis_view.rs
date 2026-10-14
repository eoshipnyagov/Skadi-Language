#[path = "../../../tests/support/mod.rs"]
mod support;
use std::{fs, path::Path};

#[test]
fn analyze_reports_advisory_view_hint_in_text_and_json_without_changing_check() {
    let workspace = support::Workspace::new();
    fs::write(
        workspace.0.join("Skadi.toml"),
        "[package]\nname = \"view_advice\"\n[build]\nentry = \"main.skd\"\n",
    )
    .unwrap();
    fs::write(workspace.0.join("main.skd"), "fn total(Int List values) returns Int {\nnew Int result = 0\niterate values as value { result = result + value }\nreturn result\n}\nnew Int List values = [1, 2]\noutput(total(values))").unwrap();
    let binary =
        Path::new(option_env!("CARGO_BIN_EXE_skadi").unwrap_or(env!("CARGO_BIN_EXE_skadi-cli")));
    for args in [&["check"][..], &["analyze"], &["analyze", "--json"]] {
        let output = support::execute(binary, &workspace.0, args, "");
        assert!(output.status.success(), "{output:?}");
        let stdout = String::from_utf8(output.stdout).unwrap();
        if args.contains(&"--json") {
            let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
            assert_eq!(report["schema"], "skadi.analysis.v1");
            assert_eq!(report["ok"], true);
            let fact = report["facts"]
                .as_array()
                .unwrap()
                .iter()
                .find(|fact| fact["code"] == "SC-AN-401")
                .unwrap();
            assert_eq!(fact["kind"], "read_only_list_parameter");
            assert_eq!(fact["subject"]["name"], "values");
            assert!(
                fact["action"]
                    .as_str()
                    .unwrap()
                    .contains("view Int List values")
            );
        } else if args[0] == "analyze" {
            assert!(stdout.contains("SC-AN-401") && stdout.contains("view Int List values"));
        }
    }
}
