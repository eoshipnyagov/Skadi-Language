use std::fs;
use std::path::Path;
use std::process::{Command, Output};

struct Workspace(std::path::PathBuf);
impl Workspace {
    fn new() -> Self {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "skadi_unicode_cli_{}_{}",
            std::process::id(),
            stamp
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    fn write(&self, name: &str, text: &str) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
}
impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn cli(cwd: &Path, args: &[&str]) -> Output {
    let binary = option_env!("CARGO_BIN_EXE_skadi").unwrap_or(env!("CARGO_BIN_EXE_skadi-cli"));
    Command::new(binary)
        .current_dir(cwd)
        .args(args)
        .output()
        .unwrap()
}
fn success(output: &Output) {
    assert!(output.status.success(), "{output:?}");
}
fn manifest() -> &'static str {
    "[package]\nname = \"unicode_default\"\nversion = \"0.1.0\"\n[build]\nentry = \"src/main.skd\"\n"
}
fn compiler() -> bool {
    ["gcc", "clang", "cc"].iter().any(|name| {
        Command::new(name)
            .arg("--version")
            .output()
            .is_ok_and(|o| o.status.success())
    })
}

fn canvas_windows_available() -> bool {
    if !cfg!(target_os = "linux") {
        return true;
    }
    Command::new("pkg-config")
        .args(["--exists", "sdl3"])
        .status()
        .is_ok_and(|status| status.success())
}

#[test]
fn default_cli_composes_unicode_text_and_preserves_failed_symbol_conversions() {
    let workspace = Workspace::new();
    success(&cli(&workspace.0, &["init"]));
    workspace.write("Skadi.toml", manifest());
    workspace.write(
        "src/main.skd",
        include_str!("../../../examples/unicode-text-composition/main.skd"),
    );
    success(&cli(&workspace.0, &["format", "--check"]));
    success(&cli(&workspace.0, &["check"]));
    if !compiler() {
        assert!(
            std::env::var_os("SKADI_REQUIRE_NATIVE_TESTS").is_none(),
            "native CLI tests require a compiler"
        );
        return;
    }
    success(&cli(&workspace.0, &["build"]));
    for args in [vec!["run"], vec!["quick-run", "src/main.skd"]] {
        let output = cli(&workspace.0, &args);
        success(&output);
        let stdout = String::from_utf8_lossy(&output.stdout);
        for line in [
            "★: Я /  / 中🙂",
            "9 scalars, 15 UTF-8 bytes",
            "Expected conversion error",
            "Still: ★ (9733)",
            "Bytes: 11; saved: Я||中🙂",
            "Expected UTF-8 error",
            "Preserved: Я||中🙂",
        ] {
            assert!(stdout.lines().any(|actual| actual == line), "{output:?}");
        }
    }
}

#[test]
fn embedded_prepare_uses_unicode_for_static_and_dynamic_target_profiles() {
    let workspace = Workspace::new();
    for allocation in ["static", "dynamic"] {
        workspace.write("Skadi.toml", &format!("{}\n[embedded]\nchip = \"esp32\"\nallocation = \"{allocation}\"\ntask_stack_bytes = 3072\ntask_priority = 3\ntask_core = \"0\"\n",manifest()));
        workspace.write("src/main.skd", "fn echo(Channel(Int) ticks) returns Int { return ticks.receive() }\nChannel(Int) ticks = channel(3)\nTask(Int) worker = run echo(ticks)\nInterrupt timer = interrupts.periodic(10ms)\non interrupt timer { ticks.try_send(1) }\nnew Int value = wait worker\noutput(\"Я🙂: \",value)\n");
        success(&cli(&workspace.0, &["embedded", "prepare"]));
        let root = workspace.0.join("build/esp32-idf");
        let c = fs::read_to_string(root.join("main/skadi_program.c")).unwrap();
        for shape in [
            "void app_main(void)",
            "SkUnicodeTextBinding",
            "#define SKADI_TASK_STACK_BYTES 3072",
            "#define SKADI_TASK_PRIORITY 3",
            "#define SKADI_TASK_CORE 0",
            "gptimer_new_timer(",
        ] {
            assert!(c.contains(shape), "missing {shape}");
        }
        assert!(!c.contains("pthread_") && !c.contains("int main(void)"));
        if allocation == "static" {
            assert!(c.contains("sk_unicode_task_allocate_static(&"));
            assert!(c.contains("sk_unicode_channel_create_static_typed(&"));
        } else {
            assert!(!c.contains("sk_unicode_task_allocate_static(&"));
        }
        let cmake = fs::read_to_string(root.join("main/CMakeLists.txt")).unwrap();
        assert!(cmake.contains("esp_driver_gptimer") && cmake.contains("esp_driver_gpio"));
    }
    workspace.write("src/main.skd", "Channel(Text) values = channel(3)");
    workspace.write(
        "Skadi.toml",
        &format!("{}\n[embedded]\nallocation = \"static\"\n", manifest()),
    );
    let output = cli(&workspace.0, &["embedded", "prepare"]);
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("SC-CG-303"),
        "{output:?}"
    );
}

