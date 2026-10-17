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
        // Concurrent cases use sanitizer accounting rather than the global heap observer.
        let c = if concurrent {
            c
        } else {
            support::check_heap_allocations_at_exit(&c)
        };
        for flags in [vec![], vec!["-O2"]] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
            support::assert_lines(
                &support::execute(&exe, &workspace.0, &["alpha"], ""),
                expected,
            );
        }
    }
}

#[test]
fn local_lists_clean_up_on_fallthrough_and_scalar_return() {
    run(
        r#"
fn fallthrough() {
    new Int List values = [1, 2]
    new Text List words = ["hello", "world"]
    output(values[1])
    output(words[0])
}
fn early() returns Int {
    new Int List values = [1, 2]
    if true { new Text List words = ["hello"]
        return len(values) + len(words) }
    return 0
}
fallthrough()
output(early())
"#,
        &["2", "hello", "3"],
        false,
    );
}

#[test]
fn loop_paths_release_only_local_lists() {
    run(
        r#"
new Int List outer = [42]
new Int index = 0
while index < 20 {
    index = index + 1
    new Int List values = [index]
    if index mod 2 == 0 { new Text List words = ["even"]
        continue }
    loop { new Int List nested = [1, 2]
        break }
    if index == 19 { break }
}
iterate outer as value { new Text List words = ["hello"]
    continue }
output(index)
output(outer[0])
"#,
        &["19", "42"],
        false,
    );
}

#[test]
fn returned_local_list_transfers_to_the_caller() {
    run(
        r#"
fn make() returns Int List {
    new Int List unused = [99]
    new Int List values = [10, 20]
    return values
}
fn forward() returns Int List {
    new Int List values = make()
    values.push(30)
    return values
}
new Int List values = forward()
values[0] = 42
output(values[0])
output(values[2])
"#,
        &["42", "30"],
        false,
    );
}

#[test]
fn returned_text_list_keeps_its_snapshot_storage() {
    run(
        r#"
fn make() returns Text List {
    new Text text = concat("hel", "lo")
    new Text List words = [text, "world"]
    return words
}
new Text List words = make()
output(words[0])
words[0] = words[1]
output(words[0])
"#,
        &["hello", "world"],
        false,
    );
}

#[test]
fn danger_returns_clean_up_on_success_and_error() {
    run(
        r#"
label ErrorCode { Ok = 0 Failed = 1 }
danger fn make(Bool fail) returns Int List {
    new Int List temporary = [99]
    if fail { new Text List words = ["error"]
        return error Failed }
    new Int List values = [42]
    return values
}
new Int List good = make(false) on error { return 1 }
output(good[0])
new Int List bad = make(true) on error { output("failed")
    return 0 }
"#,
        &["42", "failed"],
        false,
    );
}

#[test]
fn handler_returns_release_initialized_lists_only() {
    run(
        r#"
fn work() returns Int {
    new Text List outer = ["keep"]
    new Int List empty = []
    new Int result = 0
    result = empty.pop() on error {
        new Int List details = [1, 2]
        return len(details)
    }
    return 0
}
output(work())
"#,
        &["2"],
        false,
    );
}

#[test]
fn sibling_branches_keep_cleanup_scopes_separate() {
    run(
        r#"
fn nested(Bool choose) returns Int {
    new Text List outer = ["outer"]
    if choose {
        new Int List values = [1, 2]
        new Text text = concat("in", "ner")
        output(text)
        return len(values)
    } else {
        new Text List values = ["other"]
        return len(values)
    }
}
output(nested(true))
output(nested(false))
"#,
        &["inner", "2", "1"],
        false,
    );
}

#[test]
fn edit_and_view_parameters_do_not_acquire_ownership() {
    run(
        r#"
fn append(edit Int List values) {
    new Text List temporary = ["temporary"]
    values.push(42)
}
fn count(view Int List values) returns Int {
    new Int List temporary = [1, 2]
    return len(values)
}
new Int List values = [1]
append(edit values)
output(count(view values))
output(values[1])
"#,
        &["2", "42"],
        false,
    );
}

#[test]
fn region_list_return_keeps_placement_until_result_is_evaluated() {
    run(
        r#"
Memory arena = memory(8kb)
fn make(Memory arena) returns Int List {
    place in arena {
        new Int List values = [10, 20]
        return values
    }
}
new Int List values = make(arena)
output(values[1])
"#,
        &["20"],
        false,
    );
}

#[test]
fn function_args_list_and_struct_value_lists_are_released() {
    run(
        r#"
struct Point { Int x }
fn work() returns Int {
    new Text List arguments = args()
    new Point List points = [{x = 42}]
    new Point saved = points[0]
    output(saved.x)
    return len(arguments)
}
output(work())
"#,
        &["42", "1"],
        false,
    );
}

