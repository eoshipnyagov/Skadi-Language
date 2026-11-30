//! Desktop Unicode Task/Channel budgets and opt-in whole-program measurements.
#[path = "support/concurrency_probe.rs"]
mod probe;
mod support;
use std::fmt::Write;

fn generate(source: &str) -> String {
    let ast = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap();
    v01::codegen::transpile_unicode_program_to_c_with_options(&ast, Default::default())
        .unwrap_or_else(|e| panic!("{e}\n{source}"))
        .c_code
}
fn report_root() -> Option<std::path::PathBuf> {
    std::env::var_os("SKADI_CONCURRENCY_REPORT_DIR").map(Into::into)
}
fn record(source: &mut String, name: &str, n: usize, setup: &str, body: &str, result: &str) {
    writeln!(
        source,
        "fn {name}_{n}() returns Int {{\n{setup}\ntc_begin()\n{body}\ntc_end()"
    )
    .unwrap();
    write!(source, "output(\"{name},{n},\",{result}").unwrap();
    for i in 0..probe::METRICS.len() {
        write!(source, ",\",\",tc_read({i})").unwrap();
    }
    source.push_str(")\nreturn 0\n}\n");
}
fn operations() -> String {
    let mut source = format!(
        "{}fn scalar(Int value) returns Int {{ return value }}\nfn text_count(Text value) returns Int {{ return len(value) }}\nfn list_count(Int List value) returns Int {{ return len(value) }}\n",
        probe::DECLARATIONS
    );
    let mut calls = String::new();
    for n in [32, 128, 512] {
        for name in ["task_scalar", "task_text", "task_list"] {
            let (setup, call) = match name {
                "task_scalar" => ("new Int total=0\nnew Int i=0".to_owned(), "scalar(1)"),
                "task_text" => (
                    format!(
                        "new Text value=\"{}\"\nnew Int total=0\nnew Int i=0",
                        "Я".repeat(n)
                    ),
                    "text_count(value)",
                ),
                _ => (
                    format!(
                        "new Int List value=[]\nnew Int j=0\nwhile j < {n} {{ value.push(j)\nj++ }}\nnew Int total=0\nnew Int i=0"
                    ),
                    "list_count(value)",
                ),
            };
            // Fixed number of real tasks isolates payload size from launch count.
            record(
                &mut source,
                name,
                n,
                &setup,
                &format!(
                    "while i < 8 {{ Task(Int) job=run {call}\nnew Int result=wait job\ntotal=total+result\ni++ }}"
                ),
                "total",
            );
            writeln!(calls, "{name}_{n}()").unwrap();
        }
        for name in [
            "scalar_try",
            "scalar_zero",
            "text_pair",
            "list_pair",
            "text_full",
            "text_closed",
            "text_zero_full",
        ] {
            let (setup,body)=match name {
                "scalar_try"=>("Channel(Int) queue=channel(1)\nnew Int total=0\nnew Int i=0".to_owned(),
                    format!("while i < {n} {{ if not queue.try_send(i) {{ return 1 }}\nnew Int value=queue.receive()\ntotal=total+1\ni++ }}")),
                "scalar_zero"=>("Channel(Int) queue=channel(1)\nnew Int total=0\nnew Int i=0".to_owned(),
                    format!("while i < {n} {{ queue.send_for(i,0ns) on error {{ return 1 }}\nnew Int value=0\nvalue=queue.receive_for(0ns) on error {{ return 1 }}\ntotal++\ni++ }}")),
                "text_pair"=>(format!("Channel(Text) queue=channel(1)\nnew Text value=\"{}\"\nnew Int total=0\nnew Int i=0","Я".repeat(n)),
                    "while i < 8 { queue.send(value)\nnew Text result=queue.receive()\ntotal=total+len(result)\ni++ }".to_owned()),
                "list_pair"=>(format!("Channel(Int List) queue=channel(1)\nnew Int List value=[]\nnew Int j=0\nwhile j < {n} {{ value.push(j)\nj++ }}\nnew Int total=0\nnew Int i=0"),
                    "while i < 8 { queue.send(value)\nnew Int List result=queue.receive()\ntotal=total+len(result)\ni++ }".to_owned()),
                _=>{
                    let init=if name=="text_closed" { "queue.close()" } else { "queue.send(value)" };
                    let send=if name=="text_zero_full" { "queue.send_for(value,0ns) on error { total++ }" } else { "if not queue.try_send(value) { total++ }" };
                    (format!("Channel(Text) queue=channel(1)\nnew Text value=\"{}\"\n{init}\nnew Int total=0\nnew Int i=0","Я".repeat(n)),format!("while i < {n} {{ {send}\ni++ }}"))
                }
            };
            record(&mut source, name, n, &setup, &body, "total");
            writeln!(calls, "{name}_{n}()").unwrap();
        }
    }
    source.push_str(&calls);
    source
}
#[test]
fn task_and_channel_operation_budgets() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let source = operations();
    let c = probe::instrument(&generate(&source));
    let mut csv = format!(
        "scenario,n,result,{},optimization\n",
        probe::METRICS.join(",")
    );
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        let output = support::execute(&exe, &workspace.0, &[], "");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert_eq!(stdout.lines().count(), 30, "{stdout}");
        for line in stdout.lines() {
            let p: Vec<_> = line.split(',').collect();
            assert_eq!(p.len(), 14, "{line}");
            let n: u64 = p[1].parse().unwrap();
            let result: u64 = p[2].parse().unwrap();
            let m: Vec<u64> = p[3..].iter().map(|v| v.parse().unwrap()).collect();
            let expected = match p[0] {
                "task_scalar" => 8,
                "task_text" | "task_list" | "text_pair" | "list_pair" => 8 * n,
                _ => n,
            };
            assert_eq!(result, expected, "{line}");
            assert_eq!(m[4], 0, "no UTF-8 revalidation: {line}");
            match p[0] {
                "task_scalar" => {
                    assert_eq!(m[0], 8, "one owned envelope, no launch allocation: {line}");
                    assert_eq!(m[10], 8, "{line}");
                }
                "task_text" | "task_list" => {
                    assert_eq!(m[0], 16, "one envelope and one capture per task: {line}");
                    assert_eq!(m[10], 8, "{line}");
                }
                "scalar_try" | "scalar_zero" => {
                    assert_eq!(m[0], 0, "allocation-free scalar steady state: {line}");
                    assert_eq!(m[8], n, "{line}");
                    assert_eq!(m[5], 0, "POD try_send needs no snapshot preflight: {line}");
                    assert_eq!(m[9], 0, "zero timeout needs no deadline clock: {line}");
                }
                "text_pair" | "list_pair" => {
                    assert_eq!(m[0], 8, "one owned snapshot per message: {line}");
                    assert_eq!(m[6], 8, "{line}");
                    assert_eq!(m[8], 8, "{line}");
                }
                "text_full" | "text_closed" => {
                    assert_eq!(m[0], 0, "fast reject does not snapshot: {line}");
                    assert_eq!(m[3], 0, "{line}");
                    assert_eq!(m[5], n, "keep managed snapshot preflight: {line}");
                }
                "text_zero_full" => {
                    assert_eq!(
                        m[0], n,
                        "blocking/timed send prepares snapshot before publication: {line}"
                    );
                    assert_eq!(m[9], 0, "zero timeout needs no deadline clock: {line}");
                }
                _ => panic!("{line}"),
            }
            writeln!(csv, "{line},{opt}").unwrap();
            eprintln!("CONCURRENCY_COST {line},{opt}");
        }
    }
    if let Some(root) = report_root() {
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("operations.csv"), csv).unwrap();
        std::fs::write(root.join("operations.skd"), source).unwrap();
        std::fs::write(root.join("operations.c"), c).unwrap();
    }
}