#[test]
fn default_cli_reports_coded_composition_type_and_checked_context_errors() {
    let workspace = Workspace::new();
    workspace.write("Skadi.toml", manifest());
    for source in [
        "output(join([1], \"|\"))",
        "new Symbol letter = symbol_from_code(65)",
        "new Text text = \"Я\"\noutput(symbol_code(text))",
    ] {
        workspace.write("src/main.skd", source);
        let output = cli(&workspace.0, &["check"]);
        assert!(!output.status.success(), "{output:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("stage=semantic") && stderr.contains("SC-SEM-"),
            "{output:?}"
        );
    }
}

#[test]
fn default_cli_uses_qualified_field_borrows_indexes_and_checked_targets() {
    let workspace = Workspace::new();
    workspace.write("Skadi.toml", manifest());
    workspace.write(
        "src/main.skd",
        r#"
struct Data { u8 List bytes Text text }
fn change(edit u8 List bytes) { bytes[0] = 66 }
new Data data = {bytes = text_bytes("ABC"), text = "old"}
data.bytes[0] = 65
change(edit data.bytes)
data.text = text_from_utf8(data.bytes) on error { return 1 }
output(data.text)
"#,
    );
    success(&cli(&workspace.0, &["check"]));
    if !compiler() {
        assert!(std::env::var_os("SKADI_REQUIRE_NATIVE_TESTS").is_none());
        return;
    }
    let output = cli(&workspace.0, &["run"]);
    success(&output);
    assert!(
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .any(|line| line == "BBC"),
        "{output:?}"
    );
}

#[test]
fn default_cli_runs_list_tasks_and_record_channels_without_mutable_aliasing() {
    let workspace = Workspace::new();
    workspace.write("Skadi.toml", manifest());
    workspace.write(
        "src/main.skd",
        include_str!("../../../examples/unicode-concurrency-payloads/main.skd"),
    );
    success(&cli(&workspace.0, &["check"]));
    if !compiler() {
        return;
    }
    success(&cli(&workspace.0, &["build"]));
    for args in [vec!["run"], vec!["quick-run", "src/main.skd"]] {
        let output = cli(&workspace.0, &args);
        success(&output);
        let stdout = String::from_utf8_lossy(&output.stdout);
        for line in [
            "Task snapshots: 30",
            "Messages: 5; total: 30",
            "Unicode snapshots: true",
            "Caller: 100|caller only",
        ] {
            assert!(stdout.lines().any(|actual| actual == line), "{output:?}");
        }
    }
}

#[test]
fn default_check_uses_unicode_semantics_and_never_falls_back() {
    let workspace = Workspace::new();
    workspace.write("Skadi.toml", manifest());
    workspace.write(
        "src/main.skd",
        "new Text value = read(\"data\")\noutput(value)",
    );
    let output = cli(&workspace.0, &["check"]);
    assert!(!output.status.success(), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("stage=semantic") && stderr.contains("on error"),
        "{stderr}"
    );
    for source in [
        "new Int i = 0\nfor (i = 0; i < 1; i++) { pass }",
        "new Int i = 0\nfor (i = 0; i < 1; i++) { output(i) }",
    ] {
        workspace.write("src/main.skd", source);
        let output = cli(&workspace.0, &["check"]);
        assert!(!output.status.success());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("stage=semantic")
                && stderr.contains("SC-SEM-040")
                && stderr.contains("parse/format compatibility"),
            "{stderr}"
        );
    }
}

