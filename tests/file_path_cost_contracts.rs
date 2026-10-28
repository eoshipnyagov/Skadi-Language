//! Unicode backend probes: deterministic operation budgets, opt-in paired timings.
#[path = "support/file_path_probe.rs"]
mod probe;
mod support;

use std::fmt::Write;
use std::path::Path;

fn generate(source: &str) -> String {
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap();
    v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
        .unwrap_or_else(|error| panic!("{error}\n{source}"))
        .c_code
}

fn fixtures(root: &Path) {
    for n in [4096, 65536, 1048576] {
        std::fs::write(root.join(format!("data_{n:07}")), vec![b'x'; n]).unwrap();
    }
    for n in [0, 16, 128] {
        let dir = root.join(format!("entries_{n:03}"));
        std::fs::create_dir(&dir).unwrap();
        for i in 0..n {
            std::fs::write(dir.join(format!("entry_{i:04}")), "payload").unwrap();
        }
    }
}

fn case(source: &mut String, name: &str, n: usize, setup: &str, action: &str, result: &str) {
    writeln!(
        source,
        "fn {name}_{n}() returns Int {{\n{setup}\nfp_begin()\n{action}\nfp_end()"
    )
    .unwrap();
    write!(source, "output(\"{name},{n},\", {result}").unwrap();
    for i in 0..probe::METRICS.len() {
        write!(source, ", \",\", fp_read({i})").unwrap();
    }
    source.push_str(")\nreturn 0\n}\n");
}

fn operation_source() -> String {
    let mut source = probe::DECLARATIONS.to_owned();
    let mut calls = String::new();
    for n in [4096, 65536, 1048576] {
        let path = format!("new Path path = \"data_{n:07}\"");
        case(
            &mut source,
            "read",
            n,
            &path,
            "new Text value = read(path) on error { return 1 }",
            "len(value)",
        );
        case(
            &mut source,
            "file_read",
            n,
            &format!(
                "{path}\nnew File file = fs.open(path, FileMode.Read) on error {{ return 1 }}"
            ),
            "new Text value = file.read_all() on error { return 1 }",
            "len(value)",
        );
        let setup = format!(
            "{path}\nnew Text value = read(path) on error {{ return 1 }}\nnew Path dest = \"copy\""
        );
        case(
            &mut source,
            "write",
            n,
            &setup,
            "write(dest, value) on error { return 1 }",
            "len(value)",
        );
        case(
            &mut source,
            "file_write",
            n,
            &format!(
                "{setup}\nnew File file = fs.open(dest, FileMode.Write) on error {{ return 1 }}"
            ),
            "file.write(value) on error { return 1 }",
            "len(value)",
        );
        for name in ["read", "file_read", "write", "file_write"] {
            writeln!(calls, "{name}_{n}()").unwrap();
        }
    }
    for n in [32, 128, 512] {
        let setup = format!(
            "new Path left = \"{}\"\nnew Path right = \"{}\"",
            "a".repeat(n),
            "b".repeat(n)
        );
        case(
            &mut source,
            "join",
            n,
            &setup,
            "new Path result = fs.join(left,right)",
            "len(result)",
        );
        writeln!(calls, "join_{n}()").unwrap();
    }
    for n in [1, 64, 1024] {
        case(
            &mut source,
            "is_dir",
            n,
            "new Path path = \"entries_000\"\nnew Int i = 0\nnew Int found = 0",
            &format!("while i < {n} {{ if fs.is_dir(path) {{ found = found + 1 }}\ni = i + 1 }}"),
            "found",
        );
        case(
            &mut source,
            "open",
            n,
            "new Path path = \"data_0004096\"\nnew Int i = 0",
            &format!(
                "while i < {n} {{ new File file = fs.open(path, FileMode.Read) on error {{ return 1 }}\nfile.close() on error {{ return 1 }}\ni = i + 1 }}"
            ),
            "i",
        );
        writeln!(calls, "is_dir_{n}()\nopen_{n}()").unwrap();
    }
    for n in [0, 16, 128] {
        case(
            &mut source,
            "list",
            n,
            &format!("new Path path = \"entries_{n:03}\""),
            "new Path List names = fs.list(path) on error { return 1 }",
            "len(names)",
        );
        writeln!(calls, "list_{n}()").unwrap();
    }
    source.push_str(&calls);
    source
}

fn report_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("SKADI_FILE_PATH_REPORT_DIR").map(std::path::PathBuf::from)
}

