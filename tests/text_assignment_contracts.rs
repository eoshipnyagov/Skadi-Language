#[path = "support/fault_cases.rs"]
mod fault_cases;
mod support;

fn run(source: &str, expected: &[&str], concurrent: bool) {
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
        let c = if concurrent {
            c
        } else {
            support::check_heap_allocations_at_exit(&c)
        };
        for flags in [vec![], vec!["-O2"]] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
            support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
        }
    }
}

#[test]
fn literal_and_owned_replacements_do_not_leak_or_probe_literals() {
    run(
        r#"
new Text value = "initial"
new Int i = 0
while i < 100 {
    value = concat("hel", "lo")
    value = "literal"
    value = slice("world", 0, 5)
    i = i + 1
}
output(value)
"#,
        &["world"],
        false,
    );
}

#[test]
fn self_rhs_and_independent_aliases_survive_replacement() {
    run(
        r#"
new Text value = concat("hel", "lo")
new Text alias = value
value = concat(value, "!")
value = slice(value, 1, 6)
value = value
output(value)
output(alias)
alias = value
value = "changed"
output(alias)
"#,
        &["ello!", "hello", "ello!"],
        false,
    );
}

#[test]
fn outer_binding_snapshots_inner_values_and_list_elements() {
    run(
        r#"
new Text saved = ""
while true {
    new Text text = concat("hel", "lo")
    saved = text
    break
}
output(saved)
if true {
    new Text List words = ["world"]
    saved = words[0]
}
output(saved)
"#,
        &["hello", "world"],
        false,
    );
}

#[test]
fn value_parameters_own_only_their_replacements_and_returns() {
    run(
        r#"
fn unchanged(Text value) returns Text { return value }
fn changed(Text value) returns Text {
    value = concat(value, "!")
    return value
}
fn literal(Text value) returns Text {
    value = concat(value, "!")
    value = "literal"
    return value
}
new Text original = concat("hel", "lo")
new Text a = unchanged(original)
new Text b = changed(original)
new Text c = literal(original)
output(original)
output(a)
output(b)
output(c)
"#,
        &["hello", "hello", "hello!", "literal"],
        false,
    );
}

#[test]
fn edit_forwarding_and_methods_update_the_callers_owner() {
    run(
        r#"
fn append(edit Text value) { value = concat(value, "!") }
fn forward(edit Text value) { append(edit value) }
struct Service {
    Int marker
    fn replace(edit Text value) { value = "reset"
        forward(edit value) }
}
new Service service = {marker = 0}
new Text text = "hello"
forward(edit text)
output(text)
service.replace(edit text)
output(text)
"#,
        &["hello!", "reset!"],
        false,
    );
}

#[test]
fn iteration_binding_cleanup_is_independent_of_the_shadowed_owner() {
    run(
        r#"
new Text text = concat("out", "er")
new Text List words = ["inner"]
iterate words as text {
    text = concat(text, "!")
    output(text)
    continue
}
text = "done"
output(text)
"#,
        &["inner!", "done"],
        false,
    );
}

#[test]
fn assignments_preserve_destination_allocator_not_scratch_provenance() {
    run(
        r#"
new Text saved = ""
Memory scratch = memory(32b, allow grow)
place in scratch {
    new Text temporary = concat("hel", "lo")
    saved = temporary
    saved = concat(saved, "!")
} on error { return 1 }
scratch.clear()
output(saved)
"#,
        &["hello!"],
        false,
    );
}

#[test]
fn popped_text_is_an_independent_value_and_failure_keeps_the_old_one() {
    run(
        r#"
new Text saved = concat("o", "ld")
if true {
    new Text List words = ["hello"]
    saved = words.pop() on error { return 1 }
    saved = words.pop() on error { output("empty") }
    output(saved)
}
output(saved)
"#,
        &["empty", "hello", "hello"],
        false,
    );
}

#[test]
fn danger_success_commits_owned_result_and_error_preserves_old_value() {
    run(
        r#"
label ErrorCode { Ok = 0 Failed = 1 }
danger fn make(Bool fail) returns Text {
    new Text temporary = concat("hel", "lo")
    if fail { return error Failed }
    return temporary
}
new Text saved = concat("o", "ld")
saved = make(true) on error { output("failed") }
output(saved)
saved = make(false) on error { return 1 }
output(saved)
saved = "done"
"#,
        &["failed", "old", "hello"],
        false,
    );
}