#[test]
fn new_project_is_supported_by_default_unicode_check_build_run() {
    let workspace = Workspace::new();
    success(&cli(&workspace.0, &["new", "hello"]));
    let project = workspace.0.join("hello");
    success(&cli(&project, &["check"]));
    if !compiler() {
        return;
    }
    success(&cli(&project, &["build"]));
    let run = cli(&project, &["run"]);
    success(&run);
    assert!(String::from_utf8_lossy(&run.stdout).contains("Hello from Skadi"));
    let c = fs::read_to_string(project.join("build/hello.c")).unwrap();
    assert!(c.contains("SkUnicodeTextBinding"));
}

#[test]
fn project_and_quick_run_keep_unicode_nul_and_imported_functions() {
    if !compiler() {
        return;
    }
    let workspace = Workspace::new();
    workspace.write("Skadi.toml", manifest());
    workspace.write(
        "src/lib.skd",
        "fn echo(Text text) returns Text { return text }\n",
    );
    workspace.write(
        "src/main.skd",
        r#"
import "./lib.skd" as helper
new Text value = helper.echo("Я\0中")
write("payload.bin", value) on error { return 1 }
new Text readback = read("payload.bin") on error { return 1 }
output(readback)
new Text List arguments = args() on error { return 2 }
output(len(arguments))
"#,
    );
    success(&cli(&workspace.0, &["check"]));
    let run = cli(&workspace.0, &["run"]);
    success(&run);
    assert!(
        run.stdout
            .windows("Я\0中".len())
            .any(|bytes| bytes == "Я\0中".as_bytes()),
        "{run:?}"
    );
    assert_eq!(
        fs::read(workspace.0.join("payload.bin")).unwrap(),
        "Я\0中".as_bytes()
    );
    let quick = cli(
        &workspace.0,
        &["quick-run", "src/main.skd", "--", "one", "two"],
    );
    success(&quick);
    assert!(
        String::from_utf8_lossy(&quick.stdout)
            .lines()
            .any(|line| line == "2"),
        "{quick:?}"
    );
}

#[test]
fn host_interrupt_quick_run_uses_default_source_lowering() {
    let workspace = Workspace::new();
    workspace.write("Skadi.toml", manifest());
    workspace.write("src/main.skd", "output(\"hello\")");
    workspace.write("math.skd", "Channel(Int) ticks = channel(2)\nInterrupt timer = interrupts.periodic(2ms)\non interrupt timer { ticks.try_send(1) }\nnew Int value = ticks.receive()\nticks.close()\noutput(value)");
    let quick = cli(&workspace.0, &["quick-run", "math.skd"]);
    success(&quick);
    assert!(
        String::from_utf8_lossy(&quick.stdout)
            .lines()
            .any(|line| line == "1")
    );
}

#[test]
fn default_cli_draws_canvas_text_through_unicode_without_a_window() {
    if !compiler() {
        return;
    }
    let workspace = Workspace::new();
    workspace.write(
        "canvas.skd",
        r#"
Canvas frame = canvas(64, 16)
frame.clear(Color.black)
frame.text({x = 0.0, y = 0.0}, "Привет", Color.white)
new Vec2 size = frame.measure_text("Привет")
output(size.x, "|", size.y)
"#,
    );
    let output = cli(&workspace.0, &["quick-run", "canvas.skd"]);
    success(&output);
    assert!(
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .any(|line| line == "36.000000|8.000000"),
        "{output:?}"
    );
}

#[test]
fn default_cli_runs_five_unicode_tasks_channels_and_cooperative_stop() {
    if !compiler() {
        return;
    }
    let workspace = Workspace::new();
    workspace.write("Skadi.toml", manifest());
    workspace.write(
        "src/main.skd",
        include_str!("../../../examples/unicode-task-pipeline/main.skd"),
    );
    success(&cli(&workspace.0, &["check"]));
    let output = cli(&workspace.0, &["run"]);
    success(&output);
    let stdout = String::from_utf8_lossy(&output.stdout);
    for line in [
        "Completed: 5",
        "Unicode result bytes: 11",
        "Messages: 5",
        "Cancellation: stopped",
    ] {
        assert!(stdout.lines().any(|actual| actual == line), "{output:?}");
    }
}

