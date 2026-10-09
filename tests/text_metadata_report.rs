#[path = "support/cost_probe.rs"]
mod cost_probe;
mod support;

#[test]
fn report_repeated_text_metadata_queries() {
    let Ok(phase) = std::env::var("SKADI_TEXT_COST_PHASE") else {
        return;
    };
    assert!(matches!(phase.as_str(), "before" | "after"));
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/text-metadata-report")
        .join(&phase);
    std::fs::create_dir_all(&root).unwrap();
    let cc = support::compiler().expect("native compiler for metadata report");
    let mut csv = format!("scenario,n,opt,result,{}\n", cost_probe::METRICS.join(","));
    for flags in [vec![], vec!["-O2"]] {
        for n in [32, 128, 512] {
            for scenario in ["value", "view", "element", "slice"] {
                let payload = "x".repeat(n);
                let setup = match scenario {
                    "value" => "fn query(Text text) returns Int { return len(text) }".to_string(),
                    "view" => {
                        "fn query(view Text text) returns Int { return len(text) }".to_string()
                    }
                    _ => String::new(),
                };
                let operation = match scenario {
                    "value" => "sum = sum + query(text)",
                    "view" => "sum = sum + query(view text)",
                    "element" => "sum = sum + len(words[0])",
                    _ => "new Text part = slice(words[0], 0, 1)\nsum = sum + len(part)",
                };
                let mut source = format!(
                    "{}{setup}\nnew Text text = \"{payload}\"\nnew Text List words = [text]\ncost_reset()\nnew Int sum = 0\nnew Int i = 0\nwhile i < {n} {{ {operation}\ni = i + 1 }}\ncost_end()\noutput(sum)\n",
                    cost_probe::DECLARATIONS
                );
                for index in 0..10 {
                    source.push_str(&format!("output(cost_read({index}))\n"));
                }
                let c = cost_probe::instrument(&support::generate(&source));
                assert_eq!(
                    c.contains("SkTextArgument"),
                    phase == "after",
                    "phase must match compiler"
                );
                let workspace = support::Workspace::new();
                let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
                let output = support::execute(&exe, &workspace.0, &[], "");
                assert!(
                    output.status.success(),
                    "{}",
                    String::from_utf8_lossy(&output.stderr)
                );
                let stdout = String::from_utf8(output.stdout).unwrap();
                let lines: Vec<_> = stdout.lines().collect();
                assert_eq!(lines.len(), 11);
                assert_eq!(
                    lines[0],
                    (if scenario == "slice" { n } else { n * n }).to_string()
                );
                let opt = if flags.is_empty() { "O0" } else { "O2" };
                csv.push_str(&format!("{scenario},{n},{opt},{}\n", lines.join(",")));
                std::fs::write(root.join(format!("{scenario}-{n}-{opt}.c")), c).unwrap();
            }
        }
    }
    std::fs::write(root.join("report.csv"), csv).unwrap();
    let version = std::process::Command::new(&cc)
        .arg("--version")
        .output()
        .unwrap();
    std::fs::write(
        root.join("environment.txt"),
        String::from_utf8_lossy(&version.stdout).as_ref(),
    )
    .unwrap();
}
