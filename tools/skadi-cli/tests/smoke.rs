use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

fn cli_bin() -> PathBuf {
    PathBuf::from(
        std::env::var("CARGO_BIN_EXE_skadi")
            .expect("CARGO_BIN_EXE_skadi should be available for integration tests"),
    )
}

fn unique_temp_dir(stem: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_millis();
    let dir = std::env::temp_dir().join(format!("skadi_cli_{stem}_{stamp}"));
    fs::create_dir_all(&dir).expect("temp dir should be created");
    dir
}

fn run_cli(cwd: &Path, args: &[&str]) -> std::process::Output {
    Command::new(cli_bin())
        .current_dir(cwd)
        .args(args)
        .output()
        .expect("skadi process should start")
}

fn run_cli_with_input(cwd: &Path, args: &[&str], input: &str) -> std::process::Output {
    let mut child = Command::new(cli_bin())
        .current_dir(cwd)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("skadi process should start");
    child
        .stdin
        .take()
        .expect("debug stdin should be piped")
        .write_all(input.as_bytes())
        .expect("debug commands should be written");
    child
        .wait_with_output()
        .expect("skadi process should finish")
}

fn stdout_text(out: &std::process::Output) -> String {
    String::from_utf8_lossy(&out.stdout).to_string()
}

fn stderr_text(out: &std::process::Output) -> String {
    String::from_utf8_lossy(&out.stderr).to_string()
}

fn host_compiler_ready() -> bool {
    let probes: [(&str, &[&str]); 4] = [
        ("gcc", &["--version"]),
        ("clang", &["--version"]),
        ("cc", &["--version"]),
        ("cl", &[]),
    ];
    probes.iter().any(|(program, args)| {
        Command::new(program)
            .args(*args)
            .output()
            .map(|out| out.status.success() || *program == "cl")
            .unwrap_or(false)
    })
}

fn canvas_window_ready() -> bool {
    if !cfg!(target_os = "linux") {
        return true;
    }
    Command::new("pkg-config")
        .args(["--exists", "sdl3"])
        .status()
        .is_ok_and(|status| status.success())
}

