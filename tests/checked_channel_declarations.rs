mod support;

fn generate(source: &str) -> Result<String, String> {
    let ast = v01::parser::parse_program(&v01::lexer::lex(source).unwrap())?;
    v01::codegen::transpile_unicode_program_to_c_with_options(&ast, Default::default())
        .map(|out| out.c_code)
}

fn run(source: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for source in [
        source.to_owned(),
        v01::formatter::format_source(source).unwrap(),
    ] {
        let c = support::check_heap_allocations_at_exit(
            &generate(&source).unwrap_or_else(|e| panic!("{e}\n{source}")),
        );
        for opt in ["-O0", "-O2"] {
            let workspace = support::Workspace::new();
            let exe = support::build(
                &cc,
                &c,
                &workspace.0,
                &[opt, "-Werror=incompatible-pointer-types"],
            )
            .unwrap();
            support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
        }
    }
}

#[test]
fn original_reproducer_compiles_and_runs() {
    run(
        include_str!("../docs/repros/channel-scalar-receive-declaration.skd"),
        &["42"],
    );
}

#[test]
fn scalar_borrowed_receivers_numeric_coercion_and_timeout_evaluate_once() {
    run(
        r#"
fn timeout(edit Int calls) returns Duration { calls++
    return 0ns }
fn take(Channel(Int) queue) returns Int {
    new Int result = queue.receive_for(0ns) on error { return -1 }
    return result
}
Channel(Int) queue = channel(4)
queue.send(42)
queue.send(7)
queue.send(9)
queue.send(11)
new Int calls = 0
new Int value = queue.receive_for(timeout(edit calls)) on error { return 1 }
new Float floating = queue.receive() on error { return 2 }
new f64 wide = queue.receive_for(1ms) on error failure { output(failure)
    return 3 }
output(value, "|", calls, "|", floating == 7.0, "|", wide == 9.0, "|", take(queue))
queue.close()
"#,
        &["42|1|true|true|11"],
    );
}

#[test]
fn timed_and_untimed_declaration_handlers_keep_reasons_and_timeout_scope() {
    run(
        r#"
fn timed() returns Int {
    Channel(Int) queue = channel(1)
    new Int value = queue.receive_for(0ns) on error failure {
        output(failure.reason == ErrorReason.TimedOut, "|", timed_out)
        return 10
    }
    return value
}
fn closed() returns Int {
    Channel(Text) queue = channel(1)
    queue.close()
    new Text value = queue.receive_for(0ns) on error failure {
        output(failure.reason == ErrorReason.Closed, "|", timed_out)
        return 20
    }
    return len(value)
}
fn untimed() returns Int {
    Channel(Int List) queue = channel(1)
    queue.close()
    new Int List value = queue.receive() on error failure {
        output(failure.reason == ErrorReason.Closed)
        return 30
    }
    return len(value)
}
new Int a = timed()
new Int b = closed()
new Int c = untimed()
output(a, "|", b, "|", c)
"#,
        &["true|true", "true|false", "true", "10|20|30"],
    );
}

#[test]
fn managed_payload_declarations_adopt_results_without_losing_ownership() {
    run(
        r#"
struct Packet { Text title Int List values }
Channel(Text) texts = channel(1)
texts.send("Я\0🙂")
new Text text = texts.receive_for(0ns) on error { return 1 }
Channel(Path) paths = channel(1)
new Path input = "root/file"
paths.send(input)
new Path path = paths.receive_for(0ns) on error { return 2 }
Channel(Text List) lists = channel(1)
new Text List words = ["Я", "中🙂"]
lists.send(words)
words[0] = "caller"
new Text List received = lists.receive_for(0ns) on error { return 3 }
Channel(Packet) records = channel(1)
new Packet packet = {title = "message", values = [3,4]}
records.send(packet)
packet.values[0] = 99
new Packet result = records.receive() on error failure { output(failure)
    return 4 }
output(len(text), "|", byte_len(text), "|", path, "|", received[0], "|", received[1], "|", result.title, "|", result.values[0])
"#,
        &["3|7|root/file|Я|中🙂|message|3"],
    );
}

#[test]
fn regional_checked_declarations_escape_only_by_copy_and_recover_oom() {
    run(
        r#"
fn tiny(Channel(Text) queue) returns Int {
    Memory arena = memory(1b)
    place in arena {
        new Text value = queue.receive_for(0ns) on error failure {
            output(failure.reason == ErrorReason.OutOfMemory)
            return 10
        }
    } on error { return -1 }
    return -2
}
Channel(Text) queue = channel(1)
queue.send("Я🙂")
Memory arena = memory(4kb)
new Text saved = ""
place in arena {
    new Text value = queue.receive_for(0ns) on error { return 1 }
    saved = value
} on error { return 2 }
arena.reset()
output(saved)
queue.send("payload")
output(tiny(queue))
new Text previous = "old"
previous = queue.receive_for(0ns) on error failure {
    output(failure.reason == ErrorReason.TimedOut)
}
output(previous)
"#,
        &["Я🙂", "true", "10", "true", "old"],
    );
}