#[test]
fn operation_budgets_scale_linearly_without_hidden_text_scans() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let source = operation_source();
    let c = support::check_heap_allocations_at_exit(&probe::instrument(&generate(&source)));
    let mut csv = format!(
        "scenario,n,result,{},optimization\n",
        probe::METRICS.join(",")
    );
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        fixtures(&workspace.0);
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        let output = support::execute(&exe, &workspace.0, &[], "");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert_eq!(stdout.lines().count(), 24, "{stdout}");
        for line in stdout.lines() {
            let parts: Vec<_> = line.split(',').collect();
            assert_eq!(parts.len(), 11, "{line}");
            let n: u64 = parts[1].parse().unwrap();
            let result: u64 = parts[2].parse().unwrap();
            let m: Vec<u64> = parts[3..].iter().map(|v| v.parse().unwrap()).collect();
            assert_eq!(
                result,
                if parts[0] == "join" { 2 * n + 1 } else { n },
                "{line}"
            );
            match parts[0] {
                "read" | "file_read" => {
                    assert_eq!(m[6], n, "validate input once: {line}");
                    assert_eq!(m[7], 0, "ASCII needs no checkpoint traversal: {line}");
                    let growths = (n / 4096).ilog2() as u64;
                    assert!(
                        m[2] <= 2 * n + 4096 * growths,
                        "reuse spare read capacity: {line}"
                    );
                    assert_eq!(
                        m[0],
                        growths + 2 + u64::from(cfg!(windows) && parts[0] == "read"),
                        "EOF must not allocate extra scratch: {line}"
                    );
                    assert!(m[1] <= 4 * n + 256, "linear requested storage: {line}");
                }
                "write" | "file_write" => {
                    assert_eq!(m[2], 0, "write must not copy Text: {line}");
                    assert_eq!(m[6], 0, "write must not revalidate Text: {line}");
                    assert_eq!(
                        m[3],
                        if parts[0] == "write" { 4 } else { 0 },
                        "one path boundary check: {line}"
                    );
                    assert_eq!(
                        m[0],
                        u64::from(cfg!(windows) && parts[0] == "write"),
                        "only OS path conversion may allocate: {line}"
                    );
                }
                "join" => {
                    assert_eq!(m[0], 1, "one owned result: {line}");
                    assert_eq!(m[2], 2 * n, "copy each operand once: {line}");
                    assert_eq!(m[3], 2 * n, "validate each path once: {line}");
                    assert_eq!(m[6], 0, "Path is not Text: {line}");
                }
                "is_dir" | "open" => {
                    assert_eq!(m[0], if cfg!(windows) { n } else { 0 }, "{line}");
                    assert_eq!(
                        m[3],
                        n * if parts[0] == "is_dir" { 11 } else { 12 },
                        "one path boundary check: {line}"
                    );
                    assert_eq!(m[6], 0, "{line}");
                }
                "list" => {
                    let backing_growths = if n == 0 { 0 } else { n.ilog2() as u64 - 1 };
                    assert_eq!(
                        m[0],
                        n + backing_growths + u64::from(cfg!(windows)),
                        "one OS path buffer: {line}"
                    );
                    assert_eq!(
                        m[3],
                        11 + if cfg!(windows) { 0 } else { 10 * n },
                        "no repeated directory path scan: {line}"
                    );
                    assert_eq!(
                        m[5],
                        if cfg!(windows) { 10 * n } else { 0 },
                        "only OS entry names need wcslen: {line}"
                    );
                    assert_eq!(m[6], 0, "directory entries are Path: {line}");
                }
                _ => panic!("unexpected row {line}"),
            }
            writeln!(csv, "{line},{opt}").unwrap();
            eprintln!("FILE_PATH_COST {line},{opt}");
        }
        assert_eq!(
            std::fs::read(workspace.0.join("copy")).unwrap(),
            vec![b'x'; 1048576]
        );
    }
    if let Some(root) = report_dir() {
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("operations.csv"), csv).unwrap();
        std::fs::write(root.join("operations.skd"), source).unwrap();
        std::fs::write(root.join("operations.c"), c).unwrap();
    }
}

#[test]
fn streaming_read_boundaries_preserve_utf8_nul_and_exact_bytes() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let sizes = [
        0, 1, 4095, 4096, 4097, 8191, 8192, 8193, 16383, 16384, 16385, 65535, 65536, 65537,
    ];
    let mut source = String::new();
    let mut expected = Vec::new();
    for n in sizes {
        writeln!(source,"new Text value_{n} = read(\"input_{n}\") on error {{ return 1 }}\nwrite(\"copy_{n}\",value_{n}) on error {{ return 2 }}\nnew File file_{n} = fs.open(\"input_{n}\",FileMode.Read) on error {{ return 3 }}\nnew Text again_{n} = file_{n}.read_all() on error {{ return 4 }}\noutput(len(value_{n}),\"|\",value_{n} == again_{n})").unwrap();
        expected.push(format!("{}|true", n / 6 * 3 + n % 6));
    }
    let c = support::check_heap_allocations_at_exit(&generate(&source));
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        for n in sizes {
            let mut data = "a🙂\0".repeat(n / 6).into_bytes();
            data.extend(std::iter::repeat_n(b'x', n % 6));
            std::fs::write(workspace.0.join(format!("input_{n}")), data).unwrap();
        }
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        let output = support::execute(&exe, &workspace.0, &[], "");
        support::assert_lines(
            &output,
            &expected.iter().map(String::as_str).collect::<Vec<_>>(),
        );
        for n in sizes {
            assert_eq!(
                std::fs::read(workspace.0.join(format!("input_{n}"))).unwrap(),
                std::fs::read(workspace.0.join(format!("copy_{n}"))).unwrap(),
                "{n} {opt}"
            );
        }
    }
}