#[test]
fn experimental_canvas_batch_runs_through_cli() {
    if !host_compiler_ready() {
        return;
    }
    let dir = unique_temp_dir("canvas_batch");
    fs::create_dir(dir.join("nested")).unwrap();
    fs::write(
        dir.join("nested/Skadi.toml"),
        "[package]\nname = \"nested_fixture\"\n[build]\nexperimental_canvas_batch = false\n",
    )
    .unwrap();
    fs::write(dir.join("atlas.rgba"), [51_u8, 102, 153, 255]).unwrap();
    fs::write(
        dir.join("nested/main.skd"),
        r#"
struct SpriteDraw { Rect source Rect destination Angle angle Vec2 pivot ImageFilter filter }
fn submit_probe(edit Canvas frame, view Image atlas, view SpriteDraw List commands, Int count) {
    iterate range(count) as index {
        new SpriteDraw command = commands[index]
        frame.draw_image(view atlas, command.source, command.destination, command.angle, command.pivot, command.filter)
    }
}

new Image atlas = images.load_rgba8("atlas.rgba", 1, 1) on error { return 1 }
Canvas frame = canvas(260, 65)
Canvas expected = canvas(260, 65)
new SpriteDraw first = {source = rect(0, 0, 1, 1), destination = rect(12, 0, 64, 64), angle = 22.5deg, pivot = {x = 0.5, y = 0.5}, filter = ImageFilter.Nearest}
new SpriteDraw second = {source = first.source, destination = rect(200, 0, 80, 45), angle = 90deg, pivot = {x = 0.5, y = 0.5}, filter = ImageFilter.Linear}
new SpriteDraw List commands = [first, second]
submit_probe(edit frame, view atlas, view commands, 0)
if frame.checksum() != expected.checksum() { return 2 }
submit_probe(edit frame, view atlas, view commands, 1)
expected.draw_image(view atlas, first.source, first.destination, first.angle, first.pivot, first.filter)
if frame.checksum() != expected.checksum() { return 3 }
submit_probe(edit frame, view atlas, view commands, 2)
expected.draw_image(view atlas, second.source, second.destination, second.angle, second.pivot, second.filter)
output(frame.checksum() == expected.checksum())
"#,
    )
    .unwrap();
    for (manifest_on, setting, tiled) in [
        (false, None, false),
        (false, Some("1"), true),
        (true, None, true),
        (true, Some("0"), false),
    ] {
        let flag = if manifest_on {
            "experimental_canvas_batch = true\n"
        } else {
            ""
        };
        fs::write(
            dir.join("Skadi.toml"),
            format!(
                "[package]\nname = \"batch_fixture\"\n[build]\nentry = \"nested/main.skd\"\n{flag}"
            ),
        )
        .unwrap();
        let mut cli = Command::new(cli_bin());
        cli.current_dir(&dir).arg("run");
        if let Some(setting) = setting {
            cli.env("SKADI_EXPERIMENTAL_CANVAS_BATCH", setting);
        } else {
            cli.env_remove("SKADI_EXPERIMENTAL_CANVAS_BATCH");
        }
        let out = cli.output().unwrap();
        assert!(out.status.success(), "{}", stderr_text(&out));
        assert_eq!(stdout_text(&out).lines().last(), Some("true"));
        let generated = fs::read_to_string(dir.join("build/batch_fixture.c")).unwrap();
        assert_eq!(
            generated.contains("#define SK_CANVAS_OWNS_IMAGE_BATCH 1"),
            tiled
        );
    }
    let entry = dir.join("nested/main.skd");
    let source = fs::read_to_string(&entry).unwrap();
    for invalid_count in [-1, 3] {
        let invalid = source.replace(
            "submit_probe(edit frame, view atlas, view commands, 0)",
            &format!("submit_probe(edit frame, view atlas, view commands, {invalid_count})"),
        );
        fs::write(&entry, invalid).unwrap();
        let out = Command::new(cli_bin())
            .current_dir(&dir)
            .env("SKADI_EXPERIMENTAL_CANVAS_BATCH", "1")
            .arg("run")
            .output()
            .unwrap();
        assert!(
            !out.status.success(),
            "invalid count {invalid_count} was accepted"
        );
        assert!(
            stderr_text(&out).contains("draw_image batch count is outside the command list"),
            "{}",
            stderr_text(&out),
        );
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn native_optimization_manifest_reaches_the_host_compiler() {
    let Some(cc) = ["gcc", "clang", "cc"].into_iter().find(|cc| {
        Command::new(cc)
            .arg("--version")
            .output()
            .is_ok_and(|output| output.status.success())
    }) else {
        return;
    };
    let dir = unique_temp_dir("native_optimization");
    fs::write(
        dir.join("main.skd"),
        "external fn optimized() returns Bool\noutput(optimized())\n",
    )
    .unwrap();
    fs::write(
        dir.join("probe.c"),
        "#include <stdbool.h>\nbool optimized(void) {\n#ifdef __OPTIMIZE__\nreturn true;\n#else\nreturn false;\n#endif\n}\n",
    )
    .unwrap();
    let manifest = "[package]\nname = \"optimization_probe\"\n[build]\nentry = \"main.skd\"\n[native]\nsources = [\"probe.c\"]\n";
    for (setting, expected) in [
        ("", "false"),
        ("optimization = 0\n", "false"),
        ("optimization = 2\n", "true"),
    ] {
        fs::write(dir.join("Skadi.toml"), format!("{manifest}{setting}")).unwrap();
        let output = run_cli(&dir, &["run", "--cc", cc]);
        assert!(output.status.success(), "{}", stderr_text(&output));
        assert_eq!(stdout_text(&output).lines().last(), Some(expected));
    }
    let debug = run_cli_with_input(
        &dir,
        &["debug", "--cc", cc, "--break", "main.skd:2"],
        "continue\n",
    );
    assert!(debug.status.success(), "{}", stderr_text(&debug));
    assert!(stdout_text(&debug).lines().any(|line| line == "false"));

    fs::write(
        dir.join("Skadi.toml"),
        format!("{manifest}optimization = 1\n"),
    )
    .unwrap();
    let invalid = run_cli(&dir, &["check"]);
    assert!(!invalid.status.success());
    assert!(stderr_text(&invalid).contains("native.optimization"));
}

#[test]
fn installed_cli_identity_and_help_match_supported_commands() {
    let cwd = Path::new(env!("CARGO_MANIFEST_DIR"));
    let version = run_cli(cwd, &["--version"]);
    assert!(version.status.success());
    assert_eq!(
        stdout_text(&version).trim(),
        concat!("skadi ", env!("CARGO_PKG_VERSION"))
    );

    let help = run_cli(cwd, &["--help"]);
    assert!(help.status.success());
    let text = stdout_text(&help);
    for command in [
        "new <name>",
        "init",
        "check",
        "analyze [--json]",
        "build [--target name] [--cc compiler]",
        "run [--target name] [--cc compiler]",
        "debug [-b file.skd:line] [--cc compiler]",
        "quick-run <file.skd> [--cc compiler]",
        "embedded <command>",
        "target list",
        "tui",
        "format [--check]",
        "doctor",
    ] {
        assert!(text.contains(command), "help is missing {command}");
    }

    let quick_help = run_cli(cwd, &["quick-run", "--help"]);
    assert!(quick_help.status.success());
    assert!(stdout_text(&quick_help).contains("--cc <compiler>"));
}

#[test]
fn compatibility_binary_and_non_interactive_tui_are_explicit() {
    let cwd = Path::new(env!("CARGO_MANIFEST_DIR"));
    let old = Command::new(env!("CARGO_BIN_EXE_skadi-cli"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(old.status.success());
    assert_eq!(
        stdout_text(&old).trim(),
        concat!("skadi ", env!("CARGO_PKG_VERSION"))
    );
    let tui = run_cli(cwd, &["tui"]);
    assert!(!tui.status.success());
    assert!(stderr_text(&tui).contains("interactive terminal"));
    assert!(!stdout_text(&tui).contains('\x1b'));
}

#[test]
fn canvas_input_showcase_checks_formats_and_builds_through_cli() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("examples/canvas-input");
    let project = unique_temp_dir("canvas_input_showcase");
    fs::create_dir_all(project.join("src")).expect("create showcase source dir");
    fs::copy(source.join("Skadi.toml"), project.join("Skadi.toml"))
        .expect("copy showcase manifest");
    fs::copy(source.join("src/main.skd"), project.join("src/main.skd"))
        .expect("copy showcase entry");

    for args in [&["check"][..], &["format", "--check"][..]] {
        let result = run_cli(&project, args);
        assert!(
            result.status.success(),
            "skadi {} failed: {}{}",
            args.join(" "),
            stdout_text(&result),
            stderr_text(&result)
        );
    }
    if host_compiler_ready() && canvas_window_ready() {
        let build = run_cli(&project, &["build"]);
        assert!(
            build.status.success(),
            "skadi build failed: {}{}",
            stdout_text(&build),
            stderr_text(&build)
        );
        let binary = project.join("build").join(if cfg!(windows) {
            "canvas_input.exe"
        } else {
            "canvas_input"
        });
        assert!(binary.is_file(), "missing {}", binary.display());
    }

    fs::remove_dir_all(project).expect("remove showcase project");
}

#[test]
fn doctor_and_target_list_smoke() {
    let temp = unique_temp_dir("doctor");

    let doctor = run_cli(&temp, &["doctor"]);
    assert!(
        doctor.status.success(),
        "doctor failed: {}",
        stderr_text(&doctor)
    );
    let doctor_out = stdout_text(&doctor);
    assert!(doctor_out.contains("skadi doctor"));
    assert!(doctor_out.contains("Host compiler candidates:"));
    assert!(doctor_out.contains("Target toolchain availability:"));

    let targets = run_cli(&temp, &["target", "list"]);
    assert!(
        targets.status.success(),
        "target list failed: {}",
        stderr_text(&targets)
    );
    let targets_out = stdout_text(&targets);
    assert!(targets_out.contains("host"));
    assert!(targets_out.contains("x86_64-w64-mingw32"));
    assert!(targets_out.contains("x86_64-unknown-linux-gnu"));
    assert!(targets_out.contains("esp32-idf"));
    assert!(targets_out.contains("static=true"));

    let debug_help = run_cli(&temp, &["debug", "--help"]);
    assert!(
        debug_help.status.success(),
        "debug help failed: {}",
        stderr_text(&debug_help)
    );
    let debug_help_out = stdout_text(&debug_help);
    assert!(debug_help_out.contains("skadi debug"));
    assert!(debug_help_out.contains("continue (c), step (s), quit (q)"));

    let _ = fs::remove_dir_all(temp);
}

#[test]
fn embedded_prepare_stages_an_idf_project_without_sdk() {
    let temp = unique_temp_dir("embedded_prepare");
    let init = run_cli(&temp, &["init"]);
    assert!(init.status.success(), "init failed: {}", stderr_text(&init));
    fs::write(
        temp.join("src/main.skd"),
        "Channel(Int) ticks = channel(2)\nInterrupt timer = interrupts.periodic(10ms)\non interrupt timer {\n    ticks.try_send(1)\n}\nInterrupt button = interrupts.gpio(4, InterruptEdge.Falling, GpioPull.Up)\non interrupt button {\n    ticks.try_send(2)\n}\nticks.close()\n",
    )
    .expect("write embedded entry");
    let manifest_path = temp.join("Skadi.toml");
    let mut manifest = fs::read_to_string(&manifest_path).expect("read manifest");
    manifest.push_str(
        "\n[embedded]\nchip = \"esp32c3\"\nallocation = \"static\"\ntask_stack_bytes = 4096\ntask_priority = 2\ntask_core = \"0\"\n",
    );
    fs::write(&manifest_path, manifest).expect("write embedded manifest");

    let prepare = run_cli(&temp, &["embedded", "prepare"]);
    assert!(
        prepare.status.success(),
        "embedded prepare failed: {}",
        stderr_text(&prepare)
    );
    let output = stdout_text(&prepare);
    assert!(output.contains("ESP-IDF project prepared"), "{output}");
    let generated = temp.join("build/esp32-idf/main/skadi_program.c");
    let cmake = temp.join("build/esp32-idf/main/CMakeLists.txt");
    assert!(generated.is_file());
    assert!(cmake.is_file());
    let c = fs::read_to_string(generated).expect("read generated embedded C");
    assert!(c.contains("void app_main(void)"));
    assert!(c.contains("gptimer_new_timer"));
    assert!(c.contains("gpio_isr_handler_add"));
    assert!(c.contains("xQueueSendFromISR"));
    assert!(c.contains("xQueueCreateStatic"));
    assert!(c.contains("#define SKADI_TASK_PRIORITY 2"));
    let root_cmake =
        fs::read_to_string(temp.join("build/esp32-idf/CMakeLists.txt")).expect("root cmake");
    assert!(root_cmake.contains("set(IDF_TARGET \"esp32c3\""));

    let _ = fs::remove_dir_all(temp);
}

#[test]
fn tui_help_and_smoke_mode_work() {
    let temp = unique_temp_dir("tui_smoke");

    let help = run_cli(&temp, &["tui", "--help"]);
    assert!(
        help.status.success(),
        "tui help failed: {}",
        stderr_text(&help)
    );
    let help_out = stdout_text(&help);
    assert!(help_out.contains("skadi tui"));
    assert!(help_out.contains(concat!(
        "Full-screen interactive workflow for Skadi v",
        env!("CARGO_PKG_VERSION")
    )));

    let smoke = run_cli(&temp, &["tui", "--smoke-test"]);
    assert!(
        smoke.status.success(),
        "tui smoke failed: {}",
        stderr_text(&smoke)
    );
    assert!(stdout_text(&smoke).contains("tui smoke ok"));

    let _ = fs::remove_dir_all(temp);
}

#[test]
fn new_check_and_optional_build_run_smoke() {
    let temp = unique_temp_dir("new_flow");

    let created = run_cli(&temp, &["new", "hello_smoke"]);
    assert!(
        created.status.success(),
        "new failed: {}",
        stderr_text(&created)
    );
    assert!(stdout_text(&created).contains("Created Skadi project"));

    let project_dir = temp.join("hello_smoke");
    assert!(project_dir.join("Skadi.toml").exists());
    assert!(project_dir.join("src").join("main.skd").exists());

    let check = run_cli(&project_dir, &["check"]);
    assert!(
        check.status.success(),
        "check failed: {}",
        stderr_text(&check)
    );
    assert!(stdout_text(&check).contains("check ok:"));

    let format_check = run_cli(&project_dir, &["format", "--check"]);
    assert!(
        format_check.status.success(),
        "fresh project needs formatting: {}",
        stdout_text(&format_check)
    );

    if host_compiler_ready() {
        let build = run_cli(&project_dir, &["build"]);
        assert!(
            build.status.success(),
            "build failed: {}",
            stderr_text(&build)
        );
        assert!(stdout_text(&build).contains("build ok [host]:"));
        assert!(stdout_text(&build).contains("debug map:"));
        let build_dir = project_dir.join("build");
        assert!(build_dir.exists());
        let debug_map_path = build_dir.join("hello_smoke.skadi-debug.json");
        assert!(debug_map_path.exists());
        let debug_map: serde_json::Value = serde_json::from_slice(
            &fs::read(&debug_map_path).expect("debug map should be readable"),
        )
        .expect("debug map should be valid JSON");
        assert_eq!(debug_map["schema"], "skadi.debug-map.v1");
        assert!(
            debug_map["entries"]
                .as_array()
                .is_some_and(|entries| !entries.is_empty())
        );
        let generated_c = fs::read_to_string(build_dir.join("hello_smoke.c")).unwrap();
        let lines = generated_c.lines().collect::<Vec<_>>();
        for entry in debug_map["entries"].as_array().unwrap() {
            let id = entry["statement_id"].as_str().expect("statement id");
            let start = entry["generated"]["start_line"].as_u64().unwrap() as usize;
            let end = entry["generated"]["end_line"].as_u64().unwrap() as usize;
            assert!(start > 0 && end >= start && end <= lines.len());
            assert!(lines[start - 1].contains(id));
            assert!(lines[end - 1].contains(&format!("SK-END@{id}")));
        }

        let run = run_cli(&project_dir, &["run"]);
        assert!(run.status.success(), "run failed: {}", stderr_text(&run));
        let run_out = stdout_text(&run);
        assert!(run_out.contains("build ok [host]:"));
        assert!(run_out.contains("Hello from Skadi"));
    }

    let _ = fs::remove_dir_all(temp);
}

#[test]
fn native_c_source_builds_and_runs_through_project_manifest() {
    if !host_compiler_ready() {
        return;
    }
    let project_dir = unique_temp_dir("native_c_flow");
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("examples/c-abi");
    fs::create_dir_all(project_dir.join("src")).expect("create source directory");
    fs::create_dir_all(project_dir.join("native")).expect("create native directory");
    fs::copy(fixture.join("Skadi.toml"), project_dir.join("Skadi.toml"))
        .expect("copy manifest fixture");
    fs::copy(
        fixture.join("src/main.skd"),
        project_dir.join("src/main.skd"),
    )
    .expect("copy Skadi fixture");
    fs::copy(
        fixture.join("src/sensor.skd"),
        project_dir.join("src/sensor.skd"),
    )
    .expect("copy Skadi binding fixture");
    fs::copy(
        fixture.join("native/sensor.c"),
        project_dir.join("native/sensor.c"),
    )
    .expect("copy native fixture");

    let check = run_cli(&project_dir, &["check"]);
    assert!(
        check.status.success(),
        "native check failed: {}",
        stderr_text(&check)
    );
    let run = run_cli(&project_dir, &["run"]);
    assert!(
        run.status.success(),
        "native run failed: {}",
        stderr_text(&run)
    );
    let stdout = stdout_text(&run);
    assert!(stdout.contains("Calibrated reading: 400"), "{stdout}");
    assert!(stdout.contains("Reading valid: true"), "{stdout}");
    assert!(stdout.contains("Reading confidence: 0.75"), "{stdout}");
    assert!(stdout.contains("Packet checksum: 60 -> 63"), "{stdout}");
    assert!(
        stdout.contains("Opaque handle value: 400 -> 405"),
        "{stdout}"
    );
    assert!(stdout.contains("Handle allocation failed"), "{stdout}");

    let _ = fs::remove_dir_all(project_dir);
}

#[test]
fn debug_breakpoint_and_step_smoke() {
    if !host_compiler_ready() {
        return;
    }
    let temp = unique_temp_dir("debug_flow");
    let created = run_cli(&temp, &["new", "debug_smoke"]);
    assert!(
        created.status.success(),
        "new failed: {}",
        stderr_text(&created)
    );
    let project_dir = temp.join("debug_smoke");
    let debug = run_cli_with_input(
        &project_dir,
        &["debug", "--break", "src/main.skd:1"],
        "step\ncontinue\n",
    );
    assert!(
        debug.status.success(),
        "debug failed: {}",
        stderr_text(&debug)
    );
    let stdout = stdout_text(&debug);
    let stderr = stderr_text(&debug);
    assert!(stdout.contains("debug build ok [host]:"));
    assert!(stdout.contains("breakpoint src/main.skd:1:1"));
    assert!(stdout.contains("Hello from Skadi"));
    assert!(stderr.matches("[SKADI-DEBUG] stopped at").count() >= 2);
    assert!(stderr.contains("main.skd:1:1"));
    assert!(stderr.contains("main.skd:3:1"));

    fs::write(
        project_dir.join("src").join("worker.skd"),
        "fn helper(Int value) Int {\n    new Int result = value + 1\n    return result\n}\n",
    )
    .expect("worker source should be written");
    fs::write(
        project_dir.join("src").join("main.skd"),
        "import \"./worker.skd\"\nnew Int result = helper(6)\noutput(result)\n",
    )
    .expect("entry source should be written");
    let imported_debug = run_cli_with_input(
        &project_dir,
        &["debug", "--break", "src/worker.skd:2"],
        "continue\n",
    );
    assert!(
        imported_debug.status.success(),
        "imported debug failed: {}",
        stderr_text(&imported_debug)
    );
    assert!(
        stdout_text(&imported_debug).contains("breakpoint src/worker.skd:2:5"),
        "imported breakpoint should resolve to its source file"
    );
    let imported_stderr = stderr_text(&imported_debug);
    assert!(imported_stderr.contains("worker.skd:2:5"));
    assert!(imported_stderr.contains("#0 helper"));
    assert!(imported_stderr.contains("value: Int = 6"));

    let _ = fs::remove_dir_all(temp);
}

#[test]
fn debug_serializes_breakpoints_from_five_tasks() {
    if !host_compiler_ready() {
        return;
    }
    let temp = unique_temp_dir("debug_tasks");
    let created = run_cli(&temp, &["new", "debug_tasks"]);
    assert!(
        created.status.success(),
        "new failed: {}",
        stderr_text(&created)
    );
    let project_dir = temp.join("debug_tasks");
    fs::write(
        project_dir.join("src").join("main.skd"),
        include_str!("../../../examples/concurrency/01_five_workers.skd"),
    )
    .expect("task debug source should be written");

    let debug = run_cli_with_input(
        &project_dir,
        &["debug", "--break", "src/main.skd:2"],
        "continue\ncontinue\ncontinue\ncontinue\ncontinue\n",
    );
    assert!(
        debug.status.success(),
        "task debug failed: {}",
        stderr_text(&debug)
    );
    let stdout = stdout_text(&debug);
    let stderr = stderr_text(&debug);
    assert!(stdout.lines().any(|line| line.trim() == "55"));
    assert_eq!(stderr.matches("[SKADI-DEBUG] stopped at").count(), 5);
    assert_eq!(stderr.matches("#0 square_and_send").count(), 5);
    for value in 1..=5 {
        assert!(
            stderr.contains(&format!("value: Int = {value}")),
            "missing worker value {value}: {stderr}"
        );
    }

    let _ = fs::remove_dir_all(temp);
}

#[test]
fn analyze_json_reports_lifecycle_facts_and_frontend_failures() {
    let temp = unique_temp_dir("analyze_json");
    let init = run_cli(&temp, &["init"]);
    assert!(init.status.success(), "init failed: {}", stderr_text(&init));
    fs::write(
        temp.join("src").join("main.skd"),
        r#"fn worker(Channel(Int) jobs) {
    new Int value = 0
    value = jobs.receive() on error {
        if stopping {
            pass
        }
        pass
    }
    output(value)
}

Channel(Int) jobs = channel(1)
Task worker_task = run worker(jobs)
jobs.send(7)
jobs.close() on error {
    pass
}
wait worker_task
"#,
    )
    .expect("analysis source should be writable");

    let analyzed = run_cli(&temp, &["analyze", "--json"]);
    assert!(
        analyzed.status.success(),
        "analyze failed: stdout={} stderr={}",
        stdout_text(&analyzed),
        stderr_text(&analyzed),
    );
    let report: serde_json::Value =
        serde_json::from_slice(&analyzed.stdout).expect("analysis output should be JSON");
    assert_eq!(report["schema"], "skadi.analysis.v1");
    assert_eq!(report["ok"], true);
    let facts = report["facts"].as_array().expect("facts array");
    assert!(facts.iter().any(|fact| fact["code"] == "SC-AN-311"));
    assert!(
        facts
            .iter()
            .any(|fact| fact["subject"]["kind"] == "channel")
    );
    assert!(facts.iter().all(|fact| fact["id"].is_string()));

    fs::write(temp.join("src").join("main.skd"), "output(missing_value)\n")
        .expect("invalid source should be writable");
    let failed = run_cli(&temp, &["analyze", "--json"]);
    assert!(!failed.status.success());
    let report: serde_json::Value =
        serde_json::from_slice(&failed.stdout).expect("failure output should be JSON");
    assert_eq!(report["ok"], false);
    assert_eq!(report["source"], "frontend");
    assert!(
        report["diagnostics"]
            .as_array()
            .is_some_and(|items| !items.is_empty())
    );

    let _ = fs::remove_dir_all(temp);
}

#[test]
fn quick_run_executes_one_file_without_manifest_and_forwards_arguments() {
    let temp = unique_temp_dir("quick_run");
    let help = run_cli(&temp, &["quick-run", "--help"]);
    assert!(help.status.success(), "quick-run help failed");
    assert!(stdout_text(&help).contains("without Skadi.toml"));

    if !host_compiler_ready() {
        eprintln!("Skipping quick-run native smoke: no host C compiler.");
        let _ = fs::remove_dir_all(temp);
        return;
    }

    fs::write(
        temp.join("hello.skd"),
        r#"new Text List cli_args = args() on error { return 1 }
output("single file")
output(len(cli_args))
iterate cli_args as cli_arg {
    output(cli_arg)
}
"#,
    )
    .expect("single-file source should be writable");

    let run = run_cli(
        &temp,
        &["quick-run", "hello.skd", "--", "first", "--second"],
    );
    assert!(
        run.status.success(),
        "quick-run failed: {}",
        stderr_text(&run)
    );
    let stdout = stdout_text(&run);
    assert!(stdout.contains("single file"), "{stdout}");
    assert!(stdout.contains("2"), "{stdout}");
    assert!(stdout.contains("first"), "{stdout}");
    assert!(stdout.contains("--second"), "{stdout}");
    assert!(stderr_text(&run).contains("quick-run [host]"));
    assert!(!temp.join("Skadi.toml").exists());
    assert!(!temp.join("build").exists());

    let _ = fs::remove_dir_all(temp);
}

#[test]
fn task_runtime_builds_and_runs_through_official_cli() {
    if !host_compiler_ready() {
        eprintln!("Skipping CLI Task runtime smoke: no host C compiler.");
        return;
    }
    let temp = unique_temp_dir("task_runtime");
    let init = run_cli(&temp, &["init"]);
    assert!(init.status.success(), "init failed: {}", stderr_text(&init));
    fs::write(
        temp.join("src").join("main.skd"),
        r#"fn worker(Int worker_id, Channel(Int) events) {
    while not stopping {
        pass
    }
    events.send(worker_id)
}

fn calculate(Int base) Int {
    return base + 7
}

Channel(Int) events = channel(1)
Task worker_task = run worker(42, events)
Task(Int) result_task = run calculate(42)
stop worker_task
new Int worker_event = events.receive()
wait worker_task
new Int result = wait result_task
output(worker_event)
output(result)
output("task joined")
"#,
    )
    .expect("task entry should be writable");

    let check = run_cli(&temp, &["check"]);
    assert!(
        check.status.success(),
        "task check failed: {}",
        stderr_text(&check)
    );
    let build = run_cli(&temp, &["build"]);
    assert!(
        build.status.success(),
        "task build failed: {}",
        stderr_text(&build)
    );
    let run = run_cli(&temp, &["run"]);
    assert!(
        run.status.success(),
        "task run failed: {}",
        stderr_text(&run)
    );
    let output = stdout_text(&run);
    assert!(output.contains("42"), "{output}");
    assert!(output.contains("49"), "{output}");
    assert!(output.contains("task joined"), "{output}");

    let _ = fs::remove_dir_all(temp);
}

#[test]
fn list_index_assignment_formats_and_quick_runs_through_cli() {
    let temp = unique_temp_dir("index_assignment");
    fs::write(
        temp.join("values.skd"),
        "new Int List values = [1, 2]\nvalues[0] = values[1] + 40\noutput(values[0])\n",
    )
    .expect("write indexed assignment source");
    let format = run_cli(&temp, &["format", "values.skd"]);
    assert!(
        format.status.success(),
        "format failed: {}",
        stderr_text(&format)
    );
    let check = run_cli(&temp, &["format", "--check", "values.skd"]);
    assert!(
        check.status.success(),
        "format check failed: {}",
        stderr_text(&check)
    );
    if host_compiler_ready() {
        let run = run_cli(&temp, &["quick-run", "values.skd"]);
        assert!(
            run.status.success(),
            "quick-run failed: {}",
            stderr_text(&run)
        );
        assert_eq!(stdout_text(&run).trim(), "42");
    } else {
        eprintln!("Skipping indexed assignment native CLI smoke: no host C compiler.");
    }
    let _ = fs::remove_dir_all(temp);
}

#[test]
fn init_and_check_smoke() {
    let temp = unique_temp_dir("init_flow");

    let init = run_cli(&temp, &["init"]);
    assert!(init.status.success(), "init failed: {}", stderr_text(&init));
    assert!(stdout_text(&init).contains("Initialized Skadi project"));
    assert!(temp.join("Skadi.toml").exists());
    assert!(temp.join("src").join("main.skd").exists());

    let check = run_cli(&temp, &["check"]);
    assert!(
        check.status.success(),
        "check failed after init: {}",
        stderr_text(&check)
    );
    assert!(stdout_text(&check).contains("check ok:"));

    let _ = fs::remove_dir_all(temp);
}

#[test]
fn local_package_dependency_checks_and_runs_through_manifest() {
    let workspace = unique_temp_dir("local_dependency");
    let app = workspace.join("app");
    let package = workspace.join("math-kit");
    fs::create_dir_all(app.join("src")).expect("app source dir");
    fs::create_dir_all(package.join("src")).expect("package source dir");
    fs::write(
        app.join("Skadi.toml"),
        "[package]\nname = \"package_demo\"\nversion = \"0.1.0\"\nedition = \"v1\"\n\n[build]\nentry = \"src/main.skd\"\n\n[numeric]\nint = \"target\"\n\n[dependencies]\nmath_kit = \"../math-kit\"\n",
    )
    .expect("app manifest");
    fs::write(
        package.join("Skadi.toml"),
        "[package]\nname = \"math-kit\"\nversion = \"0.1.0\"\nedition = \"v1\"\n",
    )
    .expect("package manifest");
    fs::write(
        package.join("src/answer.skd"),
        "fn answer() Int {\n    return 42\n}\n",
    )
    .expect("package source");
    fs::write(
        app.join("src/main.skd"),
        "import \"math_kit/src/answer.skd\" as meaning\noutput(meaning.answer())\n",
    )
    .expect("app source");

    let check = run_cli(&app, &["check"]);
    assert!(
        check.status.success(),
        "package check failed: {}",
        stderr_text(&check)
    );
    assert!(stdout_text(&check).contains("check ok:"));

    if host_compiler_ready() {
        let run = run_cli(&app, &["run"]);
        assert!(
            run.status.success(),
            "package run failed: {}",
            stderr_text(&run)
        );
        assert!(stdout_text(&run).contains("42"));
    }

    let _ = fs::remove_dir_all(workspace);
}

#[test]
fn check_applies_project_int_width() {
    let temp = unique_temp_dir("int_width");
    let init = run_cli(&temp, &["init"]);
    assert!(init.status.success(), "init failed: {}", stderr_text(&init));

    let manifest_path = temp.join("Skadi.toml");
    let manifest = fs::read_to_string(&manifest_path).expect("manifest should be readable");
    fs::write(
        &manifest_path,
        manifest.replace("int = \"target\"", "int = \"i8\""),
    )
    .expect("manifest should be writable");

    let entry = temp.join("src").join("main.skd");
    fs::write(&entry, "new Int too_large = 128\n").expect("entry should be writable");
    let rejected = run_cli(&temp, &["check"]);
    assert!(!rejected.status.success());
    assert!(stderr_text(&rejected).contains("SC-CG-302"));

    fs::write(&entry, "new i16 allowed = 128\n").expect("entry should be writable");
    let accepted = run_cli(&temp, &["check"]);
    assert!(
        accepted.status.success(),
        "fixed-width value should pass: {}",
        stderr_text(&accepted)
    );

    let _ = fs::remove_dir_all(temp);
}

#[test]
fn format_rewrites_project_entry() {
    let temp = unique_temp_dir("format_flow");

    let init = run_cli(&temp, &["init"]);
    assert!(init.status.success(), "init failed: {}", stderr_text(&init));

    let entry = temp.join("src").join("main.skd");
    fs::write(
        &entry,
        "fn  add( Int a,b) Int{\nnew sum= a+b\nreturn sum\n}\n",
    )
    .expect("entry should be writable");

    let format = run_cli(&temp, &["format"]);
    assert!(
        format.status.success(),
        "format failed: {}",
        stderr_text(&format)
    );
    let format_out = stdout_text(&format);
    assert!(format_out.contains("formatted"));
    assert!(format_out.contains("format ok: 1 file(s), 1 changed"));

    let rewritten = fs::read_to_string(&entry).expect("formatted file should be readable");
    assert_eq!(
        rewritten,
        "fn add(Int a, b) returns Int {\n    new sum = a + b\n    return sum\n}\n"
    );

    let _ = fs::remove_dir_all(temp);
}

#[test]
fn format_check_passes_for_canonical_file() {
    let temp = unique_temp_dir("format_check_ok");

    let init = run_cli(&temp, &["init"]);
    assert!(init.status.success(), "init failed: {}", stderr_text(&init));

    let entry = temp.join("src").join("main.skd");
    fs::write(
        &entry,
        "fn add(Int a, b) returns Int {\n    new sum = a + b\n    return sum\n}\n",
    )
    .expect("entry should be writable");

    let check = run_cli(&temp, &["format", "--check"]);
    assert!(
        check.status.success(),
        "format --check failed unexpectedly: {}",
        stderr_text(&check)
    );
    let out = stdout_text(&check);
    assert!(out.contains("ok "));
    assert!(out.contains("format check ok: 1 file(s)"));

    let _ = fs::remove_dir_all(temp);
}

#[test]
fn format_check_fails_without_rewriting_file() {
    let temp = unique_temp_dir("format_check_fail");

    let init = run_cli(&temp, &["init"]);
    assert!(init.status.success(), "init failed: {}", stderr_text(&init));

    let entry = temp.join("src").join("main.skd");
    let ugly = "fn  add( Int a,b) Int{\nnew sum= a+b\nreturn sum\n}\n";
    fs::write(&entry, ugly).expect("entry should be writable");

    let check = run_cli(&temp, &["format", "--check"]);
    assert!(
        !check.status.success(),
        "format --check should fail for non-canonical file"
    );
    assert!(stdout_text(&check).contains("needs format"));
    assert!(stderr_text(&check).contains("format check failed: 1 file(s) need formatting."));

    let after = fs::read_to_string(&entry).expect("entry should remain readable");
    assert_eq!(after, ugly);

    let _ = fs::remove_dir_all(temp);
}
