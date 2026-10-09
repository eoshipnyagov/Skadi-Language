mod support;

const MODEL: &str = include_str!("../benchmarks/text-storage/model.c");
const WORKFLOWS: &str = include_str!("../benchmarks/text-storage/workflows.c");
const MODES: [&str; 5] = ["utf8", "utf32", "utf8_index", "utf8_sparse64", "compact"];
const OPERATIONS: [&str; 11] = [
    "slice_copy32",
    "split_join_exact",
    "split_join_grow",
    "split_owned_join",
    "split_join_naive",
    "replace_stream",
    "edit_text1",
    "edit_symbols1",
    "edit_text32",
    "edit_symbols32",
    "split_owned_join_short",
];
const CORPORA: [&str; 4] = ["ascii", "cyrillic", "mixed_nul", "one_supplementary"];

fn source() -> String {
    WORKFLOWS.replace("#include \"model.c\"", MODEL)
}

fn corpus(name: &str, count: usize) -> String {
    let pattern: &[u32] = match name {
        "ascii" | "one_supplementary" => &[
            0x61, 0x6c, 0x70, 0x68, 0x61, 0x7c, 0x7c, 0x62, 0x65, 0x74, 0x61, 0x7c, 0x7c,
        ],
        "cyrillic" => &[0x41f, 0x440, 0x438, 0x432, 0x435, 0x442, 0x61, 0x7c, 0x7c],
        "long_word" => &[0x42f],
        "mixed_nul" => &[
            0x61, 0x42f, 0x4e2d, 0x1f680, 0x7c, 0x7c, 0x62, 0x301, 0, 0x7c, 0x7c,
        ],
        _ => panic!("unknown corpus"),
    };
    (0..count)
        .map(|i| {
            char::from_u32(if name == "one_supplementary" && i + 1 == count {
                0x1f680
            } else {
                pattern[i % pattern.len()]
            })
            .unwrap()
        })
        .collect()
}

fn random_step(seed: &mut u32) -> usize {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    *seed as usize
}

fn expected(input: &str, operation: &str) -> String {
    let mut symbols: Vec<char> = input.chars().collect();
    let mut seed = 0x9e3779b9;
    match operation {
        "slice_copy32" => {
            let count = symbols.len().min(16);
            let mut output = String::new();
            for _ in 0..32 {
                let start = random_step(&mut seed) % (symbols.len() - count + 1);
                output.extend(&symbols[start..start + count]);
            }
            output
        }
        "replace_stream" => symbols
            .into_iter()
            .map(|cp| {
                if cp == 'a' {
                    char::from_u32(0x1f680).unwrap()
                } else {
                    cp
                }
            })
            .collect(),
        "edit_text1" | "edit_symbols1" | "edit_text32" | "edit_symbols32" => {
            let edits = if operation.ends_with("32") { 32 } else { 1 };
            let values = [0x1f680, 0xe9, 0x41, 0];
            for i in 0..edits {
                if symbols.is_empty() {
                    break;
                }
                let position = random_step(&mut seed) % symbols.len();
                symbols[position] = char::from_u32(values[i % 4]).unwrap();
            }
            symbols.into_iter().collect()
        }
        _ => input.split("||").collect::<Vec<_>>().join("||"),
    }
}

fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    })
}

#[test]
fn workflow_boundaries_unicode_and_allocation_failures() {
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(
            &cc,
            &source(),
            &workspace.0,
            &[opt, "-DWORKFLOW_ALLOC_STATS", "-Wall", "-Wextra", "-Werror"],
        )
        .unwrap();
        support::assert_lines(
            &support::execute(&exe, &workspace.0, &["--self-test"], ""),
            &["ok"],
        );
    }
}

