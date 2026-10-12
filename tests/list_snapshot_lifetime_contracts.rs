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
fn text_argument_outlives_replacement_inside_a_nested_edit_call() {
    run(
        r#"
fn replace_value(edit Text List words) { words[0] = "dog" }
fn forward(Text observed, edit Text List words) {
    replace_value(edit words)
    output(observed)
    output(words[0])
}
fn inspect(Text observed, edit Text List words) {
    forward(observed, edit words)
    words[0] = "ox"
    output(observed)
}
new Text List words = ["cat"]
inspect(words[0], edit words)
output(words[0])
"#,
        &["cat", "dog", "cat", "ox"],
    );
}

#[test]
fn path_argument_outlives_pop_and_replacement_of_the_last_slot() {
    run(
        r#"
fn inspect(Path observed, edit Path List paths) returns Int {
    new Path removed = ""
    removed = paths.pop() on error { return 1 }
    paths.push("other")
    output(observed)
    output(removed)
    output(paths[0])
    return 0
}
new Path List paths = ["root"]
inspect(paths[0], edit paths)
"#,
        &["root", "root", "other"],
    );
}

#[test]
fn shared_snapshot_remains_live_until_every_slot_stops_using_it() {
    run(
        r#"
new Text List words = ["cat", "dog", "ox"]
words[1] = words[0]
words[2] = words[0]
words[0] = "a"
output(words[1])
words[1] = "b"
output(words[2])
new Text removed = ""
removed = words.pop() on error { return 1 }
words[0] = "c"
output(removed)
output(words[0])
output(words[1])
"#,
        &["cat", "cat", "cat", "c", "b"],
    );
}

#[test]
fn extracted_bindings_and_returned_values_do_not_need_list_history() {
    run(
        r#"
fn keep(Text observed, edit Text List words) returns Text {
    words[0] = "changed"
    return observed
}
fn make() returns Text {
    new Text List words = ["cat"]
    new Text saved = words[0]
    new Text returned = keep(words[0], edit words)
    words = ["replacement"]
    output(saved)
    return returned
}
new Text result = make()
output(result)
"#,
        &["cat", "cat"],
    );
}

#[test]
fn independent_binding_survives_whole_list_replacement_during_a_call() {
    run(
        r#"
fn inspect(Text observed, edit Text List words) {
    words = ["dog"]
    output(observed)
    output(words[0])
}
new Text List words = ["cat"]
new Text saved = words[0]
inspect(saved, edit words)
"#,
        &["cat", "dog"],
    );
}

#[test]
fn borrowed_snapshot_survives_caught_oom_before_the_outer_call_returns() {
    fault_cases::run(&fault_cases::Case {
        name: "snapshot_borrow_across_nested_oom",
        source: r#"
label ErrorCode { Ok = 0 NoMemory = 1 }
danger fn fail(edit Text List words) {
    words[0] = "failed replacement"
    return
}
fn inspect(Text observed, edit Text List words) {
    words[0] = "dog"
    audit_alloc(0)
    fail(edit words) on error { output("caught") }
    output(observed)
    output(words[0])
    output(audit_hits())
}
new Text List words = ["cat"]
inspect(words[0], edit words)
"#,
        expected: &["caught", "cat", "dog", "1"],
        defect: None,
    });
}

#[test]
fn text_value_contract_examples_preserve_the_callers_value() {
    for document in [
        include_str!("../docs/TEXT_V1_CONTRACT_RU.md"),
        include_str!("../docs-en/TEXT_V1_CONTRACT_EN.md"),
    ] {
        let document = document.replace("\r\n", "\n");
        let mut examples = 0;
        for block in document.split("```skadi\n").skip(1) {
            let source = block.split_once("```").expect("closed code fence").0;
            run(source, &["cat", "cat!"]);
            examples += 1;
        }
        assert_eq!(examples, 1, "the contract must contain its value example");
    }
}

#[test]
fn text_parameter_currently_uses_call_scoped_storage_not_an_eager_copy() {
    let c = support::generate(
        "fn inspect(Text observed, edit Text List words) { words[0] = \"dog\"\noutput(observed) }\nnew Text List words = [\"cat\"]\ninspect(words[0], edit words)",
    );
    assert!(!c.contains(" = sk_text_owner(observed, false);"));
    assert!(!c.contains("sk_text_dup(observed)"));
    assert!(c.contains("sk_user_fn_inspect(SkTextArgument __sk_text_argument_observed"));
    assert!(c.contains(
        "sk_user_fn_inspect(sk_text_argument_guard(sk_list_text_argument(&words, 0)), &words)"
    ));
}
