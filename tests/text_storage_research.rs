mod support;

const MODEL: &str = include_str!("../benchmarks/text-storage/model.c");
const MODES: [&str; 5] = ["utf8", "utf32", "utf8_index", "utf8_sparse64", "compact"];
const CORPORA: [&str; 8] = [
    "ascii",
    "latin1",
    "cyrillic",
    "cjk",
    "supplementary",
    "mixed",
    "combining_nul",
    "one_supplementary",
];

fn corpus(name: &str, count: usize) -> String {
    let pattern: &[u32] = match name {
        "ascii" => &[
            0x73, 0x65, 0x6e, 0x73, 0x6f, 0x72, 0x3d, 0x34, 0x32, 0x3b, 0x20, 0x78, 0x3d, 0x31,
            0x30, 0x0a,
        ],
        "latin1" => &[0xe9, 0xf1, 0xfc, 0x20, 0x61],
        "cyrillic" => &[0x41f, 0x440, 0x438, 0x432, 0x435, 0x442],
        "cjk" => &[0x4e2d, 0x65e5, 0x672c, 0x8a9e],
        "supplementary" => &[0x1f600, 0x1f680, 0x10348, 0x1f308],
        "mixed" => &[
            0x61, 0x3d, 0x32, 0x3b, 0x20, 0x41f, 0x440, 0x20, 0x4e2d, 0x20, 0x1f680,
        ],
        "combining_nul" => &[0x65, 0x301, 0, 0x41, 0x308],
        "one_supplementary" => &[0x61],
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

#[test]
fn prototype_validation_roundtrip_indexes_and_oom_are_consistent() {
    let Some(cc) = support::compiler() else {
        return;
    };
    for flags in [
        vec!["-DMODEL_TEST_ALLOCATOR", "-Wall", "-Wextra", "-Werror"],
        vec![
            "-O2",
            "-DMODEL_TEST_ALLOCATOR",
            "-Wall",
            "-Wextra",
            "-Werror",
        ],
    ] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, MODEL, &workspace.0, &flags).unwrap();
        support::assert_lines(
            &support::execute(&exe, &workspace.0, &["--self-test"], ""),
            &["ok"],
        );
    }
}

#[test]
fn corpus_fixtures_have_exact_scalar_counts_and_include_nul() {
    for name in CORPORA {
        for count in [64, 512, 4096] {
            let text = corpus(name, count);
            assert_eq!(text.chars().count(), count);
            if name == "combining_nul" {
                assert!(text.as_bytes().contains(&0));
            }
            if name == "cyrillic" {
                assert_eq!(text.len(), count * 2);
            }
            if name == "cjk" {
                assert_eq!(text.len(), count * 3);
            }
            if name == "supplementary" {
                assert_eq!(text.len(), count * 4);
            }
            if name == "one_supplementary" {
                assert_eq!(text.len(), count + 3);
            }
        }
    }
}

