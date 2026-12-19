#[path = "../../../tests/support/mod.rs"]
mod support;

use std::fs;
use std::path::Path;

fn cli(cwd: &Path, args: &[&str]) -> std::process::Output {
    let binary = option_env!("CARGO_BIN_EXE_skadi").unwrap_or(env!("CARGO_BIN_EXE_skadi-cli"));
    support::execute(Path::new(binary), cwd, args, "")
}

fn success(output: &std::process::Output) {
    assert!(
        output.status.success(),
        "CLI failed: stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn run_lines(output: &std::process::Output, expected: &[&str]) {
    success(output);
    let text = String::from_utf8_lossy(&output.stdout);
    let actual: Vec<_> = text
        .lines()
        .filter(|line| !line.starts_with("build ok ["))
        .collect();
    assert_eq!(actual, expected);
}

fn quick(cwd: &Path, path: &str, args: &[&str], expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    let mut command = vec!["quick-run", path, "--cc", &cc, "--"];
    command.extend(args);
    support::assert_lines(&cli(cwd, &command), expected);
}

fn manifest(root: &Path, entry: &str) {
    fs::write(root.join("Skadi.toml"), format!("[package]\nname = \"audit\"\nversion = \"0.1.0\"\nedition = \"v1\"\n[build]\nentry = \"{entry}\"\n")).unwrap();
}

#[test]
fn e2e_quick_run_relative_file_spaces_and_exact_arguments() {
    let workspace = support::Workspace::new();
    fs::create_dir(workspace.0.join("source files")).unwrap();
    fs::write(workspace.0.join("source files/hello world.skd"), "new Text List values = args() on error { return 1 }\noutput(len(values))\niterate values as value { output(value) }\n").unwrap();
    quick(
        &workspace.0,
        "source files/hello world.skd",
        &["", "two words", "--flag", "quote\"here", "a&b", "x\\y"],
        &["6", "", "two words", "--flag", "quote\"here", "a&b", "x\\y"],
    );
}

#[test]
fn e2e_project_run_forwards_exact_arguments_after_separator() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let workspace = support::Workspace::new();
    manifest(&workspace.0, "main.skd");
    fs::write(
        workspace.0.join("main.skd"),
        "new Text List values = args() on error { return 1 }\noutput(len(values))\niterate values as value { output(value) }\n",
    )
    .unwrap();

    let mut command = vec!["run", "--target", "host", "--cc", &cc, "--"];
    let arguments = [
        "--headless",
        "",
        "two words",
        "quote\"here",
        "x\\y",
        "\u{1f642}",
        "--",
        "--cc",
    ];
    command.extend(arguments);
    let mut expected = vec!["8"];
    expected.extend(arguments);
    run_lines(&cli(&workspace.0, &command), &expected);
}

#[test]
fn e2e_diamond_alias_imports() {
    let workspace = support::Workspace::new();
    fs::create_dir(workspace.0.join("src")).unwrap();
    fs::write(
        workspace.0.join("src/player.skd"),
        "struct Player { Int score }\nfn create_player() returns Player { return {score = 21} }\n",
    )
    .unwrap();
    fs::write(workspace.0.join("src/left.skd"), "import \"./player.skd\" as model\nfn left_score() returns Int {\nnew model.Player player = model.create_player()\nreturn player.score\n}\n").unwrap();
    fs::write(workspace.0.join("src/right.skd"), "import \"./player.skd\" as entity\nfn right_score() returns Int {\nnew entity.Player player = entity.create_player()\nreturn player.score\n}\n").unwrap();
    fs::write(workspace.0.join("src/main.skd"), "import \"./left.skd\" as l\nimport \"./right.skd\" as r\nimport \"./player.skd\" as p\nnew p.Player player = p.create_player()\noutput(l.left_score() + r.right_score())\noutput(player.score)\n").unwrap();
    manifest(&workspace.0, "src/main.skd");
    success(&cli(&workspace.0, &["check"]));
    let Some(cc) = support::compiler() else {
        return;
    };
    let run = cli(&workspace.0, &["run", "--cc", &cc]);
    run_lines(&run, &["42", "21"]);
    quick(&workspace.0, "src/main.skd", &[], &["42", "21"]);
}

#[test]
fn e2e_manifest_entry_with_hash_in_filename() {
    let workspace = support::Workspace::new();
    fs::write(workspace.0.join("source #1.skd"), "output(42)\n").unwrap();
    manifest(&workspace.0, "source #1.skd");
    success(&cli(&workspace.0, &["check"]));
    let Some(cc) = support::compiler() else {
        return;
    };
    run_lines(&cli(&workspace.0, &["run", "--cc", &cc]), &["42"]);
}

#[test]
fn kr028_file_read_unicode_filename() {
    let workspace = support::Workspace::new();
    let name = "\u{0434}\u{0430}\u{043d}\u{043d}\u{044b}\u{0435}.txt";
    fs::write(workspace.0.join(name), "hello").unwrap();
    fs::write(
        workspace.0.join("main.skd"),
        format!("new Text text = read(\"{name}\") on error {{ return 1 }}\noutput(text)\n"),
    )
    .unwrap();
    quick(&workspace.0, "main.skd", &[], &["hello"]);
}

#[test]
fn e2e_failed_rebuild_does_not_execute_old_binary() {
    let workspace = support::Workspace::new();
    fs::write(workspace.0.join("main.skd"), "output(\"old executable\")\n").unwrap();
    manifest(&workspace.0, "main.skd");
    let Some(cc) = support::compiler() else {
        return;
    };
    run_lines(
        &cli(&workspace.0, &["run", "--cc", &cc]),
        &["old executable"],
    );
    fs::write(
        workspace.0.join("main.skd"),
        "new Int value = \"wrong type\"\n",
    )
    .unwrap();
    let run = cli(&workspace.0, &["run", "--cc", &cc]);
    assert!(!run.status.success());
    assert!(!String::from_utf8_lossy(&run.stdout).contains("old executable"));
    assert!(String::from_utf8_lossy(&run.stderr).contains("SC-SEM-"));
}

