mod support;
use v01::{lexer::lex, parser::parse_program};

fn generate(source: &str) -> Result<String, String> {
    let program = parse_program(&lex(source).unwrap())?;
    v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
        .map(|output| output.c_code)
}

fn run(source: &str, input: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for source in [
        source.to_string(),
        v01::formatter::format_source(source).unwrap(),
    ] {
        let c = generate(&source).unwrap_or_else(|e| panic!("{e}\n{source}"));
        let workspace = support::Workspace::new();
        std::fs::write(workspace.0.join("invalid.txt"), [0xff]).unwrap();
        std::fs::write(workspace.0.join("empty.txt"), []).unwrap();
        for opt in ["-O0", "-O2"] {
            let exe = support::build(
                &cc,
                &support::check_heap_allocations_at_exit(&c),
                &workspace.0,
                &[opt],
            )
            .unwrap();
            support::assert_lines(&support::execute(&exe, &workspace.0, &[], input), expected);
        }
    }
}

#[test]
fn named_handlers_parse_and_format_on_all_existing_handler_forms() {
    for source in [
        "new Text value = read(\"file\") on error failure { return 1 }",
        "value = read(\"file\") on error failure { pass }",
        "owner.value = read(\"file\") on error failure { pass }",
        "write(\"file\",\"text\") on error failure { pass }",
        "value = items.pop() on error failure { pass }",
        "Memory region = memory(1kb) on error failure { return 1 }",
        "place in region { pass } on error failure { pass }",
        "wait worker for 1ms on error failure { pass }",
    ] {
        let formatted = v01::formatter::format_source(source).unwrap();
        assert!(formatted.contains("on error failure {"), "{formatted}");
        assert_eq!(
            formatted,
            v01::formatter::format_source(&formatted).unwrap()
        );
        parse_program(&lex(&formatted).unwrap()).unwrap();
    }
    for source in [
        "write(1) on error first second { pass }",
        "write(1) on error(failure) { pass }",
        "write(1) on error as failure { pass }",
    ] {
        let e = parse_program(&lex(source).unwrap()).unwrap_err();
        assert!(e.contains("SC-PARSE-"), "{e}");
    }
}

#[test]
fn error_bindings_are_scoped_immutable_and_typed() {
    for source in [
        "write(\"x\",\"x\") on error failure { failure = 1 }",
        "write(\"x\",\"x\") on error failure { failure.reason = ErrorReason.IoError }",
        "write(\"x\",\"x\") on error failure { pass }\noutput(failure)",
        "new Int failure = 1\nwrite(\"x\",\"x\") on error failure { pass }",
        "write(\"x\",\"x\") on error failure { write(\"x\",\"x\") on error failure { pass } }",
        "write(\"x\",\"x\") on error failure { output(failure.code) }",
        "write(\"x\",\"x\") on error failure { output(failure.matches(1)) }",
        "write(\"x\",\"x\") on error failure { output(failure.matches()) }",
        "output(ErrorReason.Unknown)",
        "new Bool value = ErrorReason.IoError == 1",
        "tag ErrorReason { Fake }",
    ] {
        let e = generate(source).unwrap_err();
        assert!(
            e.contains("Semantic error") && e.contains("SC-SEM-"),
            "{source}: {e}"
        );
    }
}

#[test]
fn user_error_and_checked_conversion_with_the_same_raw_code_do_not_match() {
    run(
        r#"
label ErrorCode { Ok = 0
InvalidInput = 1 }
danger fn fail() returns Int { return error InvalidInput }
new Int value = 42
value = fail() on error failure {
    output(failure.reason == ErrorReason.UserError, "|", failure.matches(ErrorCode.InvalidInput))
    output(failure)
}
new i8 small = 7
small = as_i8(1000) on error failure {
    output(failure.reason == ErrorReason.InvalidValue, "|", failure.matches(ErrorCode.InvalidInput))
}
output(value,"|",small)
"#,
        "",
        &["true|true", "UserError(1)", "true|false", "42|7"],
    );
}

#[test]
fn source_errors_keep_their_original_cause_and_destination() {
    run(
        r#"
new Text value = "kept"
value = read("missing.txt") on error failure {
    output(failure.reason == ErrorReason.NotFound)
    write("missing-folder/log.txt", "log") on error log_failure {
        output(log_failure.reason == ErrorReason.NotFound)
        output(failure.reason == ErrorReason.NotFound)
    }
}
value = read("invalid.txt") on error failure {
    output(failure.reason == ErrorReason.InvalidUtf8)
}
value = read("bad\0path") on error failure {
    output(failure.reason == ErrorReason.InvalidPath)
}
output(value)
value = read("empty.txt") on error failure { return 2 }
output(len(value))
"#,
        "",
        &["true", "true", "true", "true", "true", "kept", "0"],
    );
}

