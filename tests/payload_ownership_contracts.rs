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
            support::assert_lines(
                &support::execute(&exe, &workspace.0, &["one"], ""),
                expected,
            );
        }
    }
}

#[test]
fn struct_copies_fields_and_replacements_are_independent() {
    run(
        r#"
struct Item { Text name Int count }
new Item first = {name = concat("hel", "lo"), count = 1}
new Item second = first
first.name = concat(first.name, "!")
second.name = "other"
output(first.name)
output(second.name)
second = first
first.name = "changed"
output(second.name)
output(second.count)
"#,
        &["hello!", "other", "hello!", "1"],
        false,
    );
}

#[test]
fn struct_value_parameters_and_edit_methods_preserve_ownership() {
    run(
        r#"
struct Item {
    Text name
    fn rename(Text name) { my.name = name }
    fn value() returns Text { return my.name }
}
fn change(Item item) returns Item { item.name = concat(item.name, "!")
    return item }
fn replace_value(edit Item item) { item.name = "edited" }
new Item first = {name = "hello"}
new Item second = change(first)
first.rename("changed")
output(second.name)
replace_value(edit second)
new Text saved = second.value()
second.name = "later"
output(saved)
"#,
        &["hello!", "edited"],
        false,
    );
}

#[test]
fn nested_text_fields_are_snapshotted_by_outer_owners() {
    run(
        r#"
struct Profile { Text name }
struct Item { Profile profile Path path }
fn make() returns Item {
    new Profile profile = {name = concat("hel", "lo")}
    new Item item = {profile = profile, path = "root"}
    return item
}
new Item first = make()
new Item second = first
new Profile saved = second.profile
first.path = "other"
output(saved.name)
output(second.path)
"#,
        &["hello", "root"],
        false,
    );
}

#[test]
fn temporary_arguments_and_discarded_results_release_their_payloads() {
    run(
        r#"
struct Item { Text name }
fn make() returns Item { return {name = concat("hel", "lo")} }
fn measure(Item item, Text suffix) returns Int { return len(item.name) + len(suffix) }
fn words() returns Text List { return [concat("a", "b"), "c"] }
output(measure(make(), concat("!", "!")))
make()
words()
output(len(words()))
output(len(concat(slice(concat("hel", "lo"), 0, 4), "!")))
output(len(args()))
"#,
        &["7", "2", "5", "1"],
        false,
    );
}

#[test]
fn loop_conditions_and_short_circuit_temporaries_are_bounded() {
    run(
        r#"
fn test(edit Int calls) returns Bool { calls = calls + 1
    return contains(concat("hel", "lo"), "hello") }
new Int calls = 0
new Int i = 0
while i < 100 and test(edit calls) { i = i + 1 }
output(calls)
if true or test(edit calls) { output(calls) }
if false and test(edit calls) { output("bad") }
iterate args() as word { output(word) }
"#,
        &["100", "100", "one"],
        false,
    );
}

#[test]
fn channel_owns_struct_messages_after_worker_exit() {
    run(
        r#"
struct Item { Text name }
fn deliver(Channel(Item) items) {
    new Item item = {name = concat("hel", "lo")}
    items.send(item)
    item.name = "changed"
}
Channel(Item) items = channel(1)
Task task = run deliver(items)
wait task
new Item result = items.receive()
output(result.name)
items.close()
"#,
        &["hello"],
        true,
    );
}

#[test]
fn channel_owns_text_and_drops_abandoned_and_refused_messages() {
    run(
        r#"
Channel(Text) items = channel(1)
new Text text = concat("hel", "lo")
items.send(text)
text = "changed"
output(items.try_send(concat("ref", "used")))
new Text received = items.receive()
output(received)
items.send(concat("aband", "oned"))
items.close()
items.send(concat("clos", "ed")) on error { output("closed") }
"#,
        &["false", "hello", "closed"],
        false,
    );
}

#[test]
fn task_struct_results_transfer_to_the_joining_scope() {
    run(
        r#"
struct Item { Text name }
fn make() returns Item { return {name = concat("hel", "lo")} }
Task(Item) task = run make()
new Item item = wait task
output(item.name)
"#,
        &["hello"],
        true,
    );
}