#[test]
fn task_wait_and_timed_wait_replace_existing_owned_text() {
    run(
        r#"
fn make() returns Text { return "hello" }
new Text saved = concat("o", "ld")
Task(Text) first = run make()
saved = wait first
output(saved)
Task(Text) second = run make()
saved = wait second for 1s on error { wait second
    return 1 }
output(saved)
saved = "done"
"#,
        &["hello", "hello"],
        true,
    );
}

#[test]
fn path_replacement_and_edit_share_the_text_ownership_contract() {
    run(
        r#"
fn replace_value(edit Path value) { value = fs.join("root", "file") }
new Path saved = "initial"
replace_value(edit saved)
new Path copy = saved
saved = "other"
output(len(copy) > 4)
output(saved)
"#,
        &["true", "other"],
        false,
    );
}

#[test]
fn heap_copy_failure_is_atomic_inside_a_danger_edit() {
    fault_cases::run(&fault_cases::Case {
        name: "text assignment copy failure",
        source: r#"
label ErrorCode { Ok = 0 Failed = 1 }
danger fn replace_value(edit Text value, Text source) { value = source
    return }
new Text value = concat("o", "ld")
new Text source = concat("n", "ew")
audit_alloc(0)
replace_value(edit value, source) on error { output("failed") }
output(value)
output(source)
output(audit_hits())
"#,
        expected: &["failed", "old", "new", "1"],
        defect: None,
    });
}

#[test]
fn view_return_is_a_snapshot_not_a_transfer_from_the_caller() {
    run(
        r#"
fn copy(view Text value) returns Text { return value }
new Text original = concat("hel", "lo")
new Text saved = ""
saved = copy(view original)
original = "changed"
output(saved)
"#,
        &["hello"],
        false,
    );
}

#[test]
fn file_read_all_through_edit_replaces_owned_text() {
    run(
        r#"
fn load(edit Text value, edit File file) {
    value = file.read_all() on error { return 0 }
}
write("data.txt", "hello")
new File file = fs.open("data.txt", FileMode.Read) on error { return 1 }
new Text saved = concat("o", "ld")
load(edit saved, edit file)
output(saved)
file.close() on error { return 1 }
"#,
        &["hello"],
        false,
    );
}

#[test]
fn region_factory_assignment_snapshots_into_the_existing_heap_binding() {
    run(
        r#"
fn make(Memory arena) returns Text {
    place in arena {
        new Text text = concat("hel", "lo")
        return text
    }
}
Memory arena = memory(32b, allow grow)
new Text saved = "old"
saved = make(arena)
arena.clear()
output(saved)
"#,
        &["hello"],
        false,
    );
}

#[test]
fn copied_declaration_outlives_the_source_region() {
    run(
        r#"
fn make(Memory arena) returns Text {
    place in arena { new Text text = concat("hel", "lo")
        return text }
}
Memory arena = memory(32b, allow grow)
new Text original = make(arena)
new Text copy = original
arena.clear()
output(copy)
"#,
        &["hello"],
        false,
    );
}

#[test]
fn assigned_factory_result_retains_destination_region_dependency() {
    let error = support::frontend(
        r#"
fn make(Memory arena) returns Text {
    place in arena {
        new Text saved = ""
        saved = concat("hel", "lo")
        return saved
    }
}
Memory arena = memory(32b, allow grow)
new Text value = make(arena)
arena.clear()
output(value)
"#,
    )
    .unwrap_err();
    assert!(error.contains("SC-SEM-"), "{error}");
    assert!(error.contains("clear"), "{error}");
}

#[test]
fn bounded_region_assignment_failure_keeps_the_existing_value() {
    run(
        r#"
label ErrorCode { Ok = 0 Failed = 1 }
danger fn replace_value(edit Text value, Text source) { value = source
    return }
Memory arena = memory.static(64b)
place in arena {
    new Text value = "old"
    new Text source = "abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz"
    replace_value(edit value, source) on error { output("failed") }
    output(value)
    value = "literal"
    output(value)
} on error { return 1 }
arena.clear()
"#,
        &["failed", "old", "literal"],
        false,
    );
}