#[test]
fn eof_is_not_an_empty_input_line_and_when_accepts_reason_variants() {
    let source = r#"
new Text value = "old"
value = input("") on error failure {
    when failure.reason {
        is EndOfInput { output("eof") }
        else { output("wrong reason") }
    }
}
output(value)
"#;
    run(source, "", &["eof", "old"]);
    run(source, "\n", &[""]);
}

#[test]
fn empty_pop_and_placement_oom_have_separate_reasons() {
    run(
        r#"
new Int List items = []
new Int value = 9
value = items.pop() on error failure { output(failure.reason == ErrorReason.EmptyList) }
Memory region = memory(1b)
place in region { new Text text = concat("a","b") } on error failure {
    output(failure.reason == ErrorReason.OutOfMemory)
}
region.reset()
output(value)
"#,
        "",
        &["true", "true", "9"],
    );
}

#[test]
fn named_declarations_memory_creation_and_filesystem_failures_are_bound() {
    run(
        r#"
fn load() returns Text {
    new Text value = read("missing.txt") on error failure {
        output(failure.reason == ErrorReason.NotFound)
        return "fallback"
    }
    return value
}
fn allocate() returns Int {
    Memory tiny = memory(0b) on error failure {
        output(failure.reason == ErrorReason.OutOfMemory)
        return 7
    }
    return 0
}
output(load())
output(allocate())
new Path List paths = []
paths = fs.list("missing-directory") on error failure {
    output(failure.reason == ErrorReason.NotFound)
}
"#,
        "",
        &["true", "fallback", "true", "7", "true"],
    );
}

#[test]
fn failure_info_is_a_stable_value_and_handler_loop_exits_keep_cleanup() {
    run(
        r#"
fn snapshot(view ErrorInfo item) returns ErrorInfo { return item }
new Text value = "kept"
iterate range(3) as i {
    value = read("missing.txt") on error failure {
        new ErrorInfo saved = snapshot(view failure)
        value = read("invalid.txt") on error inner_failure {
            output(inner_failure.reason == ErrorReason.InvalidUtf8)
        }
        output(saved.reason == ErrorReason.NotFound)
        if i == 0 { continue }
        break
    }
    output("unreachable")
}
output(value)
"#,
        "",
        &["true", "true", "true", "true", "kept"],
    );
}

#[test]
fn capture_matching_and_direct_output_do_not_allocate_at_multiple_sizes() {
    assert!(
        !generate("output(1)")
            .unwrap()
            .contains("static SkUnicodeErrorInfo sk_error_capture(")
    );
    let Some(cc) = support::compiler() else {
        return;
    };
    for size in [1, 64, 1024] {
        let source = format!(
            r#"
label ErrorCode {{ Ok = 0
Other = 1 }}
new i8 value = 0
iterate range({size}) as i {{
    value = as_i8(1000) on error failure {{
        if failure.matches(ErrorCode.Other) {{ return 3 }}
        if failure.reason != ErrorReason.InvalidValue {{ return 4 }}
        output(failure)
    }}
}}
"#
        );
        let c = generate(&source).unwrap();
        let hook = "static void *sk_unicode_memory_allocate(void *context, size_t bytes) {";
        assert!(c.contains(hook));
        let c = c.replace(hook, &format!("{hook}\nabort();"));
        let workspace = support::Workspace::new();
        for opt in ["-O0", "-O2"] {
            let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
            let output = support::execute(&exe, &workspace.0, &[], "");
            support::assert_lines(&output, &vec!["InvalidValue: invalid value"; size]);
        }
    }
}

#[test]
fn channel_close_and_timeout_report_distinct_reasons() {
    run(
        r#"
Channel(Int) messages = channel(1)
new Int value = 9
value = messages.receive_for(1ms) on error failure {
    output(failure.reason == ErrorReason.TimedOut,"|",timed_out)
}
messages.close()
value = messages.receive() on error failure {
    output(failure.reason == ErrorReason.Closed)
}
output(value)
"#,
        "",
        &["true|true", "true", "9"],
    );
}

