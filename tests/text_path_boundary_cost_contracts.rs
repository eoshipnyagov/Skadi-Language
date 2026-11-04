#[path = "support/file_path_probe.rs"]
mod probe;
mod support;

const ARGS: &str = r#"
new Text List values = args() on error { return 1 }
if len(values) != 4 or len(values[2]) != 0 { return 2 }
total = total + len(values[0]) + len(values[1]) + len(values[3])
if values[1][len(values[1]) - 1] != values[3][0] { return 3 }
"#;
const PATHS: &str = r#"
new Path List copy = original
if copy[0] != original[0] or copy[1] != original[1] { return 4 }
total = total + len(copy[0]) + len(copy[1])
"#;

fn run(report: bool) {
    let root = std::env::var_os("SKADI_BOUNDARY_REPORT_DIR").map(std::path::PathBuf::from);
    if report && root.is_none() {
        return;
    }
    let Some(cc) = support::compiler() else {
        return;
    };
    if let Some(root) = &root {
        std::fs::create_dir_all(root).unwrap();
    }
    let mut csv = if report {
        String::from("scenario,n,repeats,internal_ns\n")
    } else {
        format!("scenario,n,optimization,{}\n", probe::METRICS.join(","))
    };
    for n in [32, 256, 2048] {
        let path = format!("p{}", "x".repeat(n - 1));
        let ascii = "a".repeat(n);
        let multibyte = "Ж🚀".repeat(n / 2);
        let args = [ascii.as_str(), multibyte.as_str(), "", "🚀"];
        let cases = [
            ("args", ARGS, 2 * n + 1),
            ("args_region", ARGS, 2 * n + 1),
            ("paths", PATHS, n + 1),
        ];
        for (name, action, expected) in cases {
            let regional = name == "args_region";
            let repeat = match (report, regional) {
                (true, true) => 128,
                (true, false) => 1024,
                (false, _) => 1,
            };
            let setup = match name {
                "paths" => format!("new Path List original = [\"{path}\", \"z\"]"),
                "args_region" => "Memory arena = memory(4mb)".to_owned(),
                _ => String::new(),
            };
            let action = if regional {
                format!("place in arena {{\n{action}\n}} on error {{ return 6 }}")
            } else {
                action.to_owned()
            };
            let (prefix, begin, end, output) = if report {
                (
                    "",
                    "new Time start = now()",
                    "new Duration spent = elapsed(start)",
                    "output(as_nanoseconds(spent))".into(),
                )
            } else {
                (
                    probe::DECLARATIONS,
                    "fp_begin()",
                    "fp_end()",
                    (0..probe::METRICS.len())
                        .map(|index| format!("output(fp_read({index}))\n"))
                        .collect::<String>(),
                )
            };
            let source = format!(
                "{prefix}fn main() returns Int {{\n{setup}\nnew Int total = 0\n{begin}\niterate range({repeat}) as i {{\n{action}\n}}\n{end}\nif total != {} {{ return 5 }}\n{output}\nreturn 0\n}}",
                expected * repeat
            );
            let program = v01::parser::parse_program(&v01::lexer::lex(&source).unwrap()).unwrap();
            let c = v01::codegen::transpile_unicode_program_to_c_with_options(
                &program,
                Default::default(),
            )
            .unwrap_or_else(|error| panic!("{error}\n{source}"))
            .c_code;
            let c = if report {
                c
            } else {
                support::check_heap_allocations_at_exit(&probe::instrument(&c))
            };
            if let Some(root) = &root {
                let kind = if report { "timing" } else { "probe" };
                std::fs::write(root.join(format!("{name}-{n}-{kind}.skd")), source).unwrap();
                std::fs::write(root.join(format!("{name}-{n}-{kind}.c")), &c).unwrap();
            }
            let opts = if report {
                &["-O2"][..]
            } else {
                &["-O0", "-O2"][..]
            };
            for opt in opts {
                let ws = support::Workspace::new();
                let exe = support::build(&cc, &c, &ws.0, &[*opt]).unwrap();
                let mut timings = Vec::new();
                for iteration in 0..if report { 6 } else { 1 } {
                    let output = support::execute(&exe, &ws.0, &args, "");
                    assert!(
                        output.status.success(),
                        "{name}/{n}: {} {}",
                        output.status,
                        String::from_utf8_lossy(&output.stderr)
                    );
                    let stdout = String::from_utf8(output.stdout).unwrap();
                    if report {
                        if iteration != 0 {
                            timings.push(stdout.trim().parse::<u64>().unwrap());
                        }
                    } else {
                        let metrics: Vec<usize> =
                            stdout.lines().map(|line| line.parse().unwrap()).collect();
                        assert_eq!(metrics.len(), probe::METRICS.len());
                        let bytes = 4 * n + 4;
                        if name != "paths" {
                            // One List backing and one slot per nonempty value.
                            // Windows only allocates conversion scratch beyond 256 UTF-8 bytes.
                            let scratch = usize::from(cfg!(windows))
                                * (usize::from(n > 256) + usize::from(3 * n > 256));
                            assert_eq!(metrics[0], 4 + scratch);
                            assert_eq!(metrics[2], bytes, "copy each UTF-8 payload once");
                            assert_eq!(metrics[4], if cfg!(windows) { 0 } else { bytes });
                            assert_eq!(metrics[5], if cfg!(windows) { 5 * n / 2 + 2 } else { 0 });
                            assert_eq!(metrics[6], bytes, "validate UTF-8 once");
                            assert_eq!(metrics[7], if n > 64 { 3 * n } else { 0 });
                        } else {
                            assert_eq!(metrics[0], 3);
                            assert_eq!(metrics[2], n + 1, "independent Path payloads");
                            assert_eq!(metrics[3], 0, "owned Paths are already NUL-free");
                            assert_eq!(metrics[6], 0, "Path is not Text");
                        }
                        let row = format!(
                            "{name},{n},{opt},{}\n",
                            stdout.lines().collect::<Vec<_>>().join(",")
                        );
                        eprint!("BOUNDARY {row}");
                        csv.push_str(&row);
                    }
                }
                if report {
                    timings.sort_unstable();
                    let row = format!("{name},{n},{repeat},{}\n", timings[2]);
                    eprint!("BOUNDARY_TIME {row}");
                    csv.push_str(&row);
                }
            }
        }
    }
    if let Some(root) = root {
        let file = if report {
            "timings.csv"
        } else {
            "operations.csv"
        };
        std::fs::write(root.join(file), csv).unwrap();
    }
}

#[test]
fn text_and_path_boundary_operation_budgets() {
    run(false);
}

#[test]
fn report_text_and_path_boundary_timings() {
    run(true);
}
