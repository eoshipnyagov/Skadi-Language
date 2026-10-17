#[path = "support/fault_cases.rs"]
mod fault_cases;
mod support;

fn run(source: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    let source = format!(
        "external fn live_allocations() returns i64\nexternal fn peak_allocations() returns i64\n{source}"
    );
    for formatted in [false, true] {
        let source = if formatted {
            v01::formatter::format_source(&source).unwrap()
        } else {
            source.clone()
        };
        let c = support::check_heap_allocations_at_exit(&support::generate(&source));
        let c = c.replace(
            "static size_t sk_test_allocations = 0;",
            "static size_t sk_test_allocations = 0, sk_peak_allocations = 0;",
        );
        let c = c.replace("++sk_test_allocations;", "++sk_test_allocations; if (sk_test_allocations > sk_peak_allocations) sk_peak_allocations = sk_test_allocations;");
        let c = format!(
            "{c}\nint64_t live_allocations(void) {{ return sk_test_allocations; }}\nint64_t peak_allocations(void) {{ return sk_peak_allocations; }}\n"
        );
        for flags in [vec![], vec!["-O2"]] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
            support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
        }
    }
}

#[test]
fn replacement_live_and_peak_heap_do_not_depend_on_update_count() {
    for n in [32, 4096, 65536] {
        run(
            &format!(
                "new Text List words = [\"cat\"]\nnew Int i = 0\nwhile i < {n} {{ words[0] = \"dog\"\ni = i + 1 }}\noutput(live_allocations())\noutput(peak_allocations())\noutput(words[0])"
            ),
            &["2", "3", "dog"],
        );
    }
}

#[test]
fn pop_push_releases_the_old_slot_after_independent_result_is_ready() {
    run(
        r#"
new Text List words = ["cat"]
new Text removed = ""
new Int i = 0
while i < 4096 {
    removed = words.pop() on error { return 1 }
    words.push("dog")
    i = i + 1
}
output(live_allocations())
output(peak_allocations())
output(removed)
output(words[0])
"#,
        &["3", "4", "dog", "dog"],
    );
}

#[test]
fn shared_slot_references_release_only_after_the_last_slot() {
    run(
        r#"
new Text List words = ["cat", "dog"]
words[1] = words[0]
words.push(words[0])
output(live_allocations())
words[0] = "a"
words[1] = "b"
output(words[2])
output(live_allocations())
words[2] = "c"
words[0] = words[0]
output(live_allocations())
output(peak_allocations())
"#,
        &["2", "cat", "4", "4", "5"],
    );
}

#[test]
fn retired_node_is_held_by_a_reader_not_by_list_history() {
    run(
        r#"
fn replace_value(Text before, edit Text List words) {
    new Int i = 0
    while i < 4096 { words[0] = "dog"
        i = i + 1 }
    output(before)
    output(live_allocations())
}
new Text List words = ["cat"]
replace_value(words[0], edit words)
output(live_allocations())
output(peak_allocations())
"#,
        &["cat", "3", "2", "4"],
    );
}

#[test]
fn nested_struct_snapshots_release_all_fields_on_set_and_pop() {
    run(
        r#"
struct Profile { Text name }
struct Item { Profile profile Path path }
new Profile first = {name = "cat"}
new Item List items = [{profile = first, path = "root"}]
new Int i = 0
while i < 1024 {
    items[0] = {profile = first, path = "other"}
    i = i + 1
}
new Item result = {profile = first, path = "initial"}
result = items.pop() on error { return 1 }
output(len(items))
new Profile saved = result.profile
output(saved.name)
output(result.path)
"#,
        &["0", "cat", "other"],
    );
}

#[test]
fn partial_struct_set_failure_rolls_back_prepared_snapshot_ownership() {
    fault_cases::run(&fault_cases::Case {
        name: "reclaim_partial_struct_set",
        source: r#"
label ErrorCode { Ok = 0 NoMemory = 1 }
struct Item { Text a Path b }
danger fn replace_value(edit Item List items) {
    items[0] = {a = "new", b = "different"}
    return
}
new Item List items = [{a = "cat", b = "root"}]
audit_alloc(1)
replace_value(edit items) on error { output("caught") }
new Item saved = items[0]
output(saved.a)
output(saved.b)
output(audit_hits())
"#,
        expected: &["caught", "cat", "root", "1"],
        defect: None,
    });
}

#[test]
fn partial_struct_push_failure_does_not_append_or_retain_prepared_fields() {
    fault_cases::run(&fault_cases::Case {
        name: "reclaim_partial_struct_push",
        source: r#"
label ErrorCode { Ok = 0 NoMemory = 1 }
struct Item { Text a Path b }
danger fn append(edit Item List items) {
    items.push({a = "new", b = "different"})
    return
}
new Item List items = [{a = "cat", b = "root"}]
audit_alloc(1)
append(edit items) on error { output("caught") }
output(len(items))
new Item saved = items[0]
output(saved.a)
output(saved.b)
output(audit_hits())
"#,
        expected: &["caught", "1", "cat", "root", "1"],
        defect: None,
    });
}

#[test]
fn region_snapshot_layout_and_reuse_budget_remain_unchanged() {
    run(
        r#"
Memory pool = memory.static(256b)
place in pool {
    new Text List words = ["cat", "dog"]
    new Int i = 0
    while i < 4096 { words[0] = words[1]
        i = i + 1 }
    words.push(words[1])
    output(words[2])
} on error { return 1 }
pool.reset()
"#,
        &["dog"],
    );
}
