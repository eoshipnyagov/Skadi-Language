mod support;

// Timing is opt-in and never a CI pass/fail speed threshold.
#[test]
fn report_complete_program_timings() {
    if std::env::var_os("SKADI_COST_REPORT").is_none() {
        eprintln!("Timing report NOT EXECUTED; set SKADI_COST_REPORT=1.");
        return;
    }
    assert!(
        support::audit_sanitizer_mode().is_none(),
        "timings require an uninstrumented build"
    );
    let selected = std::env::var("SKADI_COST_SCENARIO").ok();
    assert!(
        selected
            .as_deref()
            .is_none_or(|name| matches!(name, "text_scan" | "text_list_build" | "scalar_pipeline")),
        "unknown SKADI_COST_SCENARIO"
    );
    let Some(cc) = support::compiler() else {
        return;
    };
    let version = std::process::Command::new(&cc)
        .arg("--version")
        .output()
        .unwrap();
    let version = String::from_utf8_lossy(&version.stdout)
        .lines()
        .next()
        .unwrap_or("unknown")
        .to_string();
    let mut rows = String::from("scenario,size,optimization,internal_ns,process_ns\n");
    for flags in [vec![], vec!["-O2"]] {
        for n in [256usize, 1024, 4096] {
            for scenario in ["text_scan", "text_list_build", "scalar_pipeline"] {
                if selected.as_deref().is_some_and(|name| name != scenario) {
                    continue;
                }
                let body = match scenario {
                    "text_scan" => format!(
                        "new Text text = \"{}\"\nnew Int count = 0\nnew Int repeat = 0\nwhile repeat < 128 {{ new Int i = 0\nwhile i < len(text) {{ if text[i] == 'a' {{ count = count + 1 }}\ni = i + 1 }}\nrepeat = repeat + 1 }}\nif count != {} {{ return 1 }}",
                        "a".repeat(n),
                        128 * n
                    ),
                    "text_list_build" => format!(
                        "new Text List words = []\nnew Int i = 0\nwhile i < {n} {{ words.push(\"payload\")\ni = i + 1 }}\nif len(words) != {n} {{ return 1 }}"
                    ),
                    _ => format!(
                        "new Int List values = []\nnew Int i = 0\nwhile i < {n} {{ values.push(i)\ni = i + 1 }}\nChannel(Int) messages = channel(1)\nnew Int sum = 0\ni = 0\nwhile i < {n} {{ messages.send(values[i])\nnew Int value = messages.receive()\nsum = sum + value\ni = i + 1 }}\nmessages.close()\nif sum != {} {{ return 1 }}",
                        n * (n - 1) / 2
                    ),
                };
                let source = format!(
                    "new Time begin = now()\n{body}\nnew Duration spent = elapsed(begin)\noutput(as_nanoseconds(spent))\n"
                );
                let workspace = support::Workspace::new();
                let exe =
                    support::build(&cc, &support::generate(&source), &workspace.0, &flags).unwrap();
                let mut measurements = Vec::new();
                for run in 0..4 {
                    let start = std::time::Instant::now();
                    let output = support::execute(&exe, &workspace.0, &[], "");
                    let process_ns = start.elapsed().as_nanos();
                    assert!(
                        output.status.success(),
                        "{scenario}: {}",
                        String::from_utf8_lossy(&output.stderr)
                    );
                    let internal_ns: u128 = String::from_utf8(output.stdout)
                        .unwrap()
                        .trim()
                        .parse()
                        .unwrap();
                    if run != 0 {
                        measurements.push((internal_ns, process_ns));
                    }
                }
                measurements.sort_by_key(|row| row.0);
                let (internal, process) = measurements[1];
                let opt = if flags.is_empty() { "O0" } else { "O2" };
                let row = format!("{scenario},{n},{opt},{internal},{process}\n");
                eprint!("TIMING {row}");
                rows.push_str(&row);
            }
        }
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/type-cost-report");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("timings.csv"), rows).unwrap();
    std::fs::write(root.join("environment.txt"), format!("compiler={version}\nos={}\narch={}\nwarmup=1\nmeasured_runs=3\nstatistic=median internal duration; paired process duration\n", std::env::consts::OS, std::env::consts::ARCH)).unwrap();
}
