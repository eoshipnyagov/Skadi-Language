mod support;

fn run(source: &str, expected: &[&str]) {
    run_with_tail(source, expected, "");
}

fn run_with_tail(source: &str, expected: &[&str], tail: &str) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for formatted in [false, true] {
        let source = if formatted {
            v01::formatter::format_source(source).unwrap()
        } else {
            source.to_string()
        };
        let c = support::check_heap_allocations_at_exit(&format!(
            "{}\n{tail}",
            support::generate(&source)
        ));
        for flags in [vec![], vec!["-O2"]] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
            support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
        }
    }
}

#[test]
fn copied_bindings_and_growth_are_independent() {
    run(
        r#"
new Int List original = [1, 2]
new Int List copied = original
copied[0] = 42
new Int i = 0
while i < 20 { copied.push(i)
    i = i + 1 }
output(original[0])
output(len(original))
output(copied[0])
output(len(copied))
"#,
        &["1", "2", "42", "22"],
    );
}

#[test]
fn assignment_replaces_old_storage_and_preserves_self_assignment() {
    run(
        r#"
new Int List first = [1, 2]
new Int List second = [99]
second = first
second[0] = 42
second = second
output(first[0])
output(second[0])
second = [7, 8]
output(second[1])
second = []
output(len(second))
"#,
        &["1", "42", "8", "0"],
    );
}

#[test]
fn value_parameters_copy_and_borrows_access_original() {
    run(
        r#"
fn change(Int List values) {
    values[0] = 42
    values.push(99)
    output(len(values))
}
fn inspect(view Int List values) returns Int { return values[0] }
fn change_original(edit Int List values) { values[0] = 7 }
new Int List values = [1, 2]
change(values)
output(inspect(view values))
output(len(values))
change_original(edit values)
output(values[0])
"#,
        &["3", "1", "2", "7"],
    );
}

#[test]
fn return_and_fresh_arguments_transfer_their_sole_owner() {
    run(
        r#"
fn make(edit Int calls) returns Int List {
    calls = calls + 1
    return [1, 2]
}
fn count(Int List values) returns Int { return len(values) }
fn forward(Int List values) returns Int List {
    values[0] = 42
    return values
}
new Int calls = 0
new Int List original = make(edit calls)
new Int List copy = forward(original)
output(original[0])
output(copy[0])
output(count(make(edit calls)))
output(count([7, 8, 9]))
output(count([]))
output(calls)
"#,
        &["1", "42", "2", "3", "0", "2"],
    );
}

#[test]
fn text_and_path_payloads_are_independent_snapshots() {
    run(
        r#"
fn change(Text List words) {
    words[0] = "changed"
    output(words[0])
}
fn make() returns Text List {
    new Text value = concat("hel", "lo")
    return [value, "world"]
}
new Text List words = make()
new Text List copied = words
change(copied)
copied[0] = "other"
output(words[0])
output(copied[0])
new Path List paths = ["first", "second"]
new Path List copied_paths = paths
copied_paths[0] = "changed"
output(paths[0])
output(copied_paths[0])
"#,
        &["changed", "hello", "other", "first", "changed"],
    );
}

#[test]
fn struct_lists_snapshot_nested_text_fields() {
    run(
        r#"
struct Profile { Text name }
struct Item { Profile profile Path path Int value }
fn make() returns Item List {
    new Text name = concat("hel", "lo")
    new Profile profile = {name = name}
    new Item item = {profile = profile, path = "file", value = 1}
    new Item List values = [item]
    return values
}
new Item List original = make()
new Item List copied = original
new Profile changed_profile = {name = "changed"}
new Item changed = {profile = changed_profile, path = "other", value = 42}
copied[0] = changed
new Item first = original[0]
new Profile first_profile = first.profile
new Item second = copied[0]
new Profile second_profile = second.profile
output(first_profile.name)
output(first.path)
output(first.value)
output(second_profile.name)
output(second.path)
output(second.value)
"#,
        &["hello", "file", "1", "changed", "other", "42"],
    );
}

#[test]
fn copies_outlive_the_source_region_without_sharing_chunks() {
    run(
        r#"
fn make(Memory arena) returns Text List {
    place in arena {
        new Text List values = ["hello", "world"]
        return values
    }
}
Memory arena = memory(32b, allow grow)
new Text List original = make(arena)
new Text List copied = original
arena.clear()
output(copied[0])
copied[0] = "changed"
output(copied[0])
"#,
        &["hello", "changed"],
    );
}

