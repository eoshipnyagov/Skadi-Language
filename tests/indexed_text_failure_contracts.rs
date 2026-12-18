#[path = "support/fault_cases.rs"]
mod fault_cases;
mod support;

const LONG: &str = "abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz";

fn run(source: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for formatted in [false, true] {
        let source = if formatted {
            v01::formatter::format_source(source).unwrap()
        } else {
            source.to_string()
        };
        let c = support::generate(&source);
        for flags in [vec![], vec!["-O2"]] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
            support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
        }
    }
}

#[test]
fn fixed_region_can_recover_after_clear() {
    run(
        &format!(
            r#"
Memory space = memory.static(256b)
place in space {{
    new Path List words = ["cat"]
    words[0] = "{LONG}"
    output("unexpected")
}} on error {{ output("oom") }}
space.reset()
place in space {{
    new Path List words = ["cat"]
    words[0] = "ox"
    output(words[0])
}} on error {{ return 1 }}
"#
        ),
        &["oom", "ox"],
    );
}

#[test]
fn failure_while_preparing_index_or_value_does_not_mutate_the_list() {
    for fail_in_index in [false, true] {
        let failure = format!("new Text failed = concat(\"{LONG}\", \"\")");
        let index_failure = if fail_in_index { &failure } else { "" };
        let value_failure = if fail_in_index { "" } else { &failure };
        run(
            &format!(
                r#"
label ErrorCode {{ Ok = 0
    NoMemory = 1 }}
fn choose_index(edit Int visits) returns Int {{
    visits = visits + 1
    {index_failure}
    return 0
}}
fn replacement(edit Int visits) returns Text {{
    visits = visits + 1
    {value_failure}
    return "dog"
}}
danger fn replace_value(edit Text List words, edit Int visits) returns Int {{
    words[choose_index(edit visits)] = replacement(edit visits)
    return 42
}}
Memory space = memory.static(256b)
place in space {{
    new Text List words = ["cat"]
    new Int visits = 0
    new Int result = 7
    result = replace_value(edit words, edit visits) on error {{ output("caught") }}
    output(visits)
    output(result)
    output(words[0])
    words[0] = "ox"
    output(words[0])
}} on error {{ output("unexpected placement error") }}
space.reset()
"#
            ),
            &[
                "caught",
                if fail_in_index { "1" } else { "2" },
                "7",
                "cat",
                "ox",
            ],
        );
    }
}

#[test]
fn nested_edit_calls_stop_at_the_nearest_placement_boundary() {
    run(
        &format!(
            r#"
fn replace_value(edit Text List words) returns Int {{
    words[0] = "{LONG}"
    output("unexpected inner")
    return 42
}}
fn forward(edit Text List words) returns Int {{
    new Int result = replace_value(edit words)
    output("unexpected outer")
    return result
}}
Memory space = memory.static(256b)
place in space {{
    new Text List words = ["cat"]
    new Int result = forward(edit words)
    output("unexpected placement")
}} on error {{ output("oom") }}
space.reset()
place in space {{
    new Text List words = ["cat"]
    words[0] = "ox"
    output(words[0])
}} on error {{ return 1 }}
"#
        ),
        &["oom", "ox"],
    );
}

#[test]
fn explicit_danger_handler_consumes_failure_without_a_second_place_error() {
    run(
        &format!(
            r#"
label ErrorCode {{ Ok = 0
    NoMemory = 1 }}
fn plain_replace(edit Text List words) returns Int {{
    words[0] = "{LONG}"
    return 42
}}
fn forward_replace(edit Text List words) returns Int {{
    return plain_replace(edit words)
}}
danger fn replace_value(edit Text List words) returns Int {{
    return forward_replace(edit words)
}}
Memory space = memory.static(256b)
place in space {{
    new Text List words = ["cat"]
    new Int result = 7
    result = replace_value(edit words) on error {{ output("caught") }}
    output(result)
    output(words[0])
}} on error {{ output("unexpected place error") }}
space.reset()
"#
        ),
        &["caught", "7", "cat"],
    );
}

#[test]
fn nested_placement_failure_does_not_poison_an_outer_region() {
    run(
        &format!(
            r#"
Memory outer = memory.static(1kb)
Memory inner = memory.static(256b)
place in outer {{
    new Text List words = ["cat"]
    place in inner {{
        new Text List inner_words = ["cat"]
        inner_words[0] = "{LONG}"
        output("unexpected")
    }} on error {{ output("inner oom") }}
    output(words[0])
    words[0] = "ox"
    output(words[0])
}} on error {{ output("unexpected outer error") }}
outer.reset()
inner.reset()
"#
        ),
        &["inner oom", "cat", "ox"],
    );
}