#[test]
fn e2e_module_graph_failures_are_coded_and_recoverable() {
    let workspace = support::Workspace::new();
    manifest(&workspace.0, "main.skd");
    fs::write(
        workspace.0.join("main.skd"),
        "import \"./a.skd\"\noutput(42)\n",
    )
    .unwrap();
    fs::write(workspace.0.join("a.skd"), "import \"./b.skd\"\n").unwrap();
    fs::write(workspace.0.join("b.skd"), "import \"./a.skd\"\n").unwrap();
    let cycle = cli(&workspace.0, &["check"]);
    assert!(!cycle.status.success());
    let error = String::from_utf8_lossy(&cycle.stderr);
    assert!(
        error.contains("SC-MOD-001") && error.contains("cyclic import"),
        "{error}"
    );
    fs::write(workspace.0.join("b.skd"), "import \"./missing.skd\"\n").unwrap();
    let missing = cli(&workspace.0, &["check"]);
    assert!(!missing.status.success());
    let error = String::from_utf8_lossy(&missing.stderr);
    assert!(
        error.contains("SC-MOD-001") && error.contains("missing.skd"),
        "{error}"
    );
    fs::write(
        workspace.0.join("missing.skd"),
        "fn answer() returns Int { return 42 }\n",
    )
    .unwrap();
    success(&cli(&workspace.0, &["check"]));
    quick(&workspace.0, "main.skd", &[], &["42"]);
}

#[test]
fn e2e_package_import_native_source_and_failed_link_recovery() {
    let workspace = support::Workspace::new();
    let app = workspace.0.join("app");
    let package = workspace.0.join("package");
    fs::create_dir(&app).unwrap();
    fs::create_dir(&package).unwrap();
    fs::write(
        package.join("Skadi.toml"),
        "[package]\nname = \"numbers\"\n",
    )
    .unwrap();
    fs::write(
        package.join("values.skd"),
        "fn answer() returns i32 { return 41 }\n",
    )
    .unwrap();
    fs::write(app.join("main.skd"), "import \"numbers/values.skd\" as calc\nexternal fn audit_add(i32 value) returns i32\noutput(audit_add(calc.answer()))\n").unwrap();
    fs::write(app.join("Skadi.toml"), "[package]\nname = \"audit\"\n[build]\nentry = \"main.skd\"\n[dependencies]\nnumbers = \"../package\"\n[native]\nsources = [\"native #1.c\"]\n").unwrap();
    let native = app.join("native #1.c");
    fs::write(
        &native,
        "#include <stdint.h>\nint32_t audit_add(int32_t value) { return value + 1; }\n",
    )
    .unwrap();
    success(&cli(&app, &["check"]));
    let Some(cc) = support::compiler() else {
        return;
    };
    run_lines(&cli(&app, &["run", "--cc", &cc]), &["42"]);
    fs::write(
        &native,
        "#include <stdint.h>\nint32_t audit_other(int32_t value) { return value; }\n",
    )
    .unwrap();
    let failure = cli(&app, &["run", "--cc", &cc]);
    assert!(!failure.status.success());
    let error = String::from_utf8_lossy(&failure.stderr);
    assert!(error.contains("audit_add"), "{error}");
    assert!(
        !String::from_utf8_lossy(&failure.stdout)
            .lines()
            .any(|line| line == "42")
    );
    fs::write(
        &native,
        "#include <stdint.h>\nint32_t audit_add(int32_t value) { return value + 2; }\n",
    )
    .unwrap();
    run_lines(&cli(&app, &["run", "--cc", &cc]), &["43"]);
}

#[test]
fn e2e_missing_compiler_does_not_run_previous_executable() {
    let workspace = support::Workspace::new();
    manifest(&workspace.0, "main.skd");
    fs::write(
        workspace.0.join("main.skd"),
        "output(\"previous binary\")\n",
    )
    .unwrap();
    let Some(cc) = support::compiler() else {
        return;
    };
    run_lines(
        &cli(&workspace.0, &["run", "--cc", &cc]),
        &["previous binary"],
    );
    let missing = workspace.0.join("no such compiler");
    let failure = cli(&workspace.0, &["run", "--cc", missing.to_str().unwrap()]);
    assert!(!failure.status.success());
    assert!(!String::from_utf8_lossy(&failure.stdout).contains("previous binary"));
    let error = String::from_utf8_lossy(&failure.stderr);
    assert!(error.to_lowercase().contains("compiler"), "{error}");
    run_lines(
        &cli(&workspace.0, &["run", "--cc", &cc]),
        &["previous binary"],
    );
}

#[test]
#[cfg_attr(
    windows,
    ignore = "MinGW GCC converts non-ASCII output paths through the ANSI code page; MSVC path is tracked separately"
)]
fn e2e_unicode_project_directory_build_and_run() {
    let workspace = support::Workspace::new();
    let root = workspace
        .0
        .join("\u{043f}\u{0440}\u{043e}\u{0435}\u{043a}\u{0442}");
    fs::create_dir(&root).unwrap();
    manifest(&root, "main.skd");
    fs::write(root.join("main.skd"), "output(42)\n").unwrap();
    success(&cli(&root, &["check"]));
    let Some(cc) = support::compiler() else {
        return;
    };
    run_lines(&cli(&root, &["run", "--cc", &cc]), &["42"]);
}
