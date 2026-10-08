#[path = "support/cost_probe.rs"]
mod cost_probe;
mod support;

#[test]
fn report_struct_subtree_and_task_capture_costs() {
    let Ok(phase) = std::env::var("SKADI_STRUCT_COST_PHASE") else {
        return;
    };
    assert!(matches!(phase.as_str(), "before" | "after"));
    let cc = support::compiler().expect("native compiler for paired struct report");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/struct-cost-report")
        .join(&phase);
    std::fs::create_dir_all(&root).unwrap();
    let mut csv = format!("scenario,n,opt,result,{}\n", cost_probe::METRICS.join(","));
    for flags in [vec![], vec!["-O2"]] {
        let opt = if flags.is_empty() { "O0" } else { "O2" };
        for n in [32, 128, 512] {
            let payload = "x".repeat(n);
            let subtree = format!(
                "struct Leaf {{ Text value }}\nstruct Parent {{ Text payload\nLeaf leaf }}\nnew Parent item = {{payload = \"{payload}\", leaf = {{value = \"a\"}}}}\nnew Leaf changed = {{value = \"z\"}}\ncost_reset()\nnew Int i = 0\nwhile i < {n} {{ item.leaf = changed\ni = i + 1 }}\ncost_end()\noutput(len(item.payload))"
            );
            let task = format!(
                "struct Item {{ Text payload }}\nstruct Probe {{ i64 allocations\ni64 copied }}\nfn worker(Item item) returns Probe {{ if len(item.payload) != {n} {{ return {{allocations = -1, copied = -1}} }}\ncost_end()\nreturn {{allocations = cost_read(0), copied = cost_read(5)}} }}\nnew Item item = {{payload = \"{payload}\"}}\ncost_reset()\nTask(Probe) job = run worker(item)\nnew Probe result = wait job\ncost_end()\noutput(result.allocations)\noutput(result.copied)"
            );
            for (scenario, body) in [("subtree", subtree), ("task", task)] {
                let mut source = format!(
                    "{}new Int List dependency = []\n{body}\n",
                    cost_probe::DECLARATIONS
                );
                for index in 0..10 {
                    source.push_str(&format!("output(cost_read({index}))\n"));
                }
                let mut c = cost_probe::instrument(&support::generate(&source));
                assert_eq!(
                    c.contains("_parameter("),
                    phase == "after",
                    "phase must match the compiler, not relabel or overwrite baseline"
                );
                // Worker counts are thread-local; parent/worker measurement cannot race.
                c = c.replace(
                    "static int64_t cost_values[",
                    "static _Thread_local int64_t cost_values[",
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
                let result_lines = if scenario == "task" { 2 } else { 1 };
                assert_eq!(lines.len(), result_lines + 10);
                if scenario == "subtree" {
                    assert_eq!(lines[0], n.to_string());
                }
                csv.push_str(&format!(
                    "{scenario},{n},{opt},{},{}\n",
                    lines[..result_lines].join("/"),
                    lines[result_lines..].join(",")
                ));
                std::fs::write(root.join(format!("{scenario}-{n}-{opt}.c")), c).unwrap();
                std::fs::write(root.join(format!("{scenario}-{n}-{opt}.skd")), source).unwrap();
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
        format!(
            "phase={phase}\nCC={cc}\n{}\n",
            String::from_utf8_lossy(&version.stdout)
        ),
    )
    .unwrap();
}