#[test]
#[cfg_attr(
    target_os = "macos",
    ignore = "legacy byte backend allocation sequence differs under macOS libc; tracked preview blocker"
)]
fn injected_snapshot_failure_preserves_data_and_evaluates_arguments_once() {
    fault_cases::run(&fault_cases::Case {
        name: "indexed_snapshot_failure_atomicity",
        source: r#"
fn choose_index(edit Int count) returns Int { count = count + 1
    return 0 }
fn value(edit Int count) returns Text { count = count + 1
    return "abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz" }
label ErrorCode { Ok = 0
    NoMemory = 1 }
danger fn replace_value(edit Text List words, edit Int count) returns Int {
    words[choose_index(edit count)] = value(edit count)
    output("unexpected")
    return 42
}
fn exercise(i32 skipped) returns Int {
new Int visits = 0
Memory space = memory(256b, allow grow)
place in space {
    new Text List words = ["cat"]
    new Int result = 7
    audit_alloc(skipped)
    result = replace_value(edit words, edit visits) on error { output("oom") }
    output(visits)
    output(words[0])
    output(audit_hits())
    words[0] = "ox"
    output(words[0])
} on error { return 1 }
return 0
}
exercise(0)
exercise(1)
"#,
        expected: &["oom", "2", "cat", "1", "ox", "oom", "2", "cat", "2", "ox"],
        defect: None,
    });
}

#[test]
fn out_of_bounds_still_reports_bounds_error_not_allocation_error() {
    let Some(cc) = support::compiler() else {
        return;
    };
    for index in ["-1", "1"] {
        let c = support::generate(&format!(
            "Memory space = memory.static(256b)\nplace in space {{ new Text List words = [\"cat\"]\nwords[{index}] = \"dog\" }} on error {{ output(\"unexpected\") }}"
        ));
        for flags in [vec![], vec!["-O2"]] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
            let output = support::execute(&exe, &workspace.0, &[], "");
            assert_eq!(output.status.code(), Some(1));
            assert!(
                String::from_utf8_lossy(&output.stderr).contains("SC-RT-351"),
                "{output:?}"
            );
            assert!(output.stdout.is_empty(), "{output:?}");
        }
    }
}

#[test]
fn failure_releases_moved_parameters_and_local_regions() {
    run(
        &format!(
            r#"
fn replace_value(move Canvas frame, edit Text List words) returns Int {{
    Memory temporary = memory(1kb)
    words[0] = "{LONG}"
    output("unexpected")
    return 42
}}
Canvas frame = canvas(2, 2)
Memory space = memory.static(256b)
place in space {{
    new Text List words = ["cat"]
    new Int result = replace_value(move frame, edit words)
    output("unexpected placement")
}} on error {{ output("oom") }}
space.reset()
"#
        ),
        &["oom"],
    );
}

#[test]
fn danger_function_handles_heap_failure_without_an_active_region() {
    fault_cases::run(&fault_cases::Case {
        name: "indexed_heap_danger_failure",
        source: r#"
label ErrorCode { Ok = 0
    NoMemory = 1 }
danger fn replace_value(edit Text List words) returns Int {
    words[0] = "dog"
    output("unexpected")
    return 42
}
new Text List words = ["cat"]
new Int result = 7
audit_alloc(0)
result = replace_value(edit words) on error { output("caught") }
output(result)
output(words[0])
output(audit_hits())
words[0] = "ox"
output(words[0])
"#,
        expected: &["caught", "7", "cat", "1", "ox"],
        defect: None,
    });
}

#[test]
fn implicit_failure_recovery_respects_task_join_boundaries() {
    let Some(cc) = support::compiler() else {
        return;
    };
    for joined in [false, true] {
        let before = if joined { "wait job" } else { "" };
        let after = if joined { "" } else { "wait job" };
        let source = format!(
            r#"
fn worker() {{ sleep(1ms) }}
fn replace_value(edit Text List words) returns Int {{
    Task job = run worker()
    {before}
    words[0] = "{LONG}"
    {after}
    return 42
}}
Memory space = memory.static(256b)
place in space {{
    new Text List words = ["cat"]
    new Int result = replace_value(edit words)
    output("unexpected")
}} on error {{ output("oom") }}
space.reset()
"#
        );
        for formatted in [false, true] {
            let source = if formatted {
                v01::formatter::format_source(&source).unwrap()
            } else {
                source.clone()
            };
            let c = support::generate(&source);
            for flags in [vec![], vec!["-O2"]] {
                let workspace = support::Workspace::new();
                let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
                let output = support::execute(&exe, &workspace.0, &[], "");
                if joined {
                    support::assert_lines(&output, &["oom"]);
                } else {
                    assert!(!output.status.success(), "{output:?}");
                    assert!(
                        String::from_utf8_lossy(&output.stderr).contains("SC-RT-303"),
                        "{output:?}"
                    );
                    assert!(
                        String::from_utf8_lossy(&output.stderr).contains("unjoined task"),
                        "{output:?}"
                    );
                    assert!(output.stdout.is_empty(), "{output:?}");
                }
            }
        }
    }
}