#[test]
fn default_cli_uses_scalar_text_api_for_check_run_and_quick_run() {
    if !compiler() {
        return;
    }
    let workspace = Workspace::new();
    workspace.write("Skadi.toml", manifest());
    workspace.write(
        "src/main.skd",
        r#"
new Text text = "Я\0中🙂"
output(len(text), "|", byte_len(text), "|", text[2])
new Text needle = "中🙂"
new Int at = find(text, needle)
output(slice(text, at, at + len(needle)))
output(at, "|", contains(text, needle), "|", find(text, "missing"))
new Text List parts = split(text, "\0") on error { return 1 }
output(len(parts), "|", parts[0], "|", parts[1])
parts = split(text, "") on error { output("empty separator") }
new Int count = 0
iterate text as symbol { count++ }
output(count)
"#,
    );
    success(&cli(&workspace.0, &["check"]));
    for args in [vec!["run"], vec!["quick-run", "src/main.skd"]] {
        let output = cli(&workspace.0, &args);
        success(&output);
        let stdout = String::from_utf8_lossy(&output.stdout);
        for line in [
            "4|10|中",
            "中🙂",
            "2|true|-1",
            "2|Я|中🙂",
            "empty separator",
            "4",
        ] {
            assert!(stdout.lines().any(|actual| actual == line), "{output:?}");
        }
    }
}

#[test]
fn default_cli_restores_scalar_numbers_math_angles_bits_and_checked_casts() {
    let workspace = Workspace::new();
    workspace.write("Skadi.toml", manifest());
    workspace.write(
        "src/main.skd",
        include_str!("../../../examples/unicode-numeric/main.skd"),
    );
    success(&cli(&workspace.0, &["check"]));
    if !compiler() {
        return;
    }
    success(&cli(&workspace.0, &["build"]));
    for args in [vec!["run"], vec!["quick-run", "src/main.skd"]] {
        let output = cli(&workspace.0, &args);
        success(&output);
        let stdout = String::from_utf8_lossy(&output.stdout);
        for line in [
            "Fields: 4",
            "Horizontal: 10.392305",
            "Degrees: 30.000000",
            "Flag 3: true",
            "Fraction rejected",
            "Sample: 17",
            "Maximum: 18446744073709551615",
            "Double precision: true",
        ] {
            assert!(stdout.lines().any(|actual| actual == line), "{output:?}");
        }
    }
    let c = fs::read_to_string(workspace.0.join("build/unicode_default.c")).unwrap();
    assert!(c.contains("SkUnicodeTextBinding"));
    assert!(c.contains("sk_bit_set_u16("));
}

#[test]
fn default_cli_runs_nominal_units_and_computed_memory_in_a_unicode_task() {
    let workspace = Workspace::new();
    workspace.write("Skadi.toml", manifest());
    workspace.write(
        "src/main.skd",
        include_str!("../../../examples/unicode-units/main.skd"),
    );
    success(&cli(&workspace.0, &["check"]));
    if !compiler() {
        return;
    }
    success(&cli(&workspace.0, &["build"]));
    for args in [vec!["run"], vec!["quick-run", "src/main.skd"]] {
        let output = cli(&workspace.0, &args);
        success(&output);
        let stdout = String::from_utf8_lossy(&output.stdout);
        for line in [
            "Готово: Я中🙂",
            "Interval ns: 2000000",
            "Capacity bytes: 2560",
            "Monotonic: true",
            "Symbols: 11",
        ] {
            assert!(stdout.lines().any(|actual| actual == line), "{output:?}");
        }
    }
}

#[test]
fn default_cli_runs_vector_lists_canvas_and_unicode_text_together() {
    let workspace = Workspace::new();
    workspace.write("Skadi.toml", manifest());
    workspace.write(
        "src/main.skd",
        include_str!("../../../examples/unicode-vectors/main.skd"),
    );
    success(&cli(&workspace.0, &["check"]));
    if !compiler() {
        return;
    }
    success(&cli(&workspace.0, &["build"]));
    for args in [vec!["run"], vec!["quick-run", "src/main.skd"]] {
        let output = cli(&workspace.0, &args);
        success(&output);
        let stdout = String::from_utf8_lossy(&output.stdout);
        for line in [
            "Points: 3",
            "Direction: 0.600000|0.800000",
            "First: 5.500000|6.000000",
            "Snapshot: 4.000000|4.000000",
        ] {
            assert!(stdout.lines().any(|actual| actual == line), "{output:?}");
        }
    }
}