#[test]
fn worker_local_lists_are_released_before_join() {
    run(
        r#"
fn make() returns Int {
    new Int index = 0
    while index < 20 { new Text List words = ["temporary"]
        index = index + 1 }
    new Int List result = [42]
    return result[0]
}
Task(Int) first = run make()
Task(Int) second = run make()
output(wait first)
output(wait second)
"#,
        &["42", "42"],
        true,
    );
}

#[test]
fn early_main_return_releases_list_backing_storage() {
    run(
        r#"
new Int List values = [42]
if true { new Text List words = ["hello"]
    output(words[0])
    return 0 }
"#,
        &["hello"],
        false,
    );
}

#[test]
fn task_and_redeclaration_safety_rules_remain_unchanged() {
    for (source, code) in [
        (
            "fn make() returns Int List { new Int List values = [1]\nreturn values }\nTask(Int List) task = run make()\nwait task",
            "SC-SEM-070",
        ),
        (
            "new Int List values = [1]\nif true { new Int List values = [2] }",
            "SC-SEM-010",
        ),
    ] {
        let error = support::frontend(source).unwrap_err();
        assert!(error.contains(code), "{error}");
    }
}

#[test]
fn returned_list_elements_are_owned_text_values() {
    run(
        r#"
fn first() returns Text {
    new Text List words = ["hello", "world"]
    return words[0]
}
fn saved() returns Text {
    new Text List words = ["hello", "world"]
    new Text value = words[0]
    words[0] = "changed"
    return value
}
new Text first_value = first()
new Text saved_value = saved()
output(first_value)
output(saved_value)
"#,
        &["hello", "hello"],
        false,
    );
}

#[test]
fn text_factories_and_borrowed_returns_follow_one_ownership_convention() {
    run(
        r#"
fn make() returns Text {
    new Text text = concat("hel", "lo")
    return text
}
fn literal() returns Text { return "literal" }
fn identity(Text value) returns Text { return value }
fn forward() returns Text { return make() }
new Text original = forward()
new Text copy = identity(original)
new Text literal_value = literal()
output(original)
output(copy)
output(literal_value)
"#,
        &["hello", "hello", "literal"],
        false,
    );
}

#[test]
fn text_bindings_snapshot_container_elements_and_other_bindings() {
    run(
        r#"
fn saved() returns Text {
    new Text original = concat("hel", "lo")
    new Text alias = original
    new Text List words = [alias]
    new Text element = words[0]
    words[0] = "changed"
    return element
}
new Text value = saved()
output(value)
"#,
        &["hello"],
        false,
    );
}

#[test]
fn text_result_through_task_is_owned_by_the_joining_scope() {
    run(
        r#"
fn make() returns Text {
    new Text text = concat("hel", "lo")
    return text
}
Task(Text) first = run make()
Task(Text) second = run make()
new Text a = wait first
new Text b = wait second
output(a)
output(b)
"#,
        &["hello", "hello"],
        true,
    );
}

#[test]
fn qualified_functions_and_methods_keep_text_result_ownership() {
    run(
        r#"
fn make() returns Text { return "hello" }
struct Person {
    Text name
    fn show() returns Text { return my.name }
}
new Person person = {name = "world"}
new Text a = util.make()
new Text b = person.show()
output(a)
output(b)
"#,
        &["hello", "world"],
        false,
    );
}

#[test]
fn return_snapshot_failure_reaches_local_placement_handler() {
    run(
        r#"
fn make(Memory tiny) returns Text {
    place in tiny {
        return "too large"
    } on error {
        output("handled")
    }
    return "fallback"
}

Memory tiny = memory(1b)
new Text value = make(tiny)
output(value)
"#,
        &["handled", "fallback"],
        false,
    );
}

#[test]
fn snapshot_dependencies_include_inferred_text_path_and_parameters() {
    run(
        r#"
fn display(Text value) {
    new copy = value
    output(copy)
}

new original = "hello"
new copy = original
new Path first_path = "world"
new Path second_path = first_path
display(copy)
output(second_path)
"#,
        &["hello", "world"],
        false,
    );
    run(
        "new first = \"hello\"\nnew second = first\noutput(second)",
        &["hello"],
        false,
    );
    run(
        "new Path first = \"world\"\nnew Path second = first\noutput(second)",
        &["world"],
        false,
    );
    run(
        r#"
struct Counter {
    Int marker
    fn measure(Text value) returns Int {
        new copy = value
        return len(copy)
    }
}
new Counter counter = {marker = 0}
new Int count = counter.measure("hello")
if count != 5 { return 1 }
"#,
        &[],
        false,
    );
}

#[test]
fn kr039_clearing_growth_regions_does_not_make_cleanup_read_freed_payload() {
    run(
        r#"
fn words(Memory arena) returns Text List {
    place in arena {
        new Text List result = ["hello", "world"]
        return result
    }
}
fn message(Memory arena) returns Text {
    place in arena {
        new Text result = concat("hel", "lo")
        return result
    }
}
Memory arena = memory(32b, allow grow)
new Text List values = words(arena)
new Text text = message(arena)
output(values[0])
output(text)
arena.reset()
"#,
        &["hello", "hello"],
        false,
    );
}
