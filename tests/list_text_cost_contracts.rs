#[path = "support/cost_probe.rs"]
mod cost_probe;
#[path = "support/fault_cases.rs"]
mod fault_cases;
mod support;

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
        let c = support::check_heap_allocations_at_exit(&support::generate(&source));
        for flags in [vec![], vec!["-O2"]] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
            support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
        }
    }
}

#[test]
fn same_list_replacements_and_spare_capacity_pushes_do_not_copy_payloads() {
    for ty in ["Text", "Path"] {
        for flags in [vec![], vec!["-O2"]] {
            for n in [32, 128, 512, 4096] {
                let source = format!(
                    "new {ty} List words = [\"cat\", \"dog\"]\ncost_reset()\nnew Int i = 0\nwhile i < {n} {{ words[0] = words[1]\ni = i + 1 }}\nwords.push(words[1])\ncost_end()\noutput(words[2])"
                );
                let Some(s) = cost_probe::measure(&source, "dog", &flags) else {
                    return;
                };
                assert_eq!((s[0], s[2], s[3], s[5], s[6]), (0, 0, 0, 0, 0));
            }
        }
    }
}

#[test]
fn large_text_list_construction_and_copy_have_linear_payload_budgets() {
    for flags in [vec![], vec!["-O2"]] {
        for n in [256, 1024, 4096] {
            for copy in [false, true] {
                let setup = format!(
                    "new Text List words = []\nnew Int i = 0\nwhile i < {n} {{ words.push(\"payload\")\ni = i + 1 }}"
                );
                let source = if copy {
                    format!(
                        "{setup}\ncost_reset()\nnew Text List copied = words\ncost_end()\noutput(len(copied))"
                    )
                } else {
                    format!("cost_reset()\n{setup}\ncost_end()\noutput(len(words))")
                };
                let Some(s) = cost_probe::measure(&source, &n.to_string(), &flags) else {
                    return;
                };
                assert_eq!(s[6], 0);
                assert!(s[3] <= n);
                assert!(s[4] <= 7 * n);
                assert!(s[5] <= 8 * n);
                assert!(s[0] <= n + 2);
                assert!(
                    s[1] <= 128 * n,
                    "aggregate allocation requests must be linear"
                );
            }
        }
    }
}

#[test]
fn reused_index_expressions_are_evaluated_in_order_exactly_once() {
    run(
        r#"
fn choose(edit Int calls) returns Int {
    calls = calls + 1
    return calls - 1
}
new Text List words = ["cat", "dog"]
new Int calls = 0
words[choose(edit calls)] = words[choose(edit calls)]
output(calls)
output(words[0])
"#,
        &["2", "dog"],
    );
}

#[test]
fn same_list_struct_fields_reuse_storage_without_hidden_snapshots() {
    for flags in [vec![], vec!["-O2"]] {
        let source = r#"
struct Profile { Text name }
struct Item { Profile profile Path path }
new Profile first = {name = "cat"}
new Profile second = {name = "dog"}
new Item List items = [{profile = first, path = "a"}, {profile = second, path = "b"}]
cost_reset()
items[0] = items[1]
items.push(items[1])
cost_end()
output(len(items))
"#;
        let Some(s) = cost_probe::measure(source, "3", &flags) else {
            return;
        };
        assert_eq!((s[0], s[2], s[3], s[5], s[6]), (0, 0, 0, 0, 0));
    }
}

#[test]
fn foreign_list_elements_remain_independent_after_source_destruction() {
    run(
        r#"
struct Item { Text name Path path }
new Text List words = ["old"]
new Item List items = [{name = "old", path = "old"}]
Memory pool = memory.static(4kb)
place in pool {
    new Text List source = [concat("ca", "t")]
    new Item List records = [{name = "dog", path = "root"}]
    words[0] = source[0]
    words.push(source[0])
    items[0] = records[0]
    items.push(records[0])
    source[0] = "changed"
    records[0] = {name = "changed", path = "changed"}
} on error { return 1 }
pool.reset()
output(words[0])
output(words[1])
new Item saved = items[1]
output(saved.name)
output(saved.path)
"#,
        &["cat", "cat", "dog", "root"],
    );
}

#[test]
fn same_list_reuse_survives_growth_swap_pop_and_value_copy() {
    run(
        r#"
fn duplicate(edit Text List words) { words.push(words[0]) }
new Text List words = ["cat", "dog", "a", "ox"]
new Text saved = words[0]
words[0] = words[2]
words[2] = words[3]
words[3] = words[1]
words[1] = saved
duplicate(edit words)
new Text List copied = words
words[0] = "changed"
new Text popped = ""
popped = words.pop() on error { return 1 }
words = ["replacement"]
output(popped)
output(copied[0])
output(copied[1])
output(copied[2])
output(copied[3])
output(copied[4])
"#,
        &["a", "a", "cat", "ox", "dog", "a"],
    );
}

#[test]
fn reuse_does_not_consume_heap_failure_but_foreign_copy_is_atomic() {
    fault_cases::run(&fault_cases::Case {
        name: "list_proven_reuse_then_foreign_oom",
        source: r#"
label ErrorCode { Ok = 0 NoMemory = 1 }
danger fn replace_value(edit Text List words, view Text List foreign) {
    words[0] = foreign[0]
    return
}
new Text List words = ["cat", "dog"]
new Text List foreign = ["foreign"]
audit_alloc(0)
words[0] = words[1]
words.push(words[1])
output(audit_hits())
replace_value(edit words, view foreign) on error { output("caught") }
output(audit_hits())
output(words[0])
output(words[2])
"#,
        expected: &["0", "caught", "1", "dog", "dog"],
        defect: None,
    });
}

#[test]
fn fixed_region_repeated_reuse_does_not_spend_snapshot_budget() {
    run(
        r#"
Memory pool = memory.static(256b)
place in pool {
    new Text List words = ["cat", "dog"]
    new Int i = 0
    while i < 4096 { words[0] = words[1]
        i = i + 1 }
    words.push(words[1])
    output(words[0])
    output(words[2])
} on error { output("unexpected oom") }
pool.reset()
"#,
        &["dog", "dog"],
    );
}

#[test]
fn invalid_source_index_keeps_fail_soft_empty_snapshot_behavior() {
    run(
        r#"
new Text List words = ["cat"]
words[0] = words[99]
words.push(words[-1])
output(len(words[0]))
output(len(words[1]))
"#,
        &["0", "0"],
    );
}

#[test]
fn lowering_proves_only_direct_same_list_sources() {
    let c = support::generate(
        "new Text List words = [\"a\", \"b\"]\nnew Text List other = [\"c\"]\nwords[0] = words[1]\nwords.push(words[1])\nwords[0] = other[0]\nwords.push(other[0])",
    );
    assert!(c.contains("sk_list_text_set_known(&words, __sk_index, __sk_value, true)"));
    assert!(c.contains("sk_list_text_push_known(&words, sk_list_text_get(&words, 1), true)"));
    assert!(c.contains("sk_list_text_set(&words, __sk_index, __sk_value)"));
    assert!(c.contains("sk_list_text_push(&words, sk_list_text_get(&other, 0))"));
    assert!(!c.contains("if (node->data == value)"));
}
