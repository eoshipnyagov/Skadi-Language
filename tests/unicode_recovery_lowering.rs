mod support;

fn generate(source: &str) -> String {
    let program = support::frontend(source).unwrap_or_else(|error| panic!("{error}\n{source}"));
    v01::codegen::transpile_unicode_carrier_slice(&program, Default::default())
        .unwrap_or_else(|error| panic!("{error}\n{source}"))
}

fn checked(c: &str, success: bool) -> String {
    let condition = if success {
        "if (sk_test_allocations || sk_temp_current || sk_text_readers || sk_mem_current() || __sku_test_failure_pending())"
    } else {
        "if (sk_test_allocations || sk_temp_current || sk_text_readers || sk_mem_current())"
    };
    let c = support::check_heap_allocations_at_exit(c)
        .replace("if (sk_test_allocations)", condition)
        .replace(
            "unreleased Skadi allocations:",
            "unreleased Skadi allocations/frames/placement/failure:",
        );
    if success {
        format!(
            "static int __sku_test_failure_pending(void);\n{c}\nstatic int __sku_test_failure_pending(void) {{ return sk_unicode_failure.kind != SK_UNICODE_FAILURE_NONE; }}\n"
        )
    } else {
        c
    }
}

fn run(source: &str, lines: &[&str]) {
    let c = checked(&generate(source), true);
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), lines);
    }
}

#[test]
fn danger_assignment_success_and_failure_commit_only_successful_results() {
    run(
        r#"
label ErrorCode { Ok = 0 Failed = 7 }
danger fn make(Bool fail) returns Text {
    new Text prepared = concat("Я", "\0中")
    if fail { return error ErrorCode.Failed }
    return prepared
}
new Text saved = concat("old", " value")
saved = make(true) on error { output("caught") }
output(saved)
saved = make(false) on error { output("unexpected") }
output(len(saved), "|", saved)
"#,
        &["caught", "old value", "3|Я\0中"],
    );
}

#[test]
fn typed_fallible_declarations_handle_scalar_list_record_and_early_failure_return() {
    run(
        r#"
label ErrorCode { Ok = 0 Failed = 7 }
struct Row { Text name Text List words }
danger fn row(Bool fail) returns Row {
    new Row prepared = {name = concat("name", " value"), words = ["cat", "dog"]}
    if fail { return error Failed }
    return prepared
}
danger fn words() returns Text List { return ["Я", "中"] }
danger fn count() returns Int { return 42 }
new Row good = row(false) on error { return 1 }
new Text List list = words() on error { return 1 }
new Int number = count() on error { return 1 }
output(good.name, "|", good.words[1], "|", list[0], "|", number)
new Row bad = row(true) on error { output("failed declaration")
    return 0 }
output("unreachable")
"#,
        &["name value|dog|Я|42", "failed declaration"],
    );
}

#[test]
fn ignored_danger_results_are_released_and_edit_effects_are_not_rolled_back() {
    run(
        r#"
label ErrorCode { Ok = 0 Failed = 7 }
danger fn action(edit Text original, Bool fail) returns Text List {
    original = concat(original, "!")
    new Text List result = [original]
    if fail { return error Failed }
    return result
}
new Text original = "old"
action(edit original, false) on error { output("unexpected") }
action(edit original, true) on error { output("caught") }
output(original)
"#,
        &["caught", "old!!"],
    );
}

#[test]
fn nested_handlers_propagate_new_error_and_restore_parent_failure_state() {
    run(
        r#"
label ErrorCode { Ok = 0 Inner = 7 Outer = 9 }
danger fn inner() returns Text { return error Inner }
danger fn outer() returns Text {
    new Text result = "previous"
    result = inner() on error {
        new Text List details = [concat("handler", " owned")]
        return error Outer
    }
    return result
}
new Text value = "saved"
value = outer() on error { output("outer caught") }
output(value)
new Text after = concat("after", " recovery")
output(after)
"#,
        &["outer caught", "saved", "after recovery"],
    );
}

