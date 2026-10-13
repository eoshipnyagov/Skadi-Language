mod support;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn generate(source: &str, debug: bool) -> v01::codegen::CodegenOutput {
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap();
    v01::codegen::transpile_unicode_program_to_c_with_options(
        &program,
        v01::codegen::CodegenOptions {
            debug_probes: debug,
            ..Default::default()
        },
    )
    .unwrap()
}

#[test]
fn maps_cover_actual_final_c_ranges_and_are_present_without_runtime_probes() {
    let source = "fn helper(Int value) returns Int { new Int result = value+1\nreturn result }\nnew Int value = helper(1)\nwhile value < 4 { value++ }\noutput(value)";
    for debug in [false, true] {
        let output = generate(source, debug);
        assert!(!output.source_map.is_empty());
        assert_eq!(output.c_code.contains("static void sk_debug_probe("), debug);
        let lines = output.c_code.lines().collect::<Vec<_>>();
        let mut ids = std::collections::HashSet::new();
        for entry in &output.source_map {
            assert!(ids.insert(entry.statement_id.clone()));
            assert!(entry.generated_start_line <= entry.generated_end_line);
            assert_eq!(
                lines[entry.generated_start_line as usize - 1],
                format!("/* {} */", entry.statement_id)
            );
            assert_eq!(
                lines[entry.generated_end_line as usize - 1],
                format!("/* SK-END@{} */", entry.statement_id)
            );
        }
    }
}

fn decode(value: &str) -> String {
    String::from_utf8(
        value
            .as_bytes()
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect(),
    )
    .unwrap()
}