#[test]
fn workflows_match_rust_scalar_and_split_oracles() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let workspace = support::Workspace::new();
    let exe = support::build(
        &cc,
        &source(),
        &workspace.0,
        &[
            "-O2",
            "-DWORKFLOW_ALLOC_STATS",
            "-Wall",
            "-Wextra",
            "-Werror",
        ],
    )
    .unwrap();
    for name in CORPORA.into_iter().chain(["long_word"]) {
        for count in [0, 1, 15, 16, 17, 63, 64, 65, 130] {
            let input = corpus(name, count);
            let path = workspace.0.join("input.utf8");
            std::fs::write(&path, input.as_bytes()).unwrap();
            for mode in MODES {
                let output = support::execute(
                    &exe,
                    &workspace.0,
                    &[path.to_str().unwrap(), mode, "--verify"],
                    "",
                );
                assert!(
                    output.status.success(),
                    "{name}/{count}/{mode}: {:?}: {}",
                    output.status,
                    String::from_utf8_lossy(&output.stderr)
                );
                let stdout = String::from_utf8(output.stdout).unwrap();
                let lines: Vec<_> = stdout.lines().collect();
                assert_eq!(lines.len(), OPERATIONS.len() + 1);
                let header: Vec<_> = lines[0].split(',').collect();
                assert_eq!(header[0], "source");
                assert_eq!(header[1].parse::<usize>().unwrap(), count);
                assert_eq!(
                    header[2].parse::<usize>().unwrap(),
                    input.split("||").count()
                );
                for (line, op) in lines[1..].iter().zip(OPERATIONS) {
                    let fields: Vec<_> = line.split(',').collect();
                    let oracle = expected(&input, op);
                    assert_eq!(fields[0], "verify");
                    assert_eq!(fields[1], op);
                    assert_eq!(
                        fields[2].parse::<usize>().unwrap(),
                        oracle.len(),
                        "{name}/{count}/{mode}/{op}"
                    );
                    assert_eq!(
                        u64::from_str_radix(fields[3], 16).unwrap(),
                        checksum(oracle.as_bytes()),
                        "{name}/{count}/{mode}/{op}"
                    );
                }
            }
        }
    }
}

