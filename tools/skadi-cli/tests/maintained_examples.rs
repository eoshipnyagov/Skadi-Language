#[path = "../../../tests/support/mod.rs"]
mod support;

use std::{fs, path::Path, process::Output};

fn root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn cli(cwd: &Path, args: &[&str], input: &str) -> Output {
    let binary = option_env!("CARGO_BIN_EXE_skadi").unwrap_or(env!("CARGO_BIN_EXE_skadi-cli"));
    support::execute(Path::new(binary), cwd, args, input)
}

fn success(output: Output, case: &str) -> String {
    assert!(
        output.status.success(),
        "{case}: {}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .unwrap()
        .replace("\r\n", "\n")
}

fn copy_project(source: &Path, destination: &Path) {
    fs::create_dir_all(destination).unwrap();
    for entry in fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        if matches!(
            entry.file_name().to_str(),
            Some("build" | "target" | ".git")
        ) {
            continue;
        }
        let target = destination.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_project(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

#[test]
fn maintained_projects_check_build_and_run_with_default_cli() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let canvas_windows = support::canvas_window_supported();
    let root = root();
    let projects = [
        ("c-abi", Some("Calibrated reading:")),
        ("packages/app", Some("Package answer: 42")),
        ("canvas-input", None),
        ("canvas-text", None),
        (
            "unicode-concurrency-payloads",
            Some("Unicode snapshots: true"),
        ),
        ("unicode-numeric", Some("Double precision: true")),
        ("unicode-text-composition", Some("Preserved:")),
        ("unicode-units", Some("Monotonic: true")),
        ("unicode-vectors", Some("Snapshot:")),
        ("list-output", Some("[\"cat\", \"dog\", \"a\\0b\"]")),
        ("error-details", Some("UserError(1)")),
    ];
    for (name, expected) in projects {
        if !canvas_windows && matches!(name, "canvas-input" | "canvas-text") {
            continue;
        }
        let workspace = support::Workspace::new();
        let project = if name == "packages/app" {
            copy_project(&root.join("examples/packages"), &workspace.0);
            workspace.0.join("app")
        } else {
            copy_project(&root.join("examples").join(name), &workspace.0);
            workspace.0.clone()
        };
        success(cli(&project, &["format", "--check"], ""), name);
        success(cli(&project, &["check"], ""), name);
        success(cli(&project, &["build", "--cc", &cc], ""), name);
        // Real window projects compile here; GUI interaction is a separate gate.
        if let Some(expected) = expected {
            let stdout = success(cli(&project, &["run", "--cc", &cc], ""), name);
            assert!(stdout.contains(expected), "{name}: {stdout}");
        }
    }
    let workspace = support::Workspace::new();
    let source = root.join("examples/canvas-text/headless.skd");
    let stdout = success(
        cli(
            &workspace.0,
            &["quick-run", source.to_str().unwrap(), "--cc", &cc],
            "",
        ),
        "canvas-text/headless",
    );
    assert!(stdout.contains("24.000000 x 16.000000"), "{stdout}");
    assert!(
        stdout.lines().any(|line| line.parse::<u64>().is_ok()),
        "{stdout}"
    );
}

#[test]
fn tutorial_programs_run_and_sort_independent_unicode_snapshots() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let canvas_windows = support::canvas_window_supported();
    let root = root();
    for entry in fs::read_dir(root.join("examples/tutorial")).unwrap() {
        let source = entry.unwrap().path();
        if source.extension().and_then(|x| x.to_str()) != Some("skd") {
            continue;
        }
        let name = source.file_name().unwrap().to_str().unwrap();
        let workspace = support::Workspace::new();
        // This interactive tutorial waits for the user to close its window.
        // Compile it here, as with the maintained Canvas projects above.
        if name == "t04-canvas-hello.skd" {
            if !canvas_windows {
                continue;
            }
            let project = workspace.0.join("canvas-tutorial");
            success(cli(&workspace.0, &["new", "canvas-tutorial"], ""), name);
            fs::copy(&source, project.join("src/main.skd")).unwrap();
            success(cli(&project, &["check"], ""), name);
            success(cli(&project, &["build", "--cc", &cc], ""), name);
            continue;
        }
        success(
            cli(
                &workspace.0,
                &["format", "--check", source.to_str().unwrap()],
                "",
            ),
            name,
        );
        let input = if name == "t14-sort.skd" {
            "cat\ndog\na\nox\n"
        } else {
            "Petya\n"
        };
        let args = ["quick-run", source.to_str().unwrap(), "--cc", &cc];
        let stdout = success(cli(&workspace.0, &args, input), name);
        if name == "t14-sort.skd" {
            assert!(stdout.contains("a\nox\ncat\ndog\n"), "{stdout}");
            let unicode = success(cli(&workspace.0, &args, "猫猫\n🙂\nabc\nЯя\n"), name);
            assert!(unicode.contains("🙂\n猫猫\nЯя\nabc\n"), "{unicode}");
        }
        if matches!(
            name,
            "t04-greeting.skd" | "t06-text.skd" | "t13-decomposition.skd" | "t14-sort.skd"
        ) {
            let eof = cli(&workspace.0, &args, "");
            assert!(
                !eof.status.success(),
                "{name} must report unavailable input"
            );
        }
    }
}

#[test]
fn standalone_concurrency_ownership_and_unicode_examples_run() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let root = root();
    let mut sources = vec![root.join("examples/language/01_small_features.skd")];
    for folder in ["concurrency", "ownership"] {
        for entry in fs::read_dir(root.join("examples").join(folder)).unwrap() {
            let source = entry.unwrap().path();
            if source.extension().and_then(|x| x.to_str()) == Some("skd") {
                sources.push(source);
            }
        }
    }
    for entry in fs::read_dir(root.join("examples")).unwrap() {
        let entry = entry.unwrap();
        if entry.file_name().to_string_lossy().starts_with("unicode-") {
            let main = entry.path().join("main.skd");
            if main.is_file() {
                sources.push(main);
            }
        }
    }
    for source in sources {
        let workspace = support::Workspace::new();
        success(
            cli(
                &workspace.0,
                &["quick-run", source.to_str().unwrap(), "--cc", &cc],
                "",
            ),
            source.to_str().unwrap(),
        );
    }
}