#[test]
fn default_cli_runs_scalar_lists_and_owned_frame_snapshots() {
    let workspace = Workspace::new();
    workspace.write("Skadi.toml", manifest());
    workspace.write(
        "src/main.skd",
        include_str!("../../../examples/unicode-scalar-lists/main.skd"),
    );
    success(&cli(&workspace.0, &["check"]));
    if !compiler() {
        assert!(std::env::var_os("SKADI_REQUIRE_NATIVE_TESTS").is_none());
        return;
    }
    success(&cli(&workspace.0, &["build"]));
    for args in [vec!["run"], vec!["quick-run", "src/main.skd"]] {
        let output = cli(&workspace.0, &args);
        success(&output);
        let stdout = String::from_utf8_lossy(&output.stdout);
        for line in ["Я|中|A", "true|1", "A|C"] {
            assert!(stdout.lines().any(|actual| actual == line), "{output:?}");
        }
    }
}

#[test]
fn default_cli_runs_record_and_nested_lists_through_owned_task_channel_boundaries() {
    let workspace = Workspace::new();
    workspace.write("Skadi.toml", manifest());
    workspace.write(
        "src/main.skd",
        include_str!("../../../examples/unicode-aggregate-lists/main.skd"),
    );
    success(&cli(&workspace.0, &["format"]));
    success(&cli(&workspace.0, &["format", "--check"]));
    success(&cli(&workspace.0, &["check"]));
    if !compiler() {
        assert!(std::env::var_os("SKADI_REQUIRE_NATIVE_TESTS").is_none());
        return;
    }
    success(&cli(&workspace.0, &["build"]));
    for args in [vec!["run"], vec!["quick-run", "src/main.skd"]] {
        let output = cli(&workspace.0, &args);
        success(&output);
        let stdout = String::from_utf8_lossy(&output.stdout);
        for line in ["Я|10|11", "3|2", "7"] {
            assert!(stdout.lines().any(|actual| actual == line), "{output:?}");
        }
    }
}

#[test]
fn default_cli_runs_nominal_types_and_when_with_unicode() {
    let workspace = Workspace::new();
    workspace.write("Skadi.toml", manifest());
    workspace.write(
        "src/main.skd",
        include_str!("../../../examples/unicode-nominal-control/main.skd"),
    );
    success(&cli(&workspace.0, &["format"]));
    success(&cli(&workspace.0, &["format", "--check"]));
    success(&cli(&workspace.0, &["check"]));
    if !compiler() {
        assert!(std::env::var_os("SKADI_REQUIRE_NATIVE_TESTS").is_none());
        return;
    }
    success(&cli(&workspace.0, &["build"]));
    for args in [vec!["run"], vec!["quick-run", "src/main.skd"]] {
        let output = cli(&workspace.0, &args);
        success(&output);
        let stdout = String::from_utf8_lossy(&output.stdout);
        for line in ["ready", "south", "true|true", "exact UTF-8/NUL match"] {
            assert!(stdout.lines().any(|actual| actual == line), "{output:?}");
        }
    }
}

#[test]
fn default_cli_restores_static_and_child_memory_without_losing_unicode_snapshots() {
    let workspace = Workspace::new();
    workspace.write("Skadi.toml", manifest());
    workspace.write(
        "src/main.skd",
        include_str!("../../../examples/unicode-memory-regions/main.skd"),
    );
    success(&cli(&workspace.0, &["format"]));
    success(&cli(&workspace.0, &["format", "--check"]));
    success(&cli(&workspace.0, &["check"]));
    if !compiler() {
        assert!(std::env::var_os("SKADI_REQUIRE_NATIVE_TESTS").is_none());
        return;
    }
    success(&cli(&workspace.0, &["build"]));
    for args in [vec!["run"], vec!["quick-run", "src/main.skd"]] {
        let output = cli(&workspace.0, &args);
        success(&output);
        let stdout = String::from_utf8_lossy(&output.stdout);
        for line in ["3|7", "Я\0🙂|中", "2"] {
            assert!(stdout.lines().any(|actual| actual == line), "{output:?}");
        }
    }
}

