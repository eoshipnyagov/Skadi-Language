mod support;

const FACTORIES: &str = r#"
fn make(Memory arena) returns Text List {
    place in arena {
        new Text List values = ["hello"]
        return values
    }
}
fn text(Memory arena) returns Text {
    place in arena {
        new Text value = concat("hel", "lo")
        return value
    }
}
"#;

fn rejects(source: &str, symbol: &str) {
    for formatted in [false, true] {
        let source = if formatted {
            v01::formatter::format_source(source).unwrap()
        } else {
            source.to_string()
        };
        let error = support::frontend(&source).unwrap_err();
        assert!(
            error.contains("SC-SEM-061")
                && error.contains("use-after-clear")
                && error.contains(symbol),
            "{error}"
        );
    }
}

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
fn rejects_list_text_and_path_factory_results_after_clear() {
    for (factory, declaration, use_value) in [
        ("make", "Text List", "values[0]"),
        ("text", "Text", "values"),
        ("text", "Path", "values"),
    ] {
        rejects(
            &format!(
                "{FACTORIES}\nMemory arena = memory(32b, allow grow)\nnew {declaration} values = {factory}(arena)\narena.clear()\noutput({use_value})"
            ),
            "values",
        );
    }
}

#[test]
fn forwarding_preserves_dependency_without_requiring_source_order() {
    let source = format!(
        r#"
fn outer(Memory arena) returns Text List {{ return inner(arena) }}
fn inner(Memory arena) returns Text List {{ return make(arena) }}
{FACTORIES}
Memory arena = memory(1kb)
new Text List values = util.outer(arena)
arena.clear()
output(values[0])
"#
    );
    rejects(&source, "values");
}

#[test]
fn methods_and_fallible_declarations_preserve_the_region() {
    rejects(
        &format!(
            r#"
{FACTORIES}
struct Service {{
    Int marker
    danger fn load(Memory arena) returns Text List {{ return make(arena) }}
}}
new Service service = {{marker = 0}}
Memory arena = memory(1kb)
new Text List values = service.load(arena) on error {{ return 1 }}
arena.clear()
output(values[0])
"#
        ),
        "values",
    );
}

#[test]
fn unused_memory_argument_does_not_infect_heap_results() {
    run(
        r#"
fn heap(Memory unused) returns Text List {
    new Text List values = ["hello"]
    return values
}
Memory arena = memory(1kb)
new Text List values = heap(arena)
arena.clear()
output(values[0])
"#,
        &["hello"],
    );
}

#[test]
fn value_parameter_copy_is_not_tied_to_the_source_region() {
    run(
        &format!(
            r#"
{FACTORIES}
fn copied(Text List source) returns Text List {{ return source }}
Memory arena = memory(32b, allow grow)
new Text List original = make(arena)
new Text List independent = copied(original)
arena.clear()
output(independent[0])
"#
        ),
        &["hello"],
    );
}

#[test]
fn either_possible_result_region_is_a_dependency() {
    let factory = format!(
        r#"
{FACTORIES}
fn choose(Memory left, Memory right, Bool first) returns Text List {{
    if first {{ return make(left) }}
    return make(right)
}}
Memory left = memory(1kb)
Memory right = memory(1kb)
new Text List values = choose(left, right, true)
"#
    );
    for region in ["left", "right"] {
        rejects(
            &format!("{factory}\n{region}.clear()\noutput(values[0])"),
            region,
        );
    }
}

#[test]
fn heap_snapshot_of_multiple_possible_regions_is_independent() {
    run(
        &format!(
            r#"
{FACTORIES}
fn choose(Memory left, Memory right, Bool first) returns Text List {{
    if first {{ return make(left) }}
    return make(right)
}}
Memory left = memory(1kb)
Memory right = memory(1kb)
new Text List original = choose(left, right, false)
new Text List copied = original
left.clear()
right.clear()
output(copied[0])
"#
        ),
        &["hello"],
    );
}

