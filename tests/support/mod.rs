#![allow(dead_code)]

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use v01::semantic_analysis::semantic_analyze;
use v01::{codegen::transpile_program_to_c, lexer::lex, parser::parse_program};

static NEXT: AtomicU64 = AtomicU64::new(0);

pub fn frontend(source: &str) -> Result<v01::ast_nodes::Program, String> {
    let tokens = lex(source).map_err(|error| error.to_string())?;
    let program = parse_program(&tokens)?;
    semantic_analyze(&program)?;
    Ok(program)
}

pub fn generate(source: &str) -> String {
    let program = frontend(source).unwrap_or_else(|error| panic!("{error}\nSource:\n{source}"));
    v01::codegen::ensure_codegen_supported(&program)
        .unwrap_or_else(|error| panic!("{error}\nSource:\n{source}"));
    transpile_program_to_c(&program)
}

pub struct Workspace(pub PathBuf);

impl Workspace {
    pub fn new() -> Self {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "skadi_contract_{}_{}_{id}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&path).expect("create owned test workspace");
        Self(path)
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn compiler() -> Option<String> {
    let candidates = if let Ok(cc) = std::env::var("CC") {
        vec![cc]
    } else {
        ["gcc", "clang", "cc"]
            .into_iter()
            .map(str::to_owned)
            .collect()
    };
    let result = candidates.into_iter().find(|cc| {
        Command::new(cc)
            .arg("--version")
            .output()
            .is_ok_and(|o| o.status.success())
    });
    if result.is_none() {
        assert!(
            std::env::var_os("SKADI_REQUIRE_NATIVE_TESTS").is_none(),
            "required native contract tests have no working C compiler"
        );
        eprintln!(
            "Native contract cases NOT EXECUTED: no gcc/clang/cc. Set SKADI_REQUIRE_NATIVE_TESTS=1 to make this a failure."
        );
    }
    result
}

pub fn canvas_window_supported() -> bool {
    if !cfg!(target_os = "linux") {
        return true;
    }
    Command::new("pkg-config")
        .args(["--exists", "sdl3"])
        .status()
        .is_ok_and(|status| status.success())
}

pub fn build(cc: &str, source: &str, workspace: &Path, flags: &[&str]) -> Result<PathBuf, String> {
    let c = workspace.join("case.c");
    let exe = workspace.join(if cfg!(windows) { "case.exe" } else { "case" });
    fs::write(&c, source).expect("write generated C in owned workspace");
    let mut command = Command::new(cc);
    command.arg(&c).arg("-o").arg(&exe).args(flags).arg("-lm");
    if let Some(mode) = audit_sanitizer_mode() {
        command.arg(format!("-fsanitize={mode}")).args([
            "-fno-omit-frame-pointer",
            "-fno-sanitize-recover=all",
            "-g",
        ]);
        if mode == "thread" {
            command.args(["-fPIE", "-pie"]);
        }
    }
    if !cfg!(windows) {
        command.arg("-pthread");
    }
    let output = command.output().expect("start C compiler");
    if output.status.success() {
        Ok(exe)
    } else {
        Err(String::from_utf8_lossy(&output.stderr).into_owned())
    }
}

pub fn audit_sanitizer_mode() -> Option<String> {
    let mode = std::env::var("SKADI_AUDIT_SANITIZERS").ok()?;
    assert!(
        matches!(mode.as_str(), "address,undefined" | "thread"),
        "SKADI_AUDIT_SANITIZERS must be address,undefined or thread"
    );
    assert!(
        mode != "thread" || cfg!(target_os = "linux"),
        "audit TSan launcher requires Linux setarch"
    );
    Some(mode)
}

pub fn execute(exe: &Path, cwd: &Path, args: &[&str], input: &str) -> Output {
    // Match the dedicated Linux TSan gate's per-process ASLR setup.
    let mut command = if audit_sanitizer_mode().as_deref() == Some("thread") {
        let mut command = Command::new("setarch");
        command.args(["x86_64", "-R"]).arg(exe);
        command
    } else {
        Command::new(exe)
    };
    let mut child = command
        .current_dir(cwd)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start contract binary");
    let mut stdin = child.stdin.take().unwrap();
    let input = input.as_bytes().to_vec();
    let writer = thread::spawn(move || {
        let _ = stdin.write_all(&input);
    });
    let mut stdout = child.stdout.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let stdout = thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout.read_to_end(&mut bytes).unwrap();
        bytes
    });
    let stderr = thread::spawn(move || {
        let mut bytes = Vec::new();
        stderr.read_to_end(&mut bytes).unwrap();
        bytes
    });
    let deadline = Instant::now() + Duration::from_secs(15);
    let status = loop {
        if let Some(status) = child.try_wait().expect("poll contract binary") {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            writer.join().unwrap();
            let output = stdout.join().unwrap();
            let errors = stderr.join().unwrap();
            panic!(
                "contract binary exceeded 15s; stdout={} stderr={}",
                String::from_utf8_lossy(&output),
                String::from_utf8_lossy(&errors)
            );
        }
        thread::sleep(Duration::from_millis(5));
    };
    writer.join().unwrap();
    Output {
        status,
        stdout: stdout.join().unwrap(),
        stderr: stderr.join().unwrap(),
    }
}

pub fn assert_lines(output: &Output, expected: &[&str]) {
    assert!(
        output.status.success(),
        "runtime failed ({:?}): stderr={} stdout={}",
        output.status,
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    let stdout = String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n");
    assert_eq!(stdout.lines().collect::<Vec<_>>(), expected);
}

pub fn poison_freed_text(c: &str) -> String {
    let original = "if (header->owner_region) return;\n    free(header);";
    assert!(
        c.contains(original),
        "text cleanup instrumentation seam changed"
    );
    c.replace(
        original,
        "if (header->owner_region) return;\n    memset(ptr, 'X', header->size);\n    free(header);",
    )
}

pub fn check_heap_allocations_at_exit(c: &str) -> String {
    let allocation = "header->size = size;\n    return (void*)(header + 1);";
    let free = "if (header->owner_region) return;\n    free(header);";
    assert!(c.contains(allocation) && c.contains(free));
    let prefix = "static void* sk_alloc_bytes_in(";
    assert!(c.contains(prefix));
    let c = c.replace(prefix, "static size_t sk_test_allocations = 0;\nstatic void sk_test_no_leaks(void) { if (sk_test_allocations) { fprintf(stderr, \"unreleased Skadi allocations: %llu\\n\", (unsigned long long)sk_test_allocations); exit(2); } }\nstatic void* sk_alloc_bytes_in(");
    let c = c.replace(
        allocation,
        "header->size = size;\n    ++sk_test_allocations;\n    return (void*)(header + 1);",
    );
    let c = c.replace(
        free,
        "if (header->owner_region) return;\n    --sk_test_allocations;\n    free(header);",
    );
    let c = c.replace(
        "if (header) free(header);",
        "if (header) { --sk_test_allocations; free(header); }",
    );
    let main = [
        "int main(int argc, char **argv) {",
        "int main(void) {",
        "int main() {",
    ]
    .into_iter()
    .find(|signature| c.contains(signature))
    .expect("generated main instrumentation seam");
    c.replace(main, &format!("{main}\natexit(sk_test_no_leaks);"))
}