#[test]
fn copies_in_placement_use_the_destination_region() {
    run(
        r#"
new Int List original = [1, 2]
Memory tiny = memory(1b)
place in tiny {
    new Int List copied = original
    output("unreachable")
} on error { output("copy failed") }
output(original[0])
output(len(original))
"#,
        &["copy failed", "1", "2"],
    );
}

#[test]
fn parameter_copy_failure_stops_before_user_code() {
    run(
        r#"
fn count(Int List values) returns Int {
    output("unreachable")
    return len(values)
}
new Int List original = [1, 2]
Memory tiny = memory(1b)
place in tiny {
    new Int result = count(original)
    output("unreachable")
} on error { output("parameter copy failed") }
output(original[0])
"#,
        &["parameter copy failed", "1"],
    );
}

#[test]
fn fallible_result_assignment_preserves_target_on_error() {
    run(
        r#"
label ErrorCode { Ok = 0 Failed = 1 }
danger fn make(Bool fail, Int List source) returns Int List {
    if fail { return error Failed }
    return source
}
new Int List original = [1, 2]
new Int List target = [99]
target = make(true, original) on error { output("failed") }
output(target[0])
target = make(false, original) on error { return 1 }
target[0] = 42
output(original[0])
output(target[0])
"#,
        &["failed", "99", "1", "42"],
    );
}

#[test]
fn methods_and_qualified_calls_use_the_same_copy_contract() {
    run(
        r#"
struct Service {
    Int marker
    fn change(Int List values) returns Int List {
        values[0] = 42
        return values
    }
    danger fn prepare(Int List values) returns Int List { return values }
    fn edit_values(edit Int List values) { values[0] = 7 }
}
fn forward(Int List values) returns Int List { return values }
new Service service = {marker = 0}
new Int List original = [1, 2]
new Int List changed = service.change(original)
new Int List qualified = util.forward(original)
new Int List prepared = service.prepare(original) on error { return 1 }
output(original[0])
output(changed[0])
qualified[0] = 9
prepared[0] = 8
output(original[0])
service.edit_values(edit original)
output(original[0])
"#,
        &["1", "42", "1", "7"],
    );
}

#[test]
fn repeated_replacement_and_parameter_calls_have_bounded_heap_lifetime() {
    run(
        r#"
fn count(Text List words) returns Int { return len(words) }
new Text List source = ["hello", "world"]
new Text List destination = []
new Int i = 0
while i < 100 {
    destination = source
    new Int size = count(destination)
    if size != 2 { return 1 }
    i = i + 1
}
output(destination[0])
"#,
        &["hello"],
    );
}

#[test]
fn resources_cannot_be_silently_copied_into_containers() {
    for source in [
        "new Canvas List values = []",
        "struct Holder { Canvas frame }",
        "struct Holder { Window window }",
        "struct Holder { File file }",
        "struct Holder { Interrupt source }",
    ] {
        let error = support::frontend(source).unwrap_err();
        assert!(
            error.contains("SC-SEM-040") && error.contains("resource"),
            "{error}"
        );
    }
}

#[test]
fn nested_container_fields_have_an_explicit_codegen_gate() {
    let program = support::frontend("struct Item { Int List values }").unwrap();
    let error = v01::codegen::ensure_codegen_supported(&program).unwrap_err();
    assert!(
        error.contains("SC-CG-301") && error.contains("nested List"),
        "{error}"
    );
}

#[test]
fn edit_assignment_preserves_the_original_allocator_inside_scratch_placement() {
    run(
        r#"
fn replace_value(edit Int List target, view Int List source) {
    target = source
}
new Int List target = [99]
new Int List source = [1, 2]
Memory scratch = memory(1b)
place in scratch {
    replace_value(edit target, view source)
    target = [7, 8]
}
scratch.clear()
output(target[0])
output(target[1])
output(source[0])
"#,
        &["7", "8", "1"],
    );
}

