#[path = "../../../tests/support/mod.rs"]
mod support;
use std::{fs, path::Path};

const CASES: &[(&str, &[&str], &str)] = &[
    (
        "bench_01_tree",
        &["--dirs-only", "--depth-1"],
        "[D] ./alpha",
    ),
    (
        "bench_02_read_stats",
        &["--input", "benchmarks/showcase-data/sample_weather.txt"],
        "chars:",
    ),
    (
        "bench_03_find_count",
        &[
            "--input",
            "benchmarks/showcase-data/sample_weather.txt",
            "--needle",
            "temperature",
        ],
        "count:",
    ),
    ("bench_04_sum_ints", &["--small"], "1249975000"),
    ("bench_05_push_pop", &["--small"], "popped:"),
    ("bench_06_struct_account", &[], "Alice:"),
    ("bench_07_struct_list", &[], "1"),
    ("bench_08_path_list_helpers", &[], "entries in .:"),
    ("bench_09_math_navigation", &[], "45.000000"),
    ("bench_10_v1_1_toolbox", &[], "v1.1 toolbox"),
    ("bench_11_task_channel_pipeline", &[], "21.000000"),
    (
        "bench_12_systems_pipeline",
        &[],
        "systems pipeline: complete",
    ),
    ("bench_13_time_budget", &[], "time budget respected"),
    ("bench_14_byte_size_budget", &[], "ByteSize budget ready"),
    ("bench_15_angle_navigation", &[], "Angle navigation ready"),
    ("bench_16_vector_navigation", &[], "Vector navigation ready"),
    ("bench_17_canvas_palette", &[], "1217011529"),
    ("bench_18_bit_registers", &[], "wrapped_sequence=0"),
    ("bench_19_file_resource", &[], "status: 0"),
];

fn invoke(cwd: &Path, args: &[&str]) -> std::process::Output {
    let binary = option_env!("CARGO_BIN_EXE_skadi").unwrap_or(env!("CARGO_BIN_EXE_skadi-cli"));
    support::execute(Path::new(binary), cwd, args, "")
}

fn successful(output: &std::process::Output, name: &str) -> String {
    assert!(
        output.status.success(),
        "{name}: {}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout.clone())
        .unwrap()
        .replace("\r\n", "\n")
}

#[test]
fn maintained_set_uses_cli_project_and_single_file_flows() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let weather =
        fs::read_to_string(root.join("benchmarks/showcase-data/sample_weather.txt")).unwrap();
    for &(name, args, expected) in CASES {
        let workspace = support::Workspace::new();
        let source = root.join(format!("benchmarks/{name}.skd"));
        let text = fs::read_to_string(&source).unwrap();
        fs::write(workspace.0.join("main.skd"), text).unwrap();
        fs::write(
            workspace.0.join("Skadi.toml"),
            format!(
                "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n[build]\nentry = \"main.skd\"\n"
            ),
        )
        .unwrap();
        fs::create_dir_all(workspace.0.join("benchmarks/showcase-data")).unwrap();
        fs::write(
            workspace
                .0
                .join("benchmarks/showcase-data/sample_weather.txt"),
            &weather,
        )
        .unwrap();
        fs::create_dir(workspace.0.join("alpha")).unwrap();
        fs::write(workspace.0.join("file.txt"), "fixture").unwrap();
        successful(
            &invoke(&workspace.0, &["format", "--check", "main.skd"]),
            name,
        );
        successful(&invoke(&workspace.0, &["check"]), name);
        successful(&invoke(&workspace.0, &["build", "--cc", &cc]), name);
        let executable = workspace.0.join("build").join(if cfg!(windows) {
            format!("{name}.exe")
        } else {
            name.to_string()
        });
        let project_output = if args.is_empty() {
            invoke(&workspace.0, &["run", "--cc", cc.as_str()])
        } else {
            // Project run currently takes build options, not program arguments.
            support::execute(&executable, &workspace.0, args, "")
        };
        let mut quick = vec![
            "quick-run",
            source.to_str().unwrap(),
            "--cc",
            cc.as_str(),
            "--",
        ];
        quick.extend_from_slice(args);
        for output in [project_output, invoke(&workspace.0, &quick)] {
            let stdout = successful(&output, name);
            let stdout = stdout
                .lines()
                .filter(|line| !line.starts_with("build ok [") && !line.starts_with("debug map:"))
                .collect::<Vec<_>>()
                .join("\n");
            assert!(stdout.contains(expected), "{name}: {stdout}");
            match name {
                "bench_01_tree" => assert!(!stdout.contains("[F]")),
                "bench_02_read_stats" => {
                    assert!(stdout.contains(&format!("chars:\n{}", weather.chars().count())))
                }
                "bench_03_find_count" => assert!(stdout.contains(&format!(
                    "count:\n{}",
                    weather.matches("temperature").count()
                ))),
                "bench_17_canvas_palette" => {
                    assert!(stdout.lines().any(|line| line.parse::<u64>().is_ok()))
                }
                "bench_19_file_resource" => {
                    assert!(stdout.contains(&format!("source bytes: {}", weather.len())));
                    assert_eq!(
                        fs::read_to_string(
                            workspace
                                .0
                                .join("benchmarks/showcase-data/file_resource_output.txt")
                        )
                        .unwrap(),
                        "Skadi File lifecycle: ok\n"
                    );
                }
                _ => {}
            }
        }
    }
}