fn run_source(source: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    let c = probe::instrument(&generate(&format!(
        "{}tc_begin()\n{source}\ntc_end()",
        probe::DECLARATIONS
    )));
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
    }
}

#[test]
fn five_producers_share_a_bounded_queue_without_losing_messages_or_leases() {
    run_source(
        r#"
fn produce(Channel(Int) queue, Int base) {
    iterate range(64) as i { queue.send(base+i) }
}
Channel(Int) queue=channel(1)
new Int List seen=[0,0,0,0,0]
Task a=run produce(queue,0)
Task b=run produce(queue,1000)
Task c=run produce(queue,2000)
Task d=run produce(queue,3000)
Task e=run produce(queue,4000)
new Int total=0
new Bool valid=true
iterate range(320) as i { new Int value=queue.receive()
    new Int producer=value/1000
    new Int sequence=value mod 1000
    if producer < 0 or producer >= 5 { valid=false } else {
        if sequence != seen[producer] { valid=false }
        seen[producer]=seen[producer]+1
    }
    total=total+value }
wait a
wait b
wait c
wait d
wait e
if not valid { return 1 }
iterate seen as count { if count != 64 { return 3 } }
queue.close()
output(total)
"#,
        &["650080"],
    );
}

#[test]
fn zero_timeout_keeps_statuses_and_scalar_try_send_evaluates_arguments_once() {
    run_source(
        r#"
fn next(edit Int calls) returns Int { calls++
    return calls }
Channel(Int) queue=channel(1)
new Int calls=0
output(queue.try_send(next(edit calls)))
output(queue.try_send(next(edit calls)))
new Int value=0
value=queue.receive_for(0ns) on error { return 1 }
output(value, "|", calls)
value=queue.receive_for(0ns) on error failure { output(failure.reason == ErrorReason.TimedOut) }
queue.send_for(7,0ns) on error { return 1 }
queue.send_for(8,0ns) on error failure { output(failure.reason == ErrorReason.TimedOut) }
queue.close()
output(queue.try_send(next(edit calls)), "|", calls)
value=queue.receive_for(0ns) on error { return 1 }
output(value)
value=queue.receive_for(0ns) on error failure { output(failure.reason == ErrorReason.Closed) }
queue.send_for(9,0ns) on error failure { output(failure.reason == ErrorReason.Closed) }
fn worker() { pass }
Task task=run worker()
wait task
"#,
        &[
            "true", "false", "1|2", "true", "true", "false|3", "7", "true", "true",
        ],
    );
}

