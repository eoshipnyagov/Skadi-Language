#[path = "support/memory_probe.rs"]
mod probe;
mod support;

use std::fmt::Write;

fn generate(source: &str) -> String {
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap();
    v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
        .unwrap_or_else(|error| panic!("{error}\n{source}"))
        .c_code
}

fn run(timing: bool) {
    let root = std::env::var_os("SKADI_MEMORY_SCRATCH_REPORT").map(std::path::PathBuf::from);
    if timing && root.is_none() {
        return;
    }
    let Some(cc) = support::compiler() else {
        return;
    };
    let cases = [
        ("read", 64),
        ("read", 1024),
        ("read", 4095),
        ("read", 4096),
        ("read_large", 65536),
        ("read_large", 262144),
        ("read_large", 1048576),
        ("input", 64),
        ("input", 256),
        ("input", 257),
        ("input", 1024),
    ];
    let mut csv = if timing {
        String::from("operation,n,repeats,internal_ns\n")
    } else {
        format!("operation,n,opt,repeats,{}\n", probe::METRICS.join(","))
    };
    for (operation, n) in cases {
        let large = operation == "read_large";
        let repeats = match (large, timing) {
            (true, true) => 8,
            (true, false) => 3,
            (false, true) => 128,
            (false, false) => 16,
        };
        let arena_size = if large {
            (3 * n + 4096) * repeats
        } else {
            2 * 1048576
        };
        let (setup, action) = if operation.starts_with("read") {
            (
                "new File file = fs.open(\"payload\", FileMode.Read) on error { return 1 }",
                "file.read_all()",
            )
        } else {
            ("", "input(\"\")")
        };
        let (decl, begin, end, print) = if timing {
            (
                "",
                "new Time start = now()",
                "new Duration spent = elapsed(start)",
                "output(as_nanoseconds(spent))".into(),
            )
        } else {
            (
                probe::DECLARATIONS,
                "mp_begin()",
                "mp_end()",
                (0..probe::METRICS.len())
                    .map(|index| format!("output(mp_read({index}))\n"))
                    .collect::<String>(),
            )
        };
        let source = format!(
            r#"{decl}
fn main() returns Int {{
    Memory arena = memory({arena_size}b)
    {setup}
    new Int total = 0
    {begin}
    place in arena {{
        iterate range({repeats}) as i {{
            new Text value = {action} on error {{ return 2 }}
            if value[0] != value[len(value) - 1] {{ return 3 }}
            total = total + len(value)
        }}
    }} on error {{ return 4 }}
    {end}
    if total != {} {{ return 5 }}
    {print}
    return 0
}}
"#,
            n * repeats
        );
        let c = generate(&source);
        let c = if timing { c } else { probe::instrument(&c) };
        let payload = "x".repeat(n);
        let stdin = if operation == "input" {
            format!("{payload}\n").repeat(repeats)
        } else {
            String::new()
        };
        let opts = if timing {
            &["-O2"][..]
        } else {
            &["-O0", "-O2"][..]
        };
        for opt in opts {
            let ws = support::Workspace::new();
            std::fs::write(ws.0.join("payload"), &payload).unwrap();
            let exe = support::build(&cc, &c, &ws.0, &[*opt]).unwrap();
            let mut times = Vec::new();
            for run in 0..if timing { 6 } else { 1 } {
                let result = support::execute(&exe, &ws.0, &[], &stdin);
                assert!(
                    result.status.success(),
                    "{operation}/{n}: {} {}",
                    result.status,
                    String::from_utf8_lossy(&result.stderr)
                );
                let stdout = String::from_utf8(result.stdout).unwrap();
                if timing {
                    if run != 0 {
                        times.push(stdout.trim().parse::<u64>().unwrap());
                    }
                } else {
                    let m: Vec<usize> = stdout.lines().map(|line| line.parse().unwrap()).collect();
                    assert_eq!(m.len(), probe::METRICS.len());
                    assert_eq!(&m[..3], &[0, 0, 0], "no host allocation or fallback");
                    assert_eq!(&m[7..], &[0, 0], "fixed arena does not grow");
                    let (requests, copied) = match (operation, n) {
                        ("read", 4096) => (2, 2 * n),
                        ("read", _) => (1, n),
                        ("read_large", _) => {
                            let growths = (n / 4096).ilog2() as usize;
                            assert!(
                                (2 * n * repeats..=(2 * n + 256) * repeats).contains(&m[5]),
                                "bump includes scratch extension, but not old copies"
                            );
                            (2, n + 4096 * (growths + 1))
                        }
                        ("input", 257) => (2, n + 256),
                        ("input", 1024) => (3, n + 256 + 512),
                        ("input", _) => (1, n),
                        _ => unreachable!(),
                    };
                    assert_eq!(m[3], requests * repeats, "{operation}/{n}: region requests");
                    assert_eq!(m[6], copied * repeats, "{operation}/{n}: copies");
                    assert!(m[5] >= m[4], "bump count includes padding and headers");
                    let row = stdout.lines().collect::<Vec<_>>().join(",");
                    writeln!(csv, "{operation},{n},{opt},{repeats},{row}").unwrap();
                }
            }
            if timing {
                times.sort_unstable();
                writeln!(csv, "{operation},{n},{repeats},{}", times[2]).unwrap();
            }
        }
        if let Some(root) = &root {
            std::fs::create_dir_all(root).unwrap();
            let kind = if timing { "timing" } else { "probe" };
            std::fs::write(root.join(format!("{operation}-{n}-{kind}.c")), c).unwrap();
            std::fs::write(root.join(format!("{operation}-{n}-{kind}.skd")), source).unwrap();
        }
    }
    eprint!("{csv}");
    if let Some(root) = root {
        std::fs::write(
            root.join(if timing { "timing.csv" } else { "probe.csv" }),
            csv,
        )
        .unwrap();
    }
}