#[test]
fn reuse_does_not_revalidate_old_values_or_aliases() {
    rejects(
        &format!(
            r#"
{FACTORIES}
Memory arena = memory(32b, allow grow)
new Text List old = make(arena)
arena.clear()
new Text List fresh = make(arena)
output(fresh[0])
output(old[0])
"#
        ),
        "old",
    );
}

#[test]
fn a_new_factory_value_is_valid_after_region_reuse() {
    run(
        &format!(
            r#"
{FACTORIES}
Memory arena = memory(32b, allow grow)
new Text List old = make(arena)
arena.clear()
new Text List fresh = make(arena)
output(fresh[0])
"#
        ),
        &["hello"],
    );
}

#[test]
fn forwarded_local_memory_escape_is_rejected() {
    let source = format!(
        r#"
{FACTORIES}
fn bad() returns Text List {{
    Memory local_arena = memory(1kb)
    return make(local_arena)
}}
"#
    );
    let error = support::frontend(&source).unwrap_err();
    assert!(
        error.contains("SC-SEM-061") && error.contains("local Memory"),
        "{error}"
    );
}

#[test]
fn copied_struct_receiver_result_is_independent_of_its_source_region() {
    run(
        r#"
struct Item {
    Text name
    fn copied() returns Item {
        new Item result = {name = my.name}
        return result
    }
}
fn make(Memory arena) returns Item {
    place in arena {
        new Text value = concat("hel", "lo")
        new Item item = {name = value}
        return item
    }
}
Memory arena = memory(1kb)
new Item item = make(arena)
new Item alias = item.copied()
arena.clear()
output(alias.name)
"#,
        &["hello"],
    );
}

#[test]
fn conditional_clear_invalidates_results_on_continuing_paths() {
    rejects(
        &format!(
            r#"
{FACTORIES}
Memory arena = memory(1kb)
new Text List values = make(arena)
new Bool clear_now = true
if clear_now {{ arena.clear() }}
output(values[0])
"#
        ),
        "values",
    );
}

#[test]
fn reordered_arguments_only_depend_on_the_used_region() {
    run(
        &format!(
            r#"
{FACTORIES}
fn outer(Memory unused, Memory result) returns Text List {{ return make(result) }}
Memory unused = memory(1kb)
Memory result = memory(1kb)
new Text List values = outer(unused, result)
unused.clear()
output(values[0])
"#
        ),
        &["hello"],
    );
}

#[test]
fn receiver_text_snapshot_does_not_keep_the_receiver_region() {
    run(
        r#"
struct Item {
    Text name
    fn title() returns Text { return my.name }
}
fn make(Memory arena) returns Item {
    place in arena {
        new Text value = concat("hel", "lo")
        new Item result = {name = value}
        return result
    }
}
Memory arena = memory(32b, allow grow)
new Item item = make(arena)
new Text independent = item.title()
arena.clear()
output(independent)
"#,
        &["hello"],
    );
}

#[test]
fn extracted_struct_payload_keeps_the_factory_region() {
    rejects(
        r#"
struct Item { Text name }
fn make(Memory arena) returns Item {
    place in arena {
        new Text value = concat("hel", "lo")
        new Item List items = [{name = value}]
        new Item result = {name = ""}
        result = items.pop() on error { return {name = ""} }
        return result
    }
}
Memory arena = memory(1kb)
new Item item = make(arena)
arena.clear()
output(item.name)
"#,
        "item",
    );
}

#[test]
fn explicit_borrows_do_not_bypass_factory_invalidation() {
    for invocation in ["inspect(view values)", "mutate(edit values)"] {
        rejects(
            &format!(
                r#"
{FACTORIES}
fn inspect(view Text List input) {{ output(input[0]) }}
fn mutate(edit Text List input) {{ input[0] = "changed" }}
Memory arena = memory(1kb)
new Text List values = make(arena)
arena.clear()
{invocation}
"#
            ),
            "values",
        );
    }
}