#[test]
fn placement_handles_failure_through_ordinary_call_and_can_be_reentered() {
    run(
        r#"
fn make(Text before) returns Text { return concat(before, "!") }
Memory tiny = memory(1b)
new Text saved = concat("old", " value")
new Int i = 0
while i < 2 {
    place in tiny {
        saved = make(saved)
        output("unreachable")
    } on error { output("placement caught") }
    i++
}
output(saved)
new Text after = concat("after", " placement")
output(after)
"#,
        &[
            "placement caught",
            "placement caught",
            "old value",
            "after placement",
        ],
    );
}

#[test]
fn allocation_failure_in_handler_goes_to_outer_placement_not_same_handler() {
    run(
        r#"
label ErrorCode { Ok = 0 Failed = 7 }
danger fn reject() returns Text { return error Failed }
Memory tiny = memory(1b)
new Text value = "saved"
place in tiny {
    value = reject() on error {
        new Text detail = concat("handler", " allocation")
        output("unreachable")
    }
} on error { output("outer allocation caught") }
output(value)
"#,
        &["outer allocation caught", "saved"],
    );
}

#[test]
fn nested_placement_handler_runs_in_parent_allocator() {
    run(
        r#"
Memory outer = memory(4kb)
Memory tiny = memory(1b)
new Text saved = ""
place in outer {
    place in tiny {
        new Text failed = concat("too", " large")
    } on error {
        new Text recovered = concat("parent", " allocator")
        saved = recovered
    }
} on error { output("unexpected outer failure") }
outer.reset()
output(saved)
"#,
        &["parent allocator"],
    );
}

#[test]
fn handler_loop_exits_and_returns_restore_readers_placement_and_failure_state() {
    run(
        r#"
label ErrorCode { Ok = 0 Failed = 7 }
danger fn reject() returns Text { return error Failed }
fn work() returns Text {
    new Text List words = [concat("first", " item")]
    new Text value = "saved"
    iterate words as word {
        value = reject() on error {
            new Text owned = concat(word, " returned")
            return owned
        }
    }
    return "unreachable"
}
Memory tiny = memory(1b)
new Text List words = ["first", "second"]
new Int i = 0
iterate words as word {
    place in tiny {
        new Text failed = concat(word, "!")
    } on error {
        i++
        if i < 2 { continue }
        break
    }
}
output(work(), "|", i)
"#,
        &["first item returned|2"],
    );
}

