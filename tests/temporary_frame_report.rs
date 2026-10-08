mod support;

fn source(scenario: &str) -> String {
    let fields = (0..64)
        .map(|i| format!("Text f{i}"))
        .collect::<Vec<_>>()
        .join("\n");
    let body = match scenario {
        "scalar" => {
            "new Int i = 0\nnew Int sum = 0\nwhile i < 8192 { sum = sum + abs(i) + min(i, 1)\ni = i + 1 }\nreturn sum"
        }
        "queries" => {
            "new Int List values = [1, 2, 3]\nnew Text text = \"abc\"\nnew Int i = 0\nnew Int sum = 0\nwhile i < 8192 { sum = sum + len(values) + len(text)\ni = i + 1 }\nreturn sum"
        }
        "reader" => {
            "new Text text = \"abc\"\nnew Int i = 0\nnew Int sum = 0\nwhile i < 8192 { sum = sum + text_len(text)\ni = i + 1 }\nreturn sum"
        }
        "owned" => {
            "new Int i = 0\nnew Int sum = 0\nwhile i < 8192 { new Text text = concat(concat(\"a\", \"b\"), \"c\")\nsum = sum + len(text)\ni = i + 1 }\nreturn sum"
        }
        _ => unreachable!(),
    };
    format!(
        "struct Unrelated {{ {fields} }}\nexternal fn frame_reset()\nexternal fn frame_read(i32 index) returns i64\nfn text_len(Text text) returns Int {{ return len(text) }}\nfn work() returns Int {{ new Int List dependency = []\nframe_reset()\n{body} }}\nnew Time start = now()\nnew Int result = work()\nnew Duration total = elapsed(start)\noutput(result)\noutput(as_nanoseconds(total))\noutput(frame_read(0))\noutput(frame_read(1))\noutput(frame_read(2))\n"
    )
}

fn counters(c: &str) -> String {
    let seam = "static SK_THREAD_LOCAL SkTempFrame *sk_temp_current = NULL;";
    assert_eq!(c.matches(seam).count(), 1);
    let c = c.replace(seam, &format!("{seam}\nstatic int64_t frames, requested, active, peak;\nvoid frame_reset(void) {{ frames = requested = 0; peak = active; }}\nint64_t frame_read(int32_t i) {{ return i == 0 ? frames : i == 1 ? requested : peak; }}"));
    let begin = "    *frame = (SkTempFrame){";
    assert_eq!(c.matches(begin).count(), 1);
    let c = c.replace(begin, "    ++frames; requested += sizeof(*frame)+capacity*sizeof(SkTempEntry); active += sizeof(*frame)+capacity*sizeof(SkTempEntry); if (active > peak) peak = active;\n    *frame = (SkTempFrame){");
    c.replace("    sk_temp_current = frame->previous;", "    active -= sizeof(*frame)+frame->capacity*sizeof(SkTempEntry);\n    sk_temp_current = frame->previous;")
}

#[test]
fn report_temporary_frames_before_and_after() {
    let Ok(phase) = std::env::var("SKADI_FRAME_REPORT_PHASE") else {
        return;
    };
    assert!(matches!(phase.as_str(), "before" | "after"));
    assert!(support::audit_sanitizer_mode().is_none());
    let Some(cc) = support::compiler() else {
        return;
    };
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/frame-cost-report")
        .join(&phase);
    std::fs::create_dir_all(&root).unwrap();
    let replay = std::env::var_os("SKADI_FRAME_REPORT_REPLAY").is_some();
    let mut csv = "scenario,optimization,total_ns,frames,aggregate_reserved_bytes,peak_active_reserved_bytes,work_stack_bytes\n".to_string();
    for flags in [vec![], vec!["-O2"]] {
        for scenario in ["scalar", "queries", "reader", "owned"] {
            let opt = if flags.is_empty() { "O0" } else { "O2" };
            let saved = root.join(format!("{scenario}-{opt}.c"));
            let source = source(scenario);
            let generated = if replay {
                std::fs::read_to_string(&saved).expect("saved baseline").strip_suffix("\nvoid frame_reset(void) {}\nint64_t frame_read(int32_t i) { (void)i; return 0; }\n").expect("saved timing stubs").to_string()
            } else {
                support::generate(&source)
            };
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &counters(&generated), &workspace.0, &flags).unwrap();
            let output = support::execute(&exe, &workspace.0, &[], "");
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            let metrics = String::from_utf8(output.stdout)
                .unwrap()
                .lines()
                .map(|line| line.parse::<i64>().unwrap())
                .collect::<Vec<_>>();
            assert_eq!(metrics.len(), 5);
            let expected = if scenario == "scalar" {
                8192 * 8191 / 2 + 8191
            } else if scenario == "queries" {
                8192 * 6
            } else {
                8192 * 3
            };
            assert_eq!(metrics[0], expected);
            let plain = format!(
                "{generated}\nvoid frame_reset(void) {{}}\nint64_t frame_read(int32_t i) {{ (void)i; return 0; }}\n"
            );
            let mut compiler_flags = flags.clone();
            compiler_flags.push("-fstack-usage");
            let exe = support::build(&cc, &plain, &workspace.0, &compiler_flags).unwrap();
            let mut stack = 0;
            for entry in std::fs::read_dir(&workspace.0).unwrap() {
                let path = entry.unwrap().path();
                if path.extension().is_some_and(|ext| ext == "su") {
                    let text = std::fs::read_to_string(path).unwrap();
                    for line in text
                        .lines()
                        .filter(|line| line.contains(":sk_user_fn_work\t"))
                    {
                        stack = line.split('\t').nth(1).unwrap().parse::<i64>().unwrap();
                    }
                }
            }
            assert!(stack > 0, "GCC work stack report missing");
            let mut runs = Vec::new();
            for run in 0..6 {
                let output = support::execute(&exe, &workspace.0, &[], "");
                assert!(output.status.success());
                let values = String::from_utf8(output.stdout)
                    .unwrap()
                    .lines()
                    .map(|line| line.parse::<i64>().unwrap())
                    .collect::<Vec<_>>();
                assert_eq!(values[0], expected);
                if run != 0 {
                    runs.push(values[1]);
                }
            }
            runs.sort_unstable();
            let opt = if flags.is_empty() { "O0" } else { "O2" };
            let row = format!(
                "{scenario},{opt},{},{},{},{},{stack}\n",
                runs[2], metrics[2], metrics[3], metrics[4]
            );
            eprint!("FRAME {row}");
            csv.push_str(&row);
            std::fs::write(root.join(format!("{scenario}-{opt}.c")), plain).unwrap();
            std::fs::write(root.join(format!("{scenario}-{opt}.skd")), source).unwrap();
        }
    }
    std::fs::write(root.join("report.csv"), csv).unwrap();
    let version = std::process::Command::new(&cc)
        .arg("--version")
        .output()
        .unwrap();
    std::fs::write(root.join("environment.txt"), format!("os={} arch={}\nwarmup=1 runs=5 median_total\ncounters and timings use separate builds\npeak_active_reserved is logical frame storage, not process RSS/actual stack\nwork_stack is GCC -fstack-usage for work alone, not entire call chain\n{}", std::env::consts::OS, std::env::consts::ARCH, String::from_utf8_lossy(&version.stdout))).unwrap();
}
