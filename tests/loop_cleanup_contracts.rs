#[path = "support/fault_cases.rs"]
mod fault_cases;
mod support;

fn run(source: &str, expected: &[&str]) {
    run_with_observer(source, expected, true);
}

fn run_with_observer(source: &str, expected: &[&str], count_allocations: bool) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for formatted in [false, true] {
        let source = if formatted {
            v01::formatter::format_source(source).unwrap()
        } else {
            source.to_string()
        };
        let mut c = support::generate(&source);
        c.push_str("\nbool region_active(void) { return sk_mem_current() != NULL; }\n");
        for observed in [false, true] {
            if observed && !count_allocations {
                continue;
            }
            let c = if observed {
                support::check_heap_allocations_at_exit(&c)
            } else {
                c.clone()
            };
            for flags in [vec![], vec!["-O2"]] {
                let workspace = support::Workspace::new();
                let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
                support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
            }
        }
    }
}

#[test]
fn while_exit_releases_nested_text_and_path_but_preserves_outer_owner() {
    run(
        r#"
fn exercise() returns Int {
    new Int i = 0
    while i < 100 {
        i = i + 1
        new Text text = concat("hel", "lo")
        if i mod 2 == 0 {
            new Path path = fs.join("", "file")
            continue
        }
        if i == 99 { break }
    }
    return i
}
new Text outer = concat("ke", "ep")
output(exercise())
output(exercise())
output(outer)
"#,
        &["99", "99", "keep"],
    );
}

#[test]
fn iterate_and_infinite_loop_unwind_only_their_own_scopes() {
    run(
        r#"
new Int List values = [1, 2, 3]
iterate values as value {
    new Text outer = concat("hel", "lo")
    loop { new Text inner = concat("in", "ner")
        break }
    output(outer)
    when value {
        is 1, 2 { new Text branch = concat("bra", "nch")
            continue }
        else { new Text branch = concat("bra", "nch")
            break }
    }
}
output(len(values))
"#,
        &["hello", "hello", "hello", "3"],
    );
}

#[test]
fn loops_inside_place_preserve_the_enclosing_active_region() {
    run(
        r#"
external fn region_active() returns Bool
Memory scratch = memory(4kb)
place in scratch {
    new Int i = 0
    while i < 3 {
        i = i + 1
        new Text text = concat("hel", "lo")
        if i < 3 { continue }
        break
    }
    output(region_active())
    loop { new Text text = concat("hel", "lo")
        break }
    output(region_active())
    new Int List values = [1, 2]
    iterate values as value { new Text text = concat("hel", "lo")
        if value == 1 { continue }
        break }
    output(region_active())
}
output(region_active())
"#,
        &["true", "true", "true", "false"],
    );
}

#[test]
fn loop_exit_crosses_all_nested_place_scopes_and_restores_heap() {
    run(
        r#"
external fn region_active() returns Bool
Memory first = memory(4kb)
Memory second = memory(4kb)
new Text outer = concat("ke", "ep")
new Int i = 0
while i < 3 {
    output(region_active())
    i = i + 1
    new Text heap = concat("hel", "lo")
    place in first {
        new Text text = concat("fi", "rst")
        place in second {
            new Text nested = concat("sec", "ond")
            if i < 3 { continue }
            break
        }
    }
}
output(region_active())
output(outer)
"#,
        &["false", "false", "false", "false", "keep"],
    );
}

#[test]
fn loop_local_regions_are_destroyed_after_leaving_place() {
    run(
        r#"
external fn region_active() returns Bool
new Int i = 0
while i < 4 {
    i = i + 1
    Memory local_arena = memory(4kb)
    place in local_arena {
        new Text text = concat("hel", "lo")
        if i < 4 { continue }
        break
    }
}
output(region_active())
"#,
        &["false"],
    );
}

#[test]
fn fallible_call_handler_exit_cleans_initialized_bindings() {
    run(
        r#"
new Int i = 0
while i < 3 {
    i = i + 1
    new Text text = concat("hel", "lo")
    new File writer = fs.open("written.txt", FileMode.Write) on error { return 1 }
    new Text unchanged = "unchanged"
    unchanged = writer.read_all() on error {
        new Text detail = concat("not", " found")
        if i < 3 { continue }
        break
    }
}
output(i)
"#,
        &["3"],
    );
}

#[test]
fn loop_exit_releases_local_resources_but_preserves_outer_channel() {
    fault_cases::run(&fault_cases::Case {
        name: "loop_owner_cleanup",
        source: r#"
Channel(Int) messages = channel(1)
new Int i = 0
while i < 3 {
    i = i + 1
    new File writer = fs.open("written.txt", FileMode.Write) on error { return 1 }
    writer.write("hello") on error { return 2 }
    new Canvas frame = canvas(2, 2)
    messages.send(i)
    new Int received = messages.receive()
    if received != i { return 3 }
    Memory scratch = memory(4kb)
    place in scratch {
        new Text text = concat("hel", "lo")
        if i < 3 { continue }
        break
    }
}
output(i)
messages.send(42)
output(messages.receive())
output(audit_hits())
"#,
        expected: &["3", "42", "0"],
        defect: None,
    });
}

#[test]
fn inferred_text_bindings_use_the_same_cleanup_on_all_loop_paths() {
    run(
        r#"
new Int i = 0
while i < 4 {
    i = i + 1
    new text = concat("hel", "lo")
    if i == 2 { continue }
    if i == 4 { break }
    output(text)
}
"#,
        &["hello", "hello"],
    );
}

#[test]
fn worker_loop_cleanup_preserves_thread_local_regions() {
    // The test's legacy allocation counter is global, so use native sanitizer accounting here.
    run_with_observer(
        r#"
fn worker() returns Int {
    Memory scratch = memory(4kb)
    new Int i = 0
    while i < 20 {
        scratch.reset()
        i = i + 1
        new Text heap = concat("hel", "lo")
        place in scratch {
            new Text region = concat("hel", "lo")
            if i < 20 { continue }
            break
        }
    }
    return i
}
Task(Int) first = run worker()
Task(Int) second = run worker()
Task(Int) third = run worker()
output(wait first)
output(wait second)
output(wait third)
"#,
        &["20", "20", "20"],
        false,
    );
}

#[test]
fn existing_loop_lifecycle_restrictions_remain_explicit() {
    let error = support::frontend(
        "while true { Channel(Int) values = channel(1)\nbreak }",
    )
    .unwrap_err();
    assert!(error.contains("SC-SEM-080"), "{error}");
    // Handler loop control is allowed since LG-ERG-013; owning targets are
    // covered by fallible_handler_loop_control.
    support::frontend(
        "while true { new File file = fs.open(\"missing.txt\", FileMode.Read) on error { break } }",
    )
    .expect("handler break is allowed");
}
