#[path = "../../../tests/support/mod.rs"]
mod support;

use std::fs;
use std::path::Path;

fn cli(cwd: &Path, args: &[&str]) -> std::process::Output {
    support::execute(Path::new(env!("CARGO_BIN_EXE_skadi-cli")), cwd, args, "")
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
    fs::write(workspace.0.join("source files/hello world.skd"), "new Text List values = args()\noutput(len(values))\niterate values as value { output(value) }\n").unwrap();
    quick(
        &workspace.0,
        "source files/hello world.skd",
        &["", "two words", "--flag", "quote\"here", "a&b", "x\\y"],
        &["6", "", "two words", "--flag", "quote\"here", "a&b", "x\\y"],
    );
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
#[ignore = "KR-028: Windows runtime does not resolve this existing UTF-8 Cyrillic filename"]
fn kr028_file_read_unicode_filename() {
    let workspace = support::Workspace::new();
    let name = "\u{0434}\u{0430}\u{043d}\u{043d}\u{044b}\u{0435}.txt";
    fs::write(workspace.0.join(name), "hello").unwrap();
    fs::write(
        workspace.0.join("main.skd"),
        format!("new Text text = read(\"{name}\")\noutput(text)\n"),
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