#[test]
fn struct_assignment_copy_failure_is_atomic_and_cleans_partial_snapshots() {
    fault_cases::run(&fault_cases::Case {
        name: "struct assignment allocation failure",
        source: r#"
label ErrorCode { Ok = 0 Failed = 1 }
struct Item { Text first Text second }
danger fn replace_value(edit Item target, view Item source) { target = source
    return }
new Item target = {first = "old", second = "keep"}
new Item source = {first = "new", second = "value"}
audit_alloc(1)
replace_value(edit target, view source) on error { output("failed") }
output(target.first)
output(target.second)
output(source.first)
output(audit_hits())
"#,
        expected: &["failed", "old", "keep", "new", "1"],
        defect: None,
    });
}

#[test]
fn region_snapshots_and_heap_destinations_do_not_share_lifetimes() {
    run(
        r#"
struct Item { Text name }
fn make(Memory arena) returns Item {
    place in arena { new Item item = {name = "hello"}
        return item }
}
Memory arena = memory(32b, allow grow)
new Item original = make(arena)
new Item copied = original
new Item saved = {name = ""}
place in arena { saved.name = original.name }
arena.reset()
output(copied.name)
output(saved.name)
"#,
        &["hello", "hello"],
        false,
    );
}

#[test]
fn struct_pop_and_iteration_create_independent_owners() {
    run(
        r#"
struct Item { Text name }
new Item List items = [{name = "hello"}, {name = "world"}]
iterate items as item { item.name = concat(item.name, "!")
    output(item.name)
    continue }
new Item saved = {name = "old"}
saved = items.pop() on error { return 1 }
output(saved.name)
new Item first = items[0]
output(first.name)
"#,
        &["hello!", "world!", "world", "hello"],
        false,
    );
}

#[test]
fn struct_fallible_task_and_channel_assignments_release_old_payloads() {
    run(
        r#"
label ErrorCode { Ok = 0 Failed = 1 }
struct Item { Text name }
danger fn prepare(Bool fail) returns Item {
    if fail { return error Failed }
    return {name = "prepared"}
}
fn make() returns Item { return {name = "task"} }
new Item saved = {name = "old"}
saved = prepare(true) on error { output("failed") }
output(saved.name)
saved = prepare(false) on error { return 1 }
output(saved.name)
Task(Item) task = run make()
saved = wait task for 1s on error { wait task
    return 1 }
output(saved.name)
Channel(Item) items = channel(1)
items.send(saved)
saved = items.receive() on error { return 1 }
output(saved.name)
saved = items.receive_for(1ms) on error { output(timed_out) }
output(saved.name)
items.close()
"#,
        &["failed", "old", "prepared", "task", "task", "true", "task"],
        true,
    );
}

#[test]
fn nested_struct_field_replacement_and_text_equality_use_values() {
    run(
        r#"
struct Profile { Text name }
struct Item { Profile profile Text name }
new Profile profile = {name = "hello"}
new Item first = {profile = profile, name = "hello"}
new Item second = first
output(first.name == second.name)
first.profile = {name = "changed"}
new Profile original = second.profile
new Profile changed = first.profile
output(original.name)
output(changed.name)
"#,
        &["true", "hello", "changed"],
        false,
    );
}

#[test]
fn five_workers_send_independent_payloads_and_discard_partial_queue_backlogs() {
    run(
        r#"
struct Item { Text name }
fn deliver(Channel(Item) items) {
    new Int i = 0
    while i < 20 { new Item item = {name = concat("hel", "lo")}
        items.send(item)
        i = i + 1 }
}
Channel(Item) items = channel(3)
Task a = run deliver(items)
Task b = run deliver(items)
Task c = run deliver(items)
Task d = run deliver(items)
Task e = run deliver(items)
new Int i = 0
new Bool correct = true
while i < 100 { new Item item = items.receive()
    if item.name != "hello" { correct = false }
    i = i + 1 }
wait a
wait b
wait c
wait d
wait e
output(i)
output(correct)
new Item abandoned = {name = "abandoned"}
items.send(abandoned)
items.close()
"#,
        &["100", "true"],
        true,
    );
}