#[test]
fn timed_task_wait_and_stopped_worker_keep_independent_error_snapshots() {
    run(
        r#"
fn receive(Channel(Int) messages) returns Bool {
    new Int value = 0
    value = messages.receive() on error failure {
        return failure.reason == ErrorReason.Stopped
    }
    return false
}
Channel(Int) messages = channel(1)
Task(Bool) worker = run receive(messages)
new Bool stopped = false
stopped = wait worker for 1ms on error failure {
    output(failure.reason == ErrorReason.TimedOut,"|",timed_out)
    stop worker
    stopped = wait worker
    output(failure.reason == ErrorReason.TimedOut)
}
messages.close()
output(stopped)
"#,
        "",
        &["true|true", "true", "true"],
    );
}

#[test]
fn pop_allocation_failure_is_not_reported_as_an_empty_list() {
    run(
        r#"
new Text List items = ["payload"]
Memory tiny = memory(1b)
place in tiny {
    new Text value = ""
    value = items.pop() on error failure {
        output(failure.reason == ErrorReason.OutOfMemory)
    }
} on error outer_failure { output("unexpected placement failure") }
output(len(items))
"#,
        "",
        &["true", "1"],
    );
}

#[test]
fn foreign_status_does_not_alias_a_user_error_code() {
    let source = r#"
label ErrorCode { Ok = 0
InvalidInput = 1 }
external danger fn fail_external() returns i32
new i32 value = 7
value = fail_external() on error failure {
    output(failure.reason == ErrorReason.IoError,"|",failure.matches(ErrorCode.InvalidInput))
}
output(value)
"#;
    let Some(cc) = support::compiler() else {
        return;
    };
    let c = generate(source).unwrap();
    let c = format!("{c}\nint fail_external(int32_t *out) {{ (void)out; return 1; }}\n");
    let workspace = support::Workspace::new();
    let exe = support::build(&cc, &c, &workspace.0, &["-O2"]).unwrap();
    support::assert_lines(
        &support::execute(&exe, &workspace.0, &[], ""),
        &["true|false", "7"],
    );
}

#[test]
fn os_error_mapping_is_captured_at_open_and_unknown_codes_stay_generic() {
    let Some(cc) = support::compiler() else {
        return;
    };
    for (errno, reason) in [("EACCES", "PermissionDenied"), ("1234567", "IoError")] {
        let source = format!(
            r#"
new Text value = "kept"
value = read("file.txt") on error failure {{
    output(failure.reason == ErrorReason.{reason})
}}
output(value)
"#
        );
        let c = generate(&source).unwrap();
        let prefix = "static FILE *sk_unicode_open_path_mode(";
        let c = c.replace(prefix, &format!("static FILE *sk_test_open(const void *path, const void *mode) {{ (void)path; (void)mode; errno={errno}; return NULL; }}\n{prefix}"))
            .replace("_wfopen(wide,wide_mode)", "sk_test_open(wide,wide_mode)")
            .replace("fopen((const char*)path.data,mode)", "sk_test_open(path.data,mode)");
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &["-O2"]).unwrap();
        support::assert_lines(
            &support::execute(&exe, &workspace.0, &[], ""),
            &["true", "kept"],
        );
    }
}

#[test]
fn invalid_symbol_separator_and_computed_duration_report_invalid_value() {
    run(
        r#"
new Symbol letter = "A"
letter = symbol_from_code(-1) on error failure {
    output(failure.reason == ErrorReason.InvalidValue)
}
new Text List fields = []
fields = split("text", "") on error failure {
    output(failure.reason == ErrorReason.InvalidValue)
}
new Duration duration = 1ms
duration = duration_from_seconds(1.0 / 0.0) on error failure {
    output(failure.reason == ErrorReason.InvalidValue)
}
output(letter,"|",duration)
"#,
        "",
        &["true", "true", "true", "A|1ms"],
    );
}

#[test]
fn failure_output_reports_write_failure_through_the_existing_status() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let c = generate(
        r#"
new i8 value = 0
value = as_i8(1000) on error failure {
    new Int status = output(failure)
    return status
}
return 2
"#,
    )
    .unwrap();
    let hook = "fputs(names[index],stdout) != EOF";
    assert!(c.contains(hook));
    let c = c.replace(hook, "false");
    let workspace = support::Workspace::new();
    let exe = support::build(&cc, &c, &workspace.0, &["-O2"]).unwrap();
    assert_eq!(
        support::execute(&exe, &workspace.0, &[], "").status.code(),
        Some(1)
    );
}