#[test]
fn directory_search_suffix_handles_unicode_and_trailing_separator_without_mutation() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let source = r#"
new Path directory = "данные🙂"
new Path slash = "данные🙂/"
new Path List first = fs.list(directory) on error { return 1 }
new Path List second = fs.list(slash) on error { return 2 }
output(directory, "|", slash, "|", len(first), "|", len(second))
iterate first as name {
    new Text contents = read(fs.join(directory,name)) on error { return 3 }
    output(contents)
}
"#;
    let c = support::check_heap_allocations_at_exit(&generate(source));
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        std::fs::create_dir(workspace.0.join("данные🙂")).unwrap();
        std::fs::write(workspace.0.join("данные🙂/中.txt"), "payload").unwrap();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        support::assert_lines(
            &support::execute(&exe, &workspace.0, &[], ""),
            &["данные🙂|данные🙂/|1|1", "payload"],
        );
    }
}

#[test]
fn report_uninstrumented_read_and_file_workflow_timings() {
    let Some(root) = report_dir() else {
        eprintln!("Timing report disabled; set SKADI_FILE_PATH_REPORT_DIR");
        return;
    };
    assert!(
        support::audit_sanitizer_mode().is_none(),
        "timings require no sanitizers"
    );
    let Some(cc) = support::compiler() else {
        return;
    };
    let mut source = String::new();
    let mut calls = String::new();
    for n in [4096, 65536, 1048576] {
        for scenario in ["read_batch", "workflow"] {
            let repeats = 16 * 1048576 / n;
            writeln!(source, "fn {scenario}_{n}() returns Int {{\nnew Path path = \"data_{n:07}\"\nnew Path dest = \"copy\"\nnew Path dir = \"entries_016\"\nnew Int total = 0\nnew Int i = 0\nnew Time begin = now()\nwhile i < {repeats} {{\nnew Text value = read(path) on error {{ return 1 }}\ntotal = total + len(value)").unwrap();
            if scenario == "workflow" {
                source.push_str("write(dest,value) on error { return 1 }\nnew Path List names = fs.list(dir) on error { return 1 }\niterate names as name { new Path joined = fs.join(dir,name)\nif fs.is_dir(joined) { return 1 } }\n");
            }
            writeln!(source, "i = i + 1\n}}\nnew Duration spent = elapsed(begin)\nif total != {} {{ return 1 }}\noutput(\"{scenario},{n},\",as_nanoseconds(spent))\nreturn 0\n}}", repeats*n).unwrap();
            writeln!(calls, "{scenario}_{n}()").unwrap();
        }
    }
    source.push_str(&calls);
    let c = generate(&source);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("timings.skd"), source).unwrap();
    std::fs::write(root.join("timings.c"), &c).unwrap();
    let mut csv = String::from("scenario,n,optimization,internal_ns,process_ns\n");
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        fixtures(&workspace.0);
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        let mut runs = vec![Vec::new(); 6];
        for run in 0..4 {
            let begin = std::time::Instant::now();
            let output = support::execute(&exe, &workspace.0, &[], "");
            let process_ns = begin.elapsed().as_nanos();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            let stdout = String::from_utf8(output.stdout).unwrap();
            assert_eq!(stdout.lines().count(), 6, "{stdout}");
            for (i, line) in stdout.lines().enumerate() {
                let parts: Vec<_> = line.split(',').collect();
                let ns = parts[2].parse::<u128>().unwrap();
                if run > 0 {
                    runs[i].push((ns, process_ns, format!("{},{}", parts[0], parts[1])));
                }
            }
        }
        for mut measurements in runs {
            measurements.sort_by_key(|m| m.0);
            let (ns, process, name) = &measurements[1];
            writeln!(csv, "{name},{opt},{ns},{process}").unwrap();
            eprintln!("FILE_PATH_TIMING {name},{opt},{ns},{process}");
        }
    }
    std::fs::write(root.join("timings.csv"), csv).unwrap();
    let version = std::process::Command::new(cc)
        .arg("--version")
        .output()
        .unwrap();
    std::fs::write(root.join("environment.txt"), format!("os={}\narch={}\ncompiler={}\nwarmup=1\nruns=3\nstatistic=median internal time per scenario; paired process time includes all six scenarios\n",std::env::consts::OS,std::env::consts::ARCH,String::from_utf8_lossy(&version.stdout))).unwrap();
}