#[test]
fn repeated_io_charges_only_needed_region_storage() {
    run(false);
}

#[test]
fn report_io_scratch_timing() {
    run(true);
}

#[test]
fn large_read_fits_fixed_region_without_invalidating_previous_values() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let source = r#"
Memory arena = memory(140kb)
place in arena {
    new Text old = concat("still", " here")
    new Text value = read("payload") on error { return 1 }
    output(old, "|", len(value), "|", value[4095], "|", value[len(value) - 1])
} on error { return 2 }
"#;
    let c = support::check_heap_allocations_at_exit(&generate(source));
    let mut data = vec![b'x'; 65536];
    data[4095..4097].copy_from_slice("Я".as_bytes());
    data[65531] = 0;
    data[65532..].copy_from_slice("🙂".as_bytes());
    for opt in ["-O0", "-O2"] {
        let ws = support::Workspace::new();
        std::fs::write(ws.0.join("payload"), &data).unwrap();
        let exe = support::build(&cc, &c, &ws.0, &[opt]).unwrap();
        support::assert_lines(
            &support::execute(&exe, &ws.0, &[], ""),
            &["still here|65532|Я|🙂"],
        );
    }
}

#[test]
fn small_fixed_region_survives_short_reads_and_input_without_reset() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let source = r#"
new File file = fs.open("payload", FileMode.Read) on error { return 1 }
new File invalid = fs.open("invalid", FileMode.Read) on error { return 2 }
Memory arena = memory(1kb)
new Int total = 0
place in arena {
    iterate range(4) as i {
        new Text value = file.read_all() on error { return 3 }
        value = invalid.read_all() on error { pass }
        total = total + len(value)
    }
    new Text line = input("") on error { return 4 }
    output(total, "|", line, "|", len(line))
} on error { return 5 }
"#;
    let c = support::check_heap_allocations_at_exit(&generate(source));
    for opt in ["-O0", "-O2"] {
        let ws = support::Workspace::new();
        std::fs::write(ws.0.join("payload"), b"x".repeat(64)).unwrap();
        std::fs::write(ws.0.join("invalid"), [0xff]).unwrap();
        let exe = support::build(&cc, &c, &ws.0, &[opt]).unwrap();
        support::assert_lines(
            &support::execute(&exe, &ws.0, &[], "Я🙂\r\n"),
            &["256|Я🙂|2"],
        );
    }
}