#[test]
fn memory_factories_execute_success_read_failure_and_nested_placement() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let root = root();
    let drivers = [
        (
            "01_loaded_text_asset.skd",
            r#"
Memory assets = memory(64kb) on error { return 1 }
new LoadedText loaded = load_text(assets, "fixture.txt") on error { return 2 }
output(loaded.content)
loaded = load_text(assets, "missing.txt") on error { output("read rejected") }
output(loaded.content)
"#,
            &["Я🙂", "read rejected", "Я🙂"][..],
        ),
        (
            "02_local_scratch_preview.skd",
            r#"
output(preview_file("fixture.txt"))
output(preview_file("missing.txt"))
"#,
            &["Я🙂", "0", "3"][..],
        ),
        (
            "03_sensor_batch_external_memory.skd",
            r#"
Memory frame = memory(64kb) on error { return 1 }
new Int List readings = collect_batch(frame)
output(len(readings))
output(readings[2])
"#,
            &["3", "30"][..],
        ),
        (
            "04_explicit_recovery.skd",
            r#"
Memory assets = memory(64kb) on error { return 1 }
new ConfigText good = load_config(assets, "fixture.txt")
output(good.content)
output(good.fallback_used)
new ConfigText missing = load_config(assets, "missing.txt")
output(missing.content)
output(missing.fallback_used)
"#,
            &["Я🙂", "false", "read failed", "true"][..],
        ),
        (
            "05_nested_scratch_inside_result_region.skd",
            r#"
Memory assets = memory(64kb) on error { return 1 }
Memory scratch = memory(64kb) on error { return 2 }
new LoadedSnippet good = load_with_preview(assets, scratch, "fixture.txt") on error { return 3 }
output(good.content)
good = load_with_preview(assets, scratch, "missing.txt") on error { output("read rejected") }
output(good.content)
"#,
            &["Я🙂", "Я🙂", "read rejected", "Я🙂"][..],
        ),
    ];
    for (name, driver, expected) in drivers {
        let workspace = support::Workspace::new();
        let source = fs::read_to_string(root.join("examples/memory/positive").join(name)).unwrap();
        fs::write(workspace.0.join("main.skd"), format!("{source}\n{driver}")).unwrap();
        fs::write(workspace.0.join("fixture.txt"), "Я🙂").unwrap();
        let stdout = success(
            cli(&workspace.0, &["quick-run", "main.skd", "--cc", &cc], ""),
            name,
        );
        let lines: Vec<_> = stdout
            .lines()
            .filter(|line| !line.starts_with("build ok [") && !line.starts_with("debug map:"))
            .collect();
        assert_eq!(lines, expected, "{name}");
    }
    let workspace = support::Workspace::new();
    let source = root.join("examples/memory/positive/06_extended_regions.skd");
    let stdout = success(
        cli(
            &workspace.0,
            &["quick-run", source.to_str().unwrap(), "--cc", &cc],
            "",
        ),
        "extended regions",
    );
    assert!(stdout.contains("bounded packet"), "{stdout}");
    assert!(!stdout.contains("memory is full"), "{stdout}");
}

