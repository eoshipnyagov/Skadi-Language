//! Cross-feature stress: exact delivery, region reuse and cancellation.
//! No instrumentation shared between threads and no speed pass/fail thresholds.
mod support;

#[test]
#[ignore = "KR-048: hidden Memory.clear allows use-after-free; run under ASan/UBSan"]
fn clearing_active_region_through_call_must_fail_before_dereferencing_storage() {
    assert_clear_fails_safely(include_str!("../docs/repros/memory-clear-through-call.skd"));
}

#[test]
#[ignore = "KR-048: factory Text outlives a hidden clear; run under ASan/UBSan"]
fn clearing_factory_region_through_call_must_fail_before_dereferencing_storage() {
    assert_clear_fails_safely(include_str!(
        "../docs/repros/memory-clear-factory-through-call.skd"
    ));
}

fn assert_clear_fails_safely(source: &str) {
    if let Err(error) = support::frontend(source) {
        assert!(
            error.contains("SC-SEM-061") && error.contains("clear"),
            "{error}"
        );
        return;
    }
    assert_eq!(
        support::audit_sanitizer_mode().as_deref(),
        Some("address,undefined"),
        "Run this known-defect reproducer under the ASan/UBSan audit mode"
    );
    let cc = support::compiler().expect("sanitizer compiler required");
    for flags in [vec![], vec!["-O2"]] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &support::generate(source), &workspace.0, &flags).unwrap();
        let result = support::execute(&exe, &workspace.0, &[], "");
        let errors = String::from_utf8_lossy(&result.stderr);
        assert!(
            !result.status.success()
                && errors.contains("Skadi memory runtime error:")
                && !errors.contains("AddressSanitizer"),
            "Expected rejection or controlled Memory failure, not invalid memory access: {errors}"
        );
    }
}

fn run(source: &str, expected: &str, repeats: usize) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for flags in [vec![], vec!["-O2"]] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &support::generate(source), &workspace.0, &flags).unwrap();
        for _ in 0..repeats {
            let lines: Vec<_> = expected.lines().collect();
            support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &lines);
        }
    }
}

#[test]
fn concurrent_owned_messages_survive_region_reuse_and_exact_delivery() {
    for (capacity, retry) in [
        (1, false),
        (8, false),
        (64, false),
        (1, true),
        (8, true),
        (64, true),
    ] {
        let send = if retry {
            "while not queue.try_send(message) { sleep(1us) }"
        } else {
            "queue.send(message)"
        };
        let source = format!(
            r#"
struct Message {{ Int id Text body }}
fn produce(Channel(Message) queue, Int base, Text prefix) {{
    Memory scratch = memory(64b, allow grow)
    new Int i = 0
    while i < 128 {{
        place in scratch {{
            new Text work = concat(prefix, "-scratch")
            if len(work) != 9 {{ return }}
        }}
        scratch.reset()
        new Message message = {{id = base + i, body = concat(prefix, "-payload")}}
        {send}
        i = i + 1
    }}
}}
Channel(Message) queue = channel({capacity})
Task a = run produce(queue, 0, "A")
Task b = run produce(queue, 128, "B")
Task c = run produce(queue, 256, "C")
Task d = run produce(queue, 384, "D")
new Int List seen = []
new Int violations = 0
new Int i = 0
while i < 512 {{ seen.push(0)
i = i + 1 }}
i = 0
while i < 512 {{
    new Message message = queue.receive()
    if message.id < 0 or message.id >= 512 {{
        violations = violations + 1
    }} else {{
        if seen[message.id] != 0 {{ violations = violations + 1 }}
        seen[message.id] = 1
        when message.id / 128 {{
            is 0 {{ if message.body != "A-payload" {{ violations = violations + 1 }} }}
            is 1 {{ if message.body != "B-payload" {{ violations = violations + 1 }} }}
            is 2 {{ if message.body != "C-payload" {{ violations = violations + 1 }} }}
            is 3 {{ if message.body != "D-payload" {{ violations = violations + 1 }} }}
            else {{ violations = violations + 1 }}
        }}
    }}
    i = i + 1
}}
wait a
wait b
wait c
wait d
queue.close()
new Int total = 0
iterate seen as value {{ total = total + value }}
output(total)
output(violations)
"#
        );
        run(&source, "512\n0", if retry { 4 } else { 8 });
    }
}

#[test]
fn local_region_owned_messages_are_rejected_before_channel_escape() {
    let source = r#"
struct Message { Text body }
Channel(Message) queue = channel(1)
Memory scratch = memory(64b, allow grow)
place in scratch {
    new Message message = {body = concat("local", "-payload")}
    queue.send(message)
}
"#;
    let error = support::frontend(source).unwrap_err();
    assert!(
        error.contains("SC-SEM-080") && error.contains("region-owned"),
        "{error}"
    );
}

#[test]
fn repeated_grow_child_clear_reuses_regions_without_stale_storage() {
    let source = r#"
Memory root = memory(64b, allow grow)
new Int total = 0
new Int cycle = 0
while cycle < 128 {
    place in root {
        Memory child = memory.child(4kb)
        place in child {
            new Text List words = []
            new Int i = 0
            while i < 8 {
                new Text value = concat("child", "value")
                words.push(value)
                i = i + 1
            }
            iterate words as word { total = total + len(word) }
        }
        new Int List numbers = []
        new Int i = 0
        while i < 128 { numbers.push(i)
        i = i + 1 }
        iterate numbers as number { total = total + number }
    }
    root.reset()
    cycle = cycle + 1
}
output(total)
"#;
    run(source, "1050624", 3);
}

#[test]
fn repeated_cancellation_releases_pending_text_and_preserves_backlog() {
    let source = r#"
fn sender(Channel(Text) queue, Channel(Int) ready) returns Int {
    new Text pending = concat("cancelled", "-value")
    ready.send(1)
    queue.send(pending) on error { return 1 }
    return 0
}
fn cancel_cycle() returns Int {
    Channel(Text) queue = channel(1)
    Channel(Int) ready = channel(1)
    queue.send("occupied")
    Task(Int) job = run sender(queue, ready)
    new Int signal = ready.receive()
    stop job
    new Int result = wait job
    new Text backlog = queue.receive()
    queue.close()
    ready.close()
    if signal != 1 or result != 1 or backlog != "occupied" { return -1000 }
    return 1
}
new Int total = 0
new Int i = 0
while i < 32 { total = total + cancel_cycle()
i = i + 1 }
output(total)
"#;
    run(source, "32", 8);
}