#[test]
fn lowering_uses_owner_metadata_and_commit_before_cleanup() {
    let c = support::generate(
        r#"
fn change(edit Text value) { value = "literal" }
new Text value = concat("hel", "lo")
change(edit value)
"#,
    );
    assert!(c.contains("SkTextOwner *__sk_text_owner_value"));
    assert!(c.contains("sk_text_assign(value, __sk_text_owner_value"));
    assert!(c.contains("sk_text_drop(&__sk_text_owner_"));
    let runtime = &c[c.find("static int sk_text_assign").unwrap()..];
    assert!(
        runtime
            .find("if (managed && !replacement) return 1;")
            .unwrap()
            < runtime.find("sk_text_drop(owner);").unwrap()
    );
}

#[test]
fn channel_receive_commits_snapshots_and_timeout_preserves_the_old_value() {
    run(
        r#"
Channel(Text) messages = channel(1)
new Text saved = concat("o", "ld")
messages.send("hello") on error { return 1 }
saved = messages.receive() on error { return 1 }
output(saved)
saved = messages.receive_for(1ms) on error { output(timed_out) }
output(saved)
messages.send("world") on error { return 1 }
saved = messages.receive_for(1s) on error { return 1 }
output(saved)
messages.close() on error { return 1 }
"#,
        &["hello", "true", "hello", "world"],
        false,
    );
}

#[test]
fn file_read_failure_preserves_the_existing_text_owner() {
    fault_cases::run(&fault_cases::Case {
        name: "file read assignment failure",
        source: r#"
new File file = fs.open("data.txt", FileMode.Read) on error { return 1 }
new Text value = concat("o", "ld")
audit_alloc(0)
value = file.read_all() on error { output("failed") }
output(value)
output(audit_hits())
file.close() on error { return 1 }
"#,
        expected: &["failed", "old", "1"],
        defect: None,
    });
}

#[test]
fn returning_a_reassigned_edit_parameter_still_snapshots_for_the_caller() {
    run(
        r#"
fn make(Memory arena) returns Text {
    place in arena { new Text text = concat("hel", "lo")
        return text }
}
fn change(edit Text value) returns Text {
    value = "changed"
    return value
}
Memory arena = memory(32b, allow grow)
new Text original = make(arena)
new Text saved = change(edit original)
arena.clear()
output(saved)
"#,
        &["changed"],
        false,
    );
}

#[test]
fn failed_cross_allocator_adoption_releases_the_incoming_heap_result() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let mut c = support::generate(
        "external fn probe() returns Bool\nnew Text value = \"old\"\noutput(probe())",
    );
    c.push_str(
        r#"
bool probe(void) {
    SkMemoryRegion arena = {0};
    if (!sk_mem_region_init(&arena, 1, false, false)) return false;
    const char *value = "old";
    SkTextOwner owner = sk_text_owner(value, false);
    owner.region = &arena;
    const char *incoming = sk_text_dup("new");
    bool correct = sk_text_assign(&value, &owner, incoming, true, false) == 1
        && strcmp(value, "old") == 0 && !owner.allocation && !owner.heap;
    sk_text_drop(&owner);
    sk_mem_region_destroy(&arena);
    return correct;
}
"#,
    );
    let c = support::check_heap_allocations_at_exit(&c);
    for flags in [vec![], vec!["-O2"]] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["true"]);
    }
}

#[test]
fn pop_snapshot_failure_preserves_both_source_and_destination() {
    fault_cases::run(&fault_cases::Case {
        name: "text pop snapshot failure",
        source: r#"
new Text value = concat("o", "ld")
new Text List words = ["new"]
audit_alloc(0)
value = words.pop() on error { output("failed") }
output(value)
output(len(words))
output(words[0])
output(audit_hits())
value = words.pop() on error { return 1 }
output(value)
output(len(words))
"#,
        expected: &["failed", "old", "1", "new", "1", "new", "0"],
        defect: None,
    });
}