#[test]
fn memory_failure_examples_keep_boundaries_and_negative_diagnostics() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let root = root();
    let cases = [
        (
            "01_loaded_text_asset.skd",
            r#"
Memory tiny = memory(1b) on error { return 1 }
new LoadedText loaded = {content = "old"}
loaded = load_text(tiny, "fixture.txt") on error { output("allocation rejected") }
output(loaded.content)
"#,
            &["allocation rejected", "old"][..],
        ),
        (
            "04_explicit_recovery.skd",
            r#"
Memory tiny = memory(1b) on error { return 1 }
new ConfigText config = load_config(tiny, "fixture.txt")
output(config.content)
output(config.fallback_used)
"#,
            &["read failed", "true"][..],
        ),
        (
            "05_nested_scratch_inside_result_region.skd",
            r#"
Memory assets = memory(64kb) on error { return 1 }
Memory scratch = memory(1b) on error { return 2 }
new LoadedSnippet loaded = {content = "old"}
loaded = load_with_preview(assets, scratch, "fixture.txt") on error { output("read rejected") }
output(loaded.content)
"#,
            &["read rejected", "old"][..],
        ),
    ];
    for (name, driver, expected) in cases {
        let workspace = support::Workspace::new();
        let source = fs::read_to_string(root.join("examples/memory/positive").join(name)).unwrap();
        fs::write(workspace.0.join("main.skd"), format!("{source}\n{driver}")).unwrap();
        fs::write(workspace.0.join("fixture.txt"), "Я🙂").unwrap();
        let stdout = success(
            cli(&workspace.0, &["quick-run", "main.skd", "--cc", &cc], ""),
            name,
        );
        let lines: Vec<_> = stdout
            .lines()
            .filter(|line| !line.starts_with("build ok [") && !line.starts_with("debug map:"))
            .collect();
        assert_eq!(lines, expected, "{name}");
    }
    let workspace = support::Workspace::new();
    copy_project(
        &root.join("examples/memory/large"),
        &workspace.0.join("examples/memory/large"),
    );
    let stdout = success(
        cli(
            &workspace.0,
            &[
                "quick-run",
                "examples/memory/large/01_log_analyzer.skd",
                "--cc",
                &cc,
            ],
            "",
        ),
        "memory log analyzer",
    );
    assert!(stdout.contains("total lines\n8\n"), "{stdout}");
    assert!(stdout.contains("alert lines\n6\n"), "{stdout}");
    for (name, code) in [
        ("01_local_memory_return_escape.skd", "SC-SEM-061"),
        ("02_in_block_clear.skd", "SC-SEM-060"),
        ("03_memory_in_struct.skd", "SC-SEM-062"),
        ("04_memory_list.skd", "SC-SEM-062"),
        ("05_memory_copy_assignment.skd", "SC-SEM-062"),
        ("06_use_after_clear.skd", "SC-SEM-061"),
        ("07_store_into_longer_lived_owner.skd", "SC-SEM-061"),
        ("08_nested_same_memory_place_in.skd", "SC-SEM-060"),
    ] {
        let source = root.join("examples/memory/negative").join(name);
        let output = cli(
            &workspace.0,
            &["quick-run", source.to_str().unwrap(), "--cc", &cc],
            "",
        );
        assert!(!output.status.success(), "{name} must fail");
        let errors = String::from_utf8_lossy(&output.stderr);
        assert!(errors.contains(code), "{name}: {errors}");
        assert!(errors.contains("Skadi frontend error"), "{name}: {errors}");
    }
}