#[test]
fn bounds_failure_is_not_caught_as_user_error_or_memory_failure() {
    let source = r#"
label ErrorCode { Ok = 0 Failed = 7 }
danger fn broken(Text List words) returns Text { return words[1] }
new Text List words = [concat("owned", " item")]
new Text result = "saved"
result = broken(words) on error { output("wrong handler") }
"#;
    let c = checked(&generate(source), false);
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        let output = support::execute(&exe, &workspace.0, &[], "");
        assert_eq!(output.status.code(), Some(1));
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(
            error.contains("SC-RT-351")
                && !error.contains("Unicode carrier operation failed")
                && !error.contains("unreleased"),
            "{error}"
        );
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn placement_without_handler_is_fatal_but_unwinds_caller_owners() {
    let source = r#"
label ErrorCode { Ok = 0 Failed = 7 }
danger fn work(Memory arena, Text before) returns Text {
    place in arena { return concat(before, "!") }
    return "unreachable"
}
Memory tiny = memory(1b)
new Text value = concat("caller", " owner")
value = work(tiny, value) on error { output("wrong handler") }
"#;
    let c = checked(&generate(source), false);
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        let output = support::execute(&exe, &workspace.0, &[], "");
        assert_eq!(output.status.code(), Some(1));
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(
            error.contains("memory overflow in place in block") && !error.contains("unreleased"),
            "{error}"
        );
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn danger_arguments_results_and_ownership_failures_are_caught_at_every_allocation_point() {
    let source = r#"
label ErrorCode { Ok = 0 Failed = 7 }
struct Row { Text name Text List words }
fn later() returns Row { return {name = concat("later", " name"), words = ["note"]} }
danger fn make(Text List words, Row row) returns Row {
    new Row copied = row
    copied.name = concat(copied.name, "!")
    copied.words = words
    return copied
}
new Row result = make([concat("Я", "\0中"), "tail"], later()) on error {
    output("caught allocation")
    return 0
}
output(result.name, "|", len(result.words[0]), "|", result.words[1])
"#;
    let c = generate(source).replace(
        "static void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
        "static size_t __sku_test_budget;\nstatic void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
    ).replace(
        "void *allocation = sk_alloc_bytes_in(region, bytes);",
        "if (!__sku_test_budget) { if (region) region->failed = true; return NULL; }\n--__sku_test_budget;\nvoid *allocation = sk_alloc_bytes_in(region, bytes);",
    ).replace(
        "int main(void) {",
        "int main(int argc, char **argv) {\n__sku_test_budget = argc > 1 ? (size_t)strtoull(argv[1], NULL, 10) : 0;",
    );
    let c = checked(&c, true);
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        let mut succeeded = false;
        let mut failures = 0;
        for budget in 0..64 {
            let budget = budget.to_string();
            let output = support::execute(&exe, &workspace.0, &[&budget], "");
            let text = String::from_utf8_lossy(&output.stdout);
            if text.lines().collect::<Vec<_>>() == ["later name!|3|tail"] {
                support::assert_lines(&output, &["later name!|3|tail"]);
                succeeded = true;
                break;
            }
            failures += 1;
            support::assert_lines(&output, &["caught allocation"]);
        }
        assert!(
            succeeded && failures >= 10,
            "missing allocation coverage: {failures}"
        );
    }
}

#[test]
fn allocation_failure_after_successful_call_keeps_assignment_destination() {
    run(
        r#"
label ErrorCode { Ok = 0 Failed = 7 }
fn empty(Memory arena) returns Text {
    place in arena { return "" }
}
danger fn make(Memory other) returns Text {
    place in other { return concat("foreign", " value") }
    return error Failed
}
Memory tiny = memory(1b)
Memory other = memory(4kb)
new Text target = empty(tiny)
target = make(other) on error { output("commit caught") }
output(len(target))
"#,
        &["commit caught", "0"],
    );
}

#[test]
fn explicit_error_discriminants_keep_full_i64_identity_in_internal_failure_channel() {
    for value in [7, i64::from(i32::MAX) + 1, i64::MAX] {
        let source = format!(
            r#"
label ErrorCode {{ Ok = 0 Failed = {value} }}
danger fn reject() returns Text {{ return error Failed }}
new Text target = "saved"
target = reject() on error {{ output(target) }}
"#
        );
        let expected = if value == i64::MIN {
            "INT64_MIN".into()
        } else {
            format!("((int64_t){value})")
        };
        let c = generate(&source).replace(
            "sk_mem_clear_failure(sk_mem_current()); sk_unicode_failure = (SkUnicodeFailure){0};",
            &format!("if (sk_unicode_failure.kind != SK_UNICODE_FAILURE_USER || sk_unicode_failure.code != {expected}) abort();\nsk_mem_clear_failure(sk_mem_current()); sk_unicode_failure = (SkUnicodeFailure){{0}};"),
        );
        let c = checked(&c, true);
        let Some(cc) = support::compiler() else {
            return;
        };
        for opt in ["-O0", "-O2"] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
            support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["saved"]);
        }
    }
}

#[test]
fn zero_errorcode_is_rejected_as_success_status() {
    let source = r#"
label ErrorCode { Ok = 0 Failed = 7 }
danger fn empty() returns Text {
    new Text owned = concat("unused", " owner")
    return error Ok
}
new Text target = "previous"
target = empty() on error { output("unexpected") }
output(len(target))
"#;
    let error = support::frontend(source).unwrap_err();
    assert!(
        error.contains("ErrorCode value 0 is the success status"),
        "{error}"
    );
}