#[test]
fn report_native_storage_tradeoffs() {
    if std::env::var_os("SKADI_TEXT_STORAGE_REPORT").is_none() {
        eprintln!("Storage timings NOT EXECUTED; set SKADI_TEXT_STORAGE_REPORT=1");
        return;
    }
    assert!(
        support::audit_sanitizer_mode().is_none(),
        "timings must not use sanitizers"
    );
    let cc = support::compiler().expect("native compiler for storage report");
    let label = std::env::var("SKADI_TEXT_STORAGE_LABEL")
        .unwrap_or_else(|_| std::env::consts::OS.to_string());
    assert!(label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/text-storage-research")
        .join(&label);
    std::fs::create_dir_all(&root).unwrap();
    let mut timings = String::from(
        "corpus,symbols,utf8_bytes,opt,mode,operation,median_ns,min_ns,max_ns,repetitions,ns_per_operation\n",
    );
    let mut memory = String::from(
        "corpus,symbols,utf8_bytes,opt,mode,payload_bytes,index_bytes,descriptor_bytes,persistent_requested_bytes,import_peak_with_input,model_allocations,width\n",
    );
    let only_opt = std::env::var("SKADI_TEXT_STORAGE_OPT").ok();
    assert!(
        only_opt
            .as_deref()
            .is_none_or(|opt| matches!(opt, "O0" | "O2")),
        "SKADI_TEXT_STORAGE_OPT must be O0 or O2"
    );
    for (opt, flags) in [
        ("O0", vec!["-Wall", "-Wextra", "-Werror"]),
        ("O2", vec!["-O2", "-Wall", "-Wextra", "-Werror"]),
    ] {
        if only_opt.as_deref().is_some_and(|selected| selected != opt) {
            continue;
        }
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, MODEL, &workspace.0, &flags).unwrap();
        support::assert_lines(
            &support::execute(&exe, &workspace.0, &["--self-test"], ""),
            &["ok"],
        );
        for name in CORPORA {
            for count in [64, 512, 4096] {
                let input = corpus(name, count);
                let path = root.join(format!("{name}-{count}.utf8"));
                std::fs::write(&path, input.as_bytes()).unwrap();
                for mode in MODES {
                    let output = support::execute(
                        &exe,
                        &workspace.0,
                        &[path.to_str().unwrap(), &count.to_string(), mode],
                        "",
                    );
                    assert!(
                        output.status.success(),
                        "{name}/{count}/{opt}/{mode}: {} {}",
                        output.status,
                        String::from_utf8_lossy(&output.stderr)
                    );
                    let stdout = String::from_utf8(output.stdout).unwrap();
                    assert_eq!(
                        stdout.lines().count(),
                        8,
                        "one memory row and seven operations"
                    );
                    for line in stdout.lines() {
                        let parts: Vec<_> = line.split(',').collect();
                        if parts[0] == "memory" {
                            assert_eq!(parts.len(), 8);
                            let payload: usize = parts[1].parse().unwrap();
                            let index: usize = parts[2].parse().unwrap();
                            let descriptor: usize = parts[3].parse().unwrap();
                            assert_eq!(
                                parts[4].parse::<usize>().unwrap(),
                                payload + index + descriptor
                            );
                            assert_eq!(
                                parts[5].parse::<usize>().unwrap(),
                                payload + index + descriptor + input.len() + 1
                            );
                            assert_eq!(
                                parts[6].parse::<usize>().unwrap(),
                                if index == 0 { 1 } else { 2 }
                            );
                            let width: usize = parts[7].parse().unwrap();
                            assert_eq!(
                                payload,
                                if width == 0 {
                                    input.len() + 1
                                } else {
                                    (count + 1) * width
                                }
                            );
                            if mode == "utf8_index" && name != "ascii" {
                                assert_eq!(index, (count + 1) * 4);
                            }
                            if mode == "utf8_sparse64" && name != "ascii" {
                                assert_eq!(index, (count / 64 + 1) * 4);
                            }
                            memory.push_str(&format!(
                                "{name},{count},{},{opt},{mode},{}\n",
                                input.len(),
                                parts[1..].join(",")
                            ));
                        } else {
                            assert_eq!(parts.len(), 5);
                            let median: u64 = parts[1].parse().unwrap();
                            let repetitions: u64 = parts[4].parse().unwrap();
                            assert!(repetitions > 0);
                            assert!(parts[2].parse::<u64>().unwrap() <= median);
                            assert!(median <= parts[3].parse::<u64>().unwrap());
                            timings.push_str(&format!(
                                "{name},{count},{},{opt},{mode},{line},{:.3}\n",
                                input.len(),
                                median as f64 / repetitions as f64
                            ));
                        }
                    }
                    eprintln!("STORAGE_RESEARCH {name}/{count}/{opt}/{mode} ok");
                }
            }
        }
    }
    std::fs::write(root.join("timings.csv"), timings).unwrap();
    std::fs::write(root.join("memory.csv"), memory).unwrap();
    let version = std::process::Command::new(&cc)
        .arg("--version")
        .output()
        .unwrap();
    let fingerprint = MODEL
        .replace("\r\n", "\n")
        .bytes()
        .fold(0xcbf29ce484222325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
        });
    std::fs::write(root.join("environment.txt"), format!("compiler={cc}\n{}\nos={}\narch={}\nmodel_fnv1a64={fingerprint:016x}\nwarmup=1\nmeasured_runs=5\nseed=0x9e3779b9\nrandom_queries=512\nsparse_stride=64\nmodel_only=true\n", String::from_utf8_lossy(&version.stdout), std::env::consts::OS, std::env::consts::ARCH)).unwrap();
}