#[test]
fn socket_stop_preserves_unicode_nul_unsigned_values_and_removes_expired_locals() {
    let source = "new Text text = \"Я\\0🙂\"\nnew u64 maximum = 18446744073709551615\nif true { new Text temporary = concat(\"inner\",\"🙂\") }\noutput(text)";
    let output = generate(source, true);
    let stop = output
        .source_map
        .iter()
        .find(|entry| entry.source_line == 4)
        .unwrap()
        .statement_id
        .clone();
    let Some(cc) = support::compiler() else {
        return;
    };
    let workspace = support::Workspace::new();
    let flags = if cfg!(windows) {
        vec!["-lws2_32"]
    } else {
        vec!["-pthread"]
    };
    let c = support::check_heap_allocations_at_exit(&output.c_code);
    let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let mut child = Command::new(exe)
        .current_dir(&workspace.0)
        .env(
            "SKADI_DEBUG_PORT",
            listener.local_addr().unwrap().port().to_string(),
        )
        .env("SKADI_DEBUG_BREAKPOINTS", &stop)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    let stream = loop {
        if let Ok((stream, _)) = listener.accept() {
            break stream;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            panic!("debug transport did not connect");
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    stream.set_nonblocking(false).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut reader = BufReader::new(stream);
    let mut locals = std::collections::HashMap::new();
    loop {
        let mut line = String::new();
        assert!(reader.read_line(&mut line).unwrap() > 0);
        let fields = line.trim_end().split('\t').collect::<Vec<_>>();
        if fields[0] == "LOCAL" {
            locals.insert(decode(fields[2]), decode(fields[4]));
        }
        if fields[0] == "END" {
            break;
        }
    }
    reader.get_mut().write_all(b"CONTINUE\n").unwrap();
    let result = child.wait_with_output().unwrap();
    support::assert_lines(&result, &["Я\0🙂"]);
    assert_eq!(locals.get("text").unwrap(), "Я\\0🙂");
    assert_eq!(locals.get("maximum").unwrap(), "18446744073709551615");
    assert!(!locals.contains_key("temporary"));
}

#[test]
fn recursive_frame_limit_does_not_pop_caller_frames_or_change_execution() {
    let source = "fn count(Int depth) returns Int { if depth == 0 { return 0 }\nreturn count(depth-1)+1 }\noutput(count(100))";
    let output = generate(source, true);
    let c = support::check_heap_allocations_at_exit(&output.c_code).replace(
        "if (sk_test_allocations)",
        "if (sk_test_allocations || sk_debug_frame_count || sk_debug_overflow_frames)",
    );
    let Some(cc) = support::compiler() else {
        return;
    };
    let workspace = support::Workspace::new();
    let flags = if cfg!(windows) {
        vec!["-lws2_32"]
    } else {
        vec!["-pthread"]
    };
    let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
    support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["100"]);
}

#[test]
fn socket_step_stays_on_selected_thread_when_another_worker_reaches_a_probe() {
    let output = generate("", true);
    let prefix = &output.c_code[..output.c_code.find("int main(void)").unwrap()];
    let c = format!(
        r#"{prefix}
#include <stdatomic.h>
static atomic_bool ready=false, done=false;
#if defined(_WIN32)
static DWORD WINAPI other(LPVOID unused) {{
#else
static void *other(void *unused) {{
#endif
    (void)unused; while(!atomic_load(&ready)) {{}}
    sk_debug_enter("other"); sk_debug_probe("other"); sk_debug_leave();
    atomic_store(&done,true); return 0;
}}
int main(void) {{
#if defined(_WIN32)
    HANDLE worker=CreateThread(NULL,0,other,NULL,0,NULL);
    if(!worker) return 1;
#else
    pthread_t worker; if(pthread_create(&worker,NULL,other,NULL)) return 1;
#endif
    sk_debug_enter("selected"); sk_debug_probe("first");
    atomic_store(&ready,true); while(!atomic_load(&done)) {{}}
    sk_debug_probe("next"); sk_debug_leave();
#if defined(_WIN32)
    WaitForSingleObject(worker,INFINITE); CloseHandle(worker);
#else
    pthread_join(worker,NULL);
#endif
    puts("ok"); return 0;
}}
"#
    );
    let Some(cc) = support::compiler() else {
        return;
    };
    let workspace = support::Workspace::new();
    let flags = if cfg!(windows) {
        vec!["-lws2_32"]
    } else {
        vec!["-pthread"]
    };
    let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let mut command = if support::audit_sanitizer_mode().as_deref() == Some("thread") {
        let mut command = Command::new("setarch");
        command.args(["x86_64", "-R"]).arg(&exe);
        command
    } else {
        Command::new(&exe)
    };
    let mut child = command
        .env(
            "SKADI_DEBUG_PORT",
            listener.local_addr().unwrap().port().to_string(),
        )
        .env("SKADI_DEBUG_BREAKPOINTS", "first")
        .env_remove("SKADI_DEBUG_STEP")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    let stream = loop {
        if let Ok((stream, _)) = listener.accept() {
            break stream;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            panic!("no debugger connection");
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    stream.set_nonblocking(false).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut reader = BufReader::new(stream);
    let mut selected = String::new();
    for (expected, command) in [
        ("first", b"STEP\n".as_slice()),
        ("next", b"CONTINUE\n".as_slice()),
    ] {
        loop {
            let mut line = String::new();
            assert!(reader.read_line(&mut line).unwrap() > 0);
            let fields = line.trim_end().split('\t').collect::<Vec<_>>();
            if fields[0] == "STOP" {
                assert_eq!(decode(fields[2]), expected);
                if selected.is_empty() {
                    selected = fields[1].into();
                } else {
                    assert_eq!(fields[1], selected);
                }
            }
            if fields[0] == "END" {
                break;
            }
        }
        reader.get_mut().write_all(command).unwrap();
    }
    let result = child.wait_with_output().unwrap();
    support::assert_lines(&result, &["ok"]);
}

#[test]
fn probes_do_not_change_ordinary_execution_or_keep_allocator_frames_alive() {
    let source = "fn helper(Text value) returns Text { return concat(value,\"🙂\") }\nMemory arena = memory(2kb)\nnew Text saved = \"old\"\nplace in arena { saved = helper(\"Я\") }\narena.clear()\noutput(saved)";
    let output = generate(source, true);
    let Some(cc) = support::compiler() else {
        return;
    };
    let workspace = support::Workspace::new();
    let flags = if cfg!(windows) {
        vec!["-lws2_32"]
    } else {
        vec!["-pthread"]
    };
    let c = support::check_heap_allocations_at_exit(&output.c_code).replace(
        "if (sk_test_allocations)",
        "if (sk_test_allocations || sk_temp_current || sk_debug_frame_count)",
    );
    let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
    support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["Я🙂"]);
}