#[test]
fn declaration_handlers_can_propagate_typed_user_errors_from_danger_functions() {
    run(
        r#"
label ErrorCode { Ok = 0
Missing = 1 }
danger fn take(Channel(Int) queue) returns Int {
    new Int value = queue.receive_for(0ns) on error failure {
        output(failure.reason == ErrorReason.TimedOut)
        return error Missing
    }
    return value
}
Channel(Int) queue = channel(1)
new Int previous = 5
previous = take(queue) on error failure {
    output(failure.matches(ErrorCode.Missing))
}
queue.send(42)
new Int ready = take(queue) on error { return 1 }
output(previous, "|", ready)
"#,
        &["true", "true", "5|42"],
    );
}

#[test]
fn checked_declarations_inside_workers_keep_handled_timeouts_out_of_task_failure_state() {
    run(
        r#"
fn take(Channel(Int) queue) returns Int {
    new Int value = queue.receive_for(0ns) on error failure {
        if timed_out and failure.reason == ErrorReason.TimedOut { return 10 }
        return 20
    }
    return value
}
Channel(Int) queue = channel(1)
queue.send(42)
Task(Int) ready = run take(queue)
new Int first = wait ready
Task(Int) empty = run take(queue)
new Int second = wait empty
output(first, "|", second)
"#,
        &["42|10"],
    );
}

#[test]
fn declaration_and_assignment_share_checked_receive_argument_diagnostics() {
    for (call, wording) in [
        ("queue.receive_for()", "expects 1 argument(s), got 0"),
        ("queue.receive_for(0ns,0ns)", "expects 1 argument(s), got 2"),
        ("queue.receive(0ns)", "expects 0 argument(s), got 1"),
        ("queue.receive_for(1)", "expects Duration"),
    ] {
        for statement in [
            format!("new Int value = {call} on error {{ return 1 }}"),
            format!("new Int value = 0\nvalue = {call} on error {{ return 1 }}"),
        ] {
            let e = generate(&format!("Channel(Int) queue=channel(1)\n{statement}")).unwrap_err();
            assert!(
                e.contains("Semantic error") && e.contains("SC-SEM-") && e.contains(wording),
                "{e}"
            );
        }
    }
}

#[test]
fn invalid_checked_declarations_do_not_escape_existing_type_scope_and_lifecycle_rules() {
    for (declaration, wording) in [
        (
            "new Int value=queue.receive_for(0ns) on error { pass }",
            "requires its 'on error' handler to terminate",
        ),
        (
            "new Text value=queue.receive_for(0ns) on error { return 1 }",
            "type mismatch in declaration",
        ),
        (
            "new value=queue.receive_for(0ns) on error { return 1 }",
            "requires an explicit type",
        ),
        (
            "constant Int value=queue.receive_for(0ns) on error { return 1 }",
            "constant cannot be initialized",
        ),
        (
            "new Int value=queue.receive_for(0ns) on error { output(value)\nreturn 1 }",
            "'value'",
        ),
        (
            "new Int value=queue.receive() on error { output(timed_out)\nreturn 1 }",
            "timed_out is only available",
        ),
        (
            "new Int value=queue.receive_for(0ns) on error failure { return 1 }\noutput(failure)",
            "'failure'",
        ),
        (
            "new Int value=queue.receive_for(0ns) on error { return 1 }\noutput(timed_out)",
            "timed_out is only available",
        ),
        (
            "Channel(Int) other=move queue\nnew Int value=queue.receive_for(0ns) on error { return 1 }",
            "was moved",
        ),
    ] {
        let e = generate(&format!("Channel(Int) queue=channel(1)\n{declaration}")).unwrap_err();
        assert!(
            e.contains("Semantic error") && e.contains("SC-SEM-") && e.contains(wording),
            "{declaration}: {e}"
        );
    }
}

#[test]
fn handler_exit_cannot_abandon_an_unjoined_task() {
    let e = generate(
        r#"
fn worker() { pass }
Channel(Int) queue=channel(1)
Task job=run worker()
new Int value=queue.receive_for(0ns) on error { return 1 }
wait job
"#,
    )
    .unwrap_err();
    assert!(
        e.contains("Semantic error") && e.contains("SC-SEM-") && e.contains("wait"),
        "{e}"
    );
}