#[test]
fn report_workflow_storage_tradeoffs() {
    if std::env::var_os("SKADI_TEXT_WORKFLOW_REPORT").is_none() {
        eprintln!("Workflow timings NOT EXECUTED; set SKADI_TEXT_WORKFLOW_REPORT=1");
        return;
    }
    assert!(
        support::audit_sanitizer_mode().is_none(),
        "timings must not use sanitizers"
    );
    let cc = support::compiler().expect("native compiler for workflow report");
    let label = std::env::var("SKADI_TEXT_STORAGE_LABEL")
        .unwrap_or_else(|_| std::env::consts::OS.to_string());
    assert!(!label.is_empty() && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/text-workflow-research")
        .join(&label);
    std::fs::create_dir_all(&root).unwrap();
    let model = source();
    let workspace = support::Workspace::new();
    let timing = support::build(
        &cc,
        &model,
        &workspace.0,
        &["-O2", "-Wall", "-Wextra", "-Werror"],
    )
    .unwrap();
    let stats_workspace = support::Workspace::new();
    let stats = support::build(
        &cc,
        &model,
        &stats_workspace.0,
        &[
            "-O2",
            "-DWORKFLOW_ALLOC_STATS",
            "-Wall",
            "-Wextra",
            "-Werror",
        ],
    )
    .unwrap();
    support::assert_lines(
        &support::execute(&stats, &stats_workspace.0, &["--self-test"], ""),
        &["ok"],
    );
    let mut times_csv = String::from(
        "corpus,symbols,utf8_bytes,fields,mode,operation,median_ns,min_ns,max_ns,repetitions,output_bytes,result_checksum,ns_per_operation\n",
    );
    let mut stats_csv = String::from(
        "corpus,symbols,utf8_bytes,fields,mode,operation,allocations,extra_peak_requested_bytes,output_bytes,result_checksum,memcpy_bytes,source_requested_bytes\n",
    );
    for name in CORPORA {
        for count in [64, 512, 4096, 32768] {
            let input = corpus(name, count);
            let path = root.join(format!("{name}-{count}.utf8"));
            std::fs::write(&path, input.as_bytes()).unwrap();
            let fields = input.split("||").count();
            for mode in MODES {
                for op in OPERATIONS {
                    for (exe, directory, is_stats) in [
                        (&timing, &workspace.0, false),
                        (&stats, &stats_workspace.0, true),
                    ] {
                        let output = support::execute(
                            exe,
                            directory,
                            &[path.to_str().unwrap(), mode, "--operation", op],
                            "",
                        );
                        assert!(
                            output.status.success(),
                            "{name}/{count}/{mode}/{is_stats}: {:?}: {}",
                            output.status,
                            String::from_utf8_lossy(&output.stderr)
                        );
                        let stdout = String::from_utf8(output.stdout).unwrap();
                        let lines: Vec<_> = stdout.lines().collect();
                        assert_eq!(lines.len(), 2);
                        let header: Vec<_> = lines[0].split(',').collect();
                        assert_eq!(header[1].parse::<usize>().unwrap(), count);
                        assert_eq!(header[2].parse::<usize>().unwrap(), fields);
                        for line in &lines[1..] {
                            let columns: Vec<_> = line.split(',').collect();
                            assert_eq!(columns[1], op);
                            let oracle = expected(&input, op);
                            if is_stats {
                                assert_eq!(columns.len(), 7);
                                assert_eq!(columns[0], "stats");
                                assert_eq!(columns[4].parse::<usize>().unwrap(), oracle.len());
                                assert_eq!(
                                    u64::from_str_radix(columns[5], 16).unwrap(),
                                    checksum(oracle.as_bytes())
                                );
                                assert!(columns[2].parse::<usize>().unwrap() > 0);
                                assert!(columns[3].parse::<usize>().unwrap() > oracle.len());
                                stats_csv.push_str(&format!(
                                    "{name},{count},{},{fields},{mode},{},{}\n",
                                    input.len(),
                                    columns[1..].join(","),
                                    header[3]
                                ));
                            } else {
                                assert_eq!(columns.len(), 8);
                                assert_eq!(columns[0], "time");
                                let median: u64 = columns[2].parse().unwrap();
                                let repeats: u64 = columns[5].parse().unwrap();
                                assert!(
                                    repeats > 0
                                        && columns[3].parse::<u64>().unwrap() <= median
                                        && median <= columns[4].parse::<u64>().unwrap()
                                );
                                assert_eq!(columns[6].parse::<usize>().unwrap(), oracle.len());
                                assert_eq!(
                                    u64::from_str_radix(columns[7], 16).unwrap(),
                                    checksum(oracle.as_bytes())
                                );
                                times_csv.push_str(&format!(
                                    "{name},{count},{},{fields},{mode},{},{:.3}\n",
                                    input.len(),
                                    columns[1..].join(","),
                                    median as f64 / repeats as f64
                                ));
                            }
                        }
                    }
                }
                eprintln!("WORKFLOW_RESEARCH {name}/{count}/{mode} ok");
            }
        }
    }
    std::fs::write(root.join("timings.csv"), times_csv).unwrap();
    std::fs::write(root.join("allocations.csv"), stats_csv).unwrap();
    let version = std::process::Command::new(&cc)
        .arg("--version")
        .output()
        .unwrap();
    let fingerprint = checksum(model.replace("\r\n", "\n").as_bytes());
    std::fs::write(root.join("environment.txt"), format!("compiler={cc}\n{}\nos={}\narch={}\nmodel_fnv1a64={fingerprint:016x}\noptimization=O2\nwarmup=1\nmeasured_runs=5\nseed=0x9e3779b9\nallocation_tracking_not_timed=true\none_native_process_per_operation=true\nmodel_only=true\n", String::from_utf8_lossy(&version.stdout), std::env::consts::OS, std::env::consts::ARCH)).unwrap();
}