#[test]
fn native_start_failure_after_sync_setup_releases_owned_captures() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let source = format!(
        r#"{}
fn worker(Text text, Int List values) {{ output("unexpected worker") }}
tc_begin()
Channel(Int) queue = channel(1)
new Text text = concat("Я", "🙂")
new Int List values = [1,2]
Task task = run worker(text,values)
wait task
"#,
        probe::DECLARATIONS
    );
    let c = probe::instrument(&generate(&source));
    let windows = "CreateThread(NULL, 0, sk_task_platform_entry, task, 0, NULL)";
    let posix = "pthread_create(&task->thread, NULL, sk_task_platform_entry, task)";
    assert_eq!(c.matches(windows).count(), 1);
    assert_eq!(c.matches(posix).count(), 1);
    let c = c
        .replace(windows, "((HANDLE)NULL)")
        .replace(posix, "EAGAIN");
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        let output = support::execute(&exe, &workspace.0, &[], "");
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        assert!(output.stdout.is_empty(), "worker must not start");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("SC-RT-301") && !stderr.contains("leaked runtime storage"),
            "{stderr}"
        );
    }
}

#[test]
fn report_uninstrumented_launch_queue_and_pipeline_timings() {
    let Some(root) = report_root() else { return };
    assert!(support::audit_sanitizer_mode().is_none());
    let Some(cc) = support::compiler() else {
        return;
    };
    let mut source="fn scalar(Int value) returns Int { return value }\nfn produce(Channel(Int) queue,Int count) { new Int i=0\nwhile i<count { queue.send(i)\ni++ } }\n".to_owned();
    let mut calls = String::new();
    for n in [64, 512, 4096] {
        for name in ["launch", "try_pair", "zero_pair", "pipeline"] {
            let (setup, body, expected) = match name {
                "launch" => (
                    String::new(),
                    format!(
                        "while i < {n} {{ Task(Int) job=run scalar(1)\nnew Int value=wait job\ntotal=total+value\ni++ }}"
                    ),
                    n,
                ),
                "try_pair" | "zero_pair" => {
                    let send = if name == "try_pair" {
                        "if not queue.try_send(i) { return 1 }"
                    } else {
                        "queue.send_for(i,0ns) on error { return 1 }"
                    };
                    let receive = if name == "try_pair" {
                        "queue.receive()"
                    } else {
                        "queue.receive_for(0ns) on error { return 1 }"
                    };
                    (
                        "Channel(Int) queue=channel(1)".to_owned(),
                        format!(
                            "while i < {} {{ {send}\nnew Int value=0\nvalue={receive}\ntotal++\ni++ }}",
                            n * 32
                        ),
                        n * 32,
                    )
                }
                _ => (
                    "Channel(Int) queue=channel(16)".to_owned(),
                    format!(
                        "Task worker=run produce(queue,{n})\nwhile i < {n} {{ new Int value=queue.receive()\ntotal=total+value\ni++ }}\nwait worker"
                    ),
                    n * (n - 1) / 2,
                ),
            };
            writeln!(source,"fn {name}_{n}() returns Int {{\n{setup}\nnew Int total=0\nnew Int i=0\nnew Time begin=now()\n{body}\nnew Duration spent=elapsed(begin)\nif total!={expected} {{ return 1 }}\noutput(\"{name},{n},\",as_nanoseconds(spent))\nreturn 0\n}}").unwrap();
            writeln!(calls, "{name}_{n}()").unwrap();
        }
    }
    source.push_str(&calls);
    let c = generate(&source);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("timings.skd"), source).unwrap();
    std::fs::write(root.join("timings.c"), &c).unwrap();
    let mut csv = String::from("scenario,n,optimization,internal_ns,process_ns\n");
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        let mut rows = vec![Vec::new(); 12];
        for run in 0..4 {
            let begin = std::time::Instant::now();
            let output = support::execute(&exe, &workspace.0, &[], "");
            let process = begin.elapsed().as_nanos();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            let stdout = String::from_utf8(output.stdout).unwrap();
            assert_eq!(stdout.lines().count(), 12, "{stdout}");
            for (i, line) in stdout.lines().enumerate() {
                let p: Vec<_> = line.split(',').collect();
                if run > 0 {
                    rows[i].push((
                        p[2].parse::<u128>().unwrap(),
                        process,
                        format!("{},{}", p[0], p[1]),
                    ));
                }
            }
        }
        for mut row in rows {
            row.sort_by_key(|v| v.0);
            let (ns, process, name) = &row[1];
            writeln!(csv, "{name},{opt},{ns},{process}").unwrap();
            eprintln!("CONCURRENCY_TIMING {name},{opt},{ns},{process}");
        }
    }
    std::fs::write(root.join("timings.csv"), csv).unwrap();
    let version = std::process::Command::new(cc)
        .arg("--version")
        .output()
        .unwrap();
    std::fs::write(root.join("environment.txt"),format!("os={}\narch={}\ncompiler={}\nwarmup=1\nruns=3\nmedian internal interval; paired process duration includes all 12 scenarios\n",std::env::consts::OS,std::env::consts::ARCH,String::from_utf8_lossy(&version.stdout))).unwrap();
}