#[test]
fn canvas_input_example_builds_through_default_cli_and_headless_key_program_runs() {
    let workspace = Workspace::new();
    workspace.write("Skadi.toml", manifest());
    workspace.write(
        "src/main.skd",
        include_str!("../../../examples/canvas-input/src/main.skd"),
    );
    success(&cli(&workspace.0, &["format"]));
    success(&cli(&workspace.0, &["format", "--check"]));
    success(&cli(&workspace.0, &["check"]));
    if !compiler() {
        assert!(std::env::var_os("SKADI_REQUIRE_NATIVE_TESTS").is_none());
        return;
    }
    if !canvas_windows_available() {
        return;
    }
    success(&cli(&workspace.0, &["build"]));
    workspace.write("src/main.skd","fn moving(view Input controls) returns Bool { new ButtonState key = controls.key(Key.W)\nreturn key.down }\nnew Key List keys = [Key.W,Key.A]\nnew Key key = keys[0]\nwhen key { is Key.W { output(\"W\") } else { return 1 } }\noutput(len(keys))\n");
    success(&cli(&workspace.0, &["check"]));
    for args in [vec!["run"], vec!["quick-run", "src/main.skd"]] {
        let output = cli(&workspace.0, &args);
        success(&output);
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            stdout.lines().any(|line| line == "W") && stdout.lines().any(|line| line == "2"),
            "{output:?}"
        );
    }
}

#[test]
fn native_c_abi_project_and_unicode_text_share_the_default_cli_pipeline() {
    let workspace = Workspace::new();
    workspace.write(
        "Skadi.toml",
        include_str!("../../../examples/c-abi/Skadi.toml"),
    );
    workspace.write(
        "src/sensor.skd",
        include_str!("../../../examples/c-abi/src/sensor.skd"),
    );
    workspace.write(
        "native/sensor.c",
        include_str!("../../../examples/c-abi/native/sensor.c"),
    );
    workspace.write(
        "src/main.skd",
        &format!(
            "{}\nnew Text text = \"Я\\0🙂\"\noutput(len(text), \"|\", byte_len(text))\n",
            include_str!("../../../examples/c-abi/src/main.skd")
        ),
    );
    success(&cli(&workspace.0, &["format"]));
    success(&cli(&workspace.0, &["format", "--check"]));
    success(&cli(&workspace.0, &["check"]));
    if !compiler() {
        assert!(std::env::var_os("SKADI_REQUIRE_NATIVE_TESTS").is_none());
        return;
    }
    success(&cli(&workspace.0, &["build"]));
    let output = cli(&workspace.0, &["run"]);
    success(&output);
    let stdout = String::from_utf8_lossy(&output.stdout);
    for line in [
        "Calibrated reading: 400",
        "Reading valid: true",
        "Packet checksum: 60 -> 63",
        "Opaque handle value: 400 -> 405",
        "Handle allocation failed",
        "3|7",
    ] {
        assert!(stdout.lines().any(|actual| actual == line), "{output:?}");
    }
}

#[test]
fn imported_nominals_preserve_module_alias_and_private_type_visibility() {
    let workspace = Workspace::new();
    workspace.write("Skadi.toml", manifest());
    workspace.write("src/status.skd", "label State { Waiting = 0 Ready = 7 }\nlocal tag Private { Ready }\nfn state() returns State { return State.Ready }\n");
    workspace.write("src/main.skd", "import \"./status.skd\" as status\nnew status.State value = status.state()\nwhen value { is Ready { output(\"ready\") } else { return 1 } }\n");
    success(&cli(&workspace.0, &["check"]));
    if compiler() {
        let output = cli(&workspace.0, &["run"]);
        success(&output);
        assert!(
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .any(|line| line == "ready")
        );
    } else {
        assert!(std::env::var_os("SKADI_REQUIRE_NATIVE_TESTS").is_none());
    }
    workspace.write(
        "src/main.skd",
        "import \"./status.skd\" as status\nnew status.Private value = status.Private.Ready\n",
    );
    let output = cli(&workspace.0, &["check"]);
    assert!(!output.status.success(), "private type was imported");
}