#[test]
fn placement_failure_unwinds_heap_temporaries_and_owned_message_bindings() {
    run(
        r#"
Channel(Text) items = channel(1)
items.send("heap message")
Memory tiny = memory.static(1b)
place in tiny {
    new Text saved = items.receive()
    output(concat("too", "large"))
} on error { output("handled") }
items.close()
"#,
        &["", "handled"],
        false,
    );
}

#[test]
fn task_arguments_are_snapshotted_before_start_and_discarded_results_are_freed() {
    run(
        r#"
struct Item { Text name }
fn count(Text text, Item item) returns Int {
    sleep(1ms)
    return len(text) + len(item.name)
}
fn make() returns Item { return {name = concat("hel", "lo")} }
fn text() returns Text { return concat("hel", "lo") }
new Text original = concat("hel", "lo")
new Item item = {name = original}
Task(Int) first = run count(original, item)
original = "changed"
item.name = "changed"
new Int count = wait first
output(count)
Task(Item) second = run make()
wait second
Task(Text) third = run text()
wait third for 1s on error { wait third }
"#,
        &["10"],
        true,
    );
}

#[test]
fn channel_snapshot_oom_does_not_enqueue_or_damage_the_source() {
    fault_cases::run(&fault_cases::Case {
        name: "channel snapshot allocation failure",
        source: r#"
Channel(Text) messages = channel(1)
new Text source = concat("hel", "lo")
audit_alloc(0)
messages.send(source) on error { output("failed") }
output(source)
output(audit_hits())
messages.send(source)
new Text result = messages.receive()
output(result)
messages.close()
"#,
        expected: &["failed", "hello", "1", "hello"],
        defect: None,
    });
}

#[test]
fn indexing_owned_text_and_temporary_lists_preserves_payloads() {
    run(
        r#"
fn words() returns Text List { return ["hello"] }
fn values() returns u64 List { return [18446744073709551615] }
new Text text = concat("hel", "lo")
output(text[0])
output(concat("wo", "rld")[0])
new Text saved = words()[0]
output(saved)
output(words()[0])
output(values()[0])
"#,
        &["h", "w", "hello", "hello", "18446744073709551615"],
        false,
    );
}

#[test]
fn returned_view_struct_is_a_snapshot_in_the_callers_allocator() {
    run(
        r#"
struct Item { Text name }
fn make(Memory arena) returns Item {
    place in arena { return {name = "hello"} }
}

fn copy(view Item item) returns Item { return item }
Memory arena = memory(32b, allow grow)
new Item original = make(arena)
new Item saved = copy(view original)
arena.reset()
output(saved.name)
"#,
        &["hello"],
        false,
    );
}

#[test]
fn allocating_channel_payloads_are_not_interrupt_safe_or_static_embedded() {
    let error = support::frontend(
        r#"
Channel(Text) messages = channel(1)
new Text value = "hello"
Interrupt timer = interrupts.periodic(1ms)
on interrupt timer { messages.try_send(value) }
"#,
    )
    .unwrap_err();
    assert!(error.contains("interrupt-safe"), "{error}");
    let program =
        support::frontend("Channel(Text) messages = channel(1)\nmessages.close()\n").unwrap();
    let error = v01::codegen::ensure_codegen_supported_with_options(
        &program,
        v01::codegen::CodegenOptions {
            target: v01::codegen::CTarget::EspIdf,
            embedded: v01::codegen::EmbeddedCodegenOptions {
                allocation: v01::codegen::RuntimeAllocation::Static,
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .unwrap_err();
    assert!(
        error.contains("SC-CG-303") && error.contains("fixed-size payload"),
        "{error}"
    );
}

#[test]
fn failed_temporary_queries_reach_the_placement_handler_without_null_reads() {
    run(
        r#"
Memory tiny = memory.static(1b)
place in tiny {
    new Bool result = contains(concat("too", "large"), "large")
    output("unreachable")
} on error { output("contains handled") }
tiny.reset()
place in tiny {
    new Int result = len(concat("too", "large"))
    output("unreachable")
} on error { output("len handled") }
"#,
        &["contains handled", "len handled"],
        false,
    );
}