#[test]
fn numeric_nominal_and_vector_copies_preserve_element_types() {
    let mut source =
        String::from("label Mode { Ready = 7 Other = 9 }\ntag Direction { North South }\n");
    let cases = [
        ("i8", "-128", "127", "left[0] == -128"),
        ("i16", "-32768", "32767", "left[0] == -32768"),
        ("i32", "-2147483648", "2147483647", "left[0] == -2147483648"),
        (
            "i64",
            "-9223372036854775808",
            "9223372036854775807",
            "left[0] == -9223372036854775808",
        ),
        ("u8", "255", "0", "left[0] == 255"),
        ("u16", "65535", "0", "left[0] == 65535"),
        ("u32", "4294967295", "0", "left[0] == 4294967295"),
        (
            "u64",
            "18446744073709551615",
            "0",
            "left[0] == 18446744073709551615",
        ),
        ("f32", "1.5", "2.5", "left[0] == 1.5"),
        ("f64", "1.0000000001", "2.0", "left[0] > 1.0"),
        ("Bool", "true", "false", "left[0] == true"),
        ("Char", "'a'", "'b'", "left[0] == 'a'"),
        ("Duration", "1ns", "1min", "left[0] == 1ns"),
        ("ByteSize", "1b", "1tb", "left[0] == 1b"),
        ("Angle", "1deg", "90deg", "left[0] == 1deg"),
        ("Mode", "Mode.Ready", "Mode.Other", "left[0] == Mode.Ready"),
        (
            "Direction",
            "Direction.North",
            "Direction.South",
            "left[0] == Direction.North",
        ),
    ];
    for (index, (ty, first, second, assertion)) in cases.iter().enumerate() {
        source.push_str(&format!("fn test_{index}({ty} List left) {{\nnew {ty} List right = left\nright[0] = {second}\noutput({assertion})\n}}\nnew {ty} List value_{index} = [{first}]\ntest_{index}(value_{index})\n"));
    }
    source.push_str("new Vec2 first_vec = {x = 1.0, y = 2.0}\nnew Vec2 List left = [first_vec]\nnew Vec2 List right = left\nright[0] = {x = 3.0, y = 4.0}\nnew Vec2 saved = left[0]\noutput(saved.x == 1.0)\n");
    run(&source, &vec!["true"; cases.len() + 1]);
}

#[test]
fn failed_replacement_keeps_both_original_values_and_releases_partial_copy() {
    run_with_tail(
        "external fn probe_copy_failure() returns Bool\nnew Int List dependency = []\noutput(probe_copy_failure())",
        &["true"],
        r#"
bool probe_copy_failure(void) {
    SkMemoryRegion arena = {0};
    if (!sk_mem_region_init(&arena, sizeof(SkAllocHeader) + 4 * sizeof(SkInt), false, false)) return false;
    SkadiList_int source = sk_list_int_new();
    SkadiList_int target = sk_list_int_new();
    target.owner_region = &arena;
    if (sk_list_int_push(&source, 1) || sk_list_int_push(&target, 99)) return false;
    bool correct = sk_list_int_assign(&target, source, false) == 1
        && target.len == 1 && target.data[0] == 99
        && source.len == 1 && source.data[0] == 1 && !arena.failed;
    sk_list_int_free(&source);
    sk_list_int_free(&target);
    sk_mem_region_destroy(&arena);
    return correct;
}
"#,
    );
}

#[test]
fn concurrent_workers_use_independent_value_parameters() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let source = r#"
fn change(Int List values) returns Int {
    values[0] = 42
    return values[0]
}
fn worker() returns Int {
    new Int List values = [1, 2]
    new Int i = 0
    while i < 100 {
        new Int result = change(values)
        if result != 42 or values[0] != 1 { return 0 }
        i = i + 1
    }
    return values[0]
}
Task(Int) first = run worker()
Task(Int) second = run worker()
Task(Int) third = run worker()
Task(Int) fourth = run worker()
Task(Int) fifth = run worker()
output(wait first)
output(wait second)
output(wait third)
output(wait fourth)
output(wait fifth)
"#;
    for formatted in [false, true] {
        let source = if formatted {
            v01::formatter::format_source(source).unwrap()
        } else {
            source.to_string()
        };
        // The heap observer is global; concurrent executions use sanitizer accounting instead.
        let c = support::generate(&source);
        for flags in [vec![], vec!["-O2"]] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
            support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["1"; 5]);
        }
    }
}
