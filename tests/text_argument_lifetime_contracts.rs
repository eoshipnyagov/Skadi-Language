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
        let c = c.replace("static void sk_test_no_leaks(void) {", "static void sk_test_no_leaks(void) { if (sk_text_readers || sk_temp_current) { fprintf(stderr, \"unreleased text readers/frames\\n\"); exit(4); }");
        let c = if source.contains("external fn guard_count()") {
            format!("{c}\nint32_t guard_count(void) {{ return (int32_t)sk_text_readers; }}\n")
        } else {
            c
        };
        for flags in [vec![], vec!["-O2"]] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
            support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
        }
    }
}

#[test]
fn forwarded_multiple_readers_preserve_the_last_outer_reader() {
    run(
        r#"
fn inner(Text a, Text b, edit Text current) {
    current = "dog"
    output(a)
    output(b)
}
fn outer(Text a, edit Text current) {
    inner(a, a, edit current)
    current = "ox"
    output(a)
}
new Text text = concat("ca", "t")
outer(text, edit text)
output(text)
"#,
        &["cat", "cat", "cat", "ox"],
    );
}

#[test]
fn protected_parameter_length_and_index_keep_the_original_metadata() {
    run(
        r#"
fn inspect(Text before, edit Text current) {
    current = "x"
    output(len(before))
    output(before[7])
    output(current)
}
new Text text = concat("ele", "phant")
inspect(text, edit text)
"#,
        &["8", "t", "x"],
    );
}

#[test]
fn path_and_shared_list_nodes_survive_whole_owner_replacement() {
    run(
        r#"
fn inspect(Path a, Path b, edit Path List paths) {
    paths = ["other"]
    output(a)
    output(b)
}
new Path List paths = ["root", "unused"]
paths[1] = paths[0]
inspect(paths[0], paths[1], edit paths)
output(paths[0])
"#,
        &["root", "root", "other"],
    );
}

#[test]
fn method_receiver_and_struct_replacement_preserve_text_arguments() {
    run(
        r#"
struct Item {
    Text name
    fn rename(Text before) { my.name = "dog"
        output(before) }
}
fn replace_value(Text before, edit Item item) {
    new Item replacement = {name = "ox"}
    item = replacement
    output(before)
}
new Item item = {name = "cat"}
item.rename(item.name)
replace_value(item.name, edit item)
output(item.name)
"#,
        &["cat", "dog", "ox"],
    );
}

#[test]
fn protected_value_can_be_returned_after_its_source_is_replaced() {
    run(
        r#"
fn take(Text before, edit Text List words) returns Text {
    words = ["dog"]
    return before
}
new Text List words = ["cat"]
new Text saved = take(words[0], edit words)
words = ["ox"]
output(saved)
output(words[0])
"#,
        &["cat", "ox"],
    );
}

#[test]
fn local_parameter_replacement_releases_both_local_and_retired_payloads() {
    run(
        r#"
fn inspect(Text before, edit Text current) {
    current = "dog"
    before = concat(before, "!")
    output(before)
}
new Text text = concat("ca", "t")
inspect(text, edit text)
output(text)
"#,
        &["cat!", "dog"],
    );
}

#[test]
fn if_condition_readers_release_before_the_branch_body() {
    run(
        r#"
external fn guard_count() returns i32
fn inspect(Text before, edit Text current) returns Bool {
    current = "dog"
    return before == "cat"
}
new Text text = concat("ca", "t")
if inspect(text, edit text) { output(guard_count()) } else { return 1 }
output(text)
"#,
        &["0", "dog"],
    );
}

#[test]
fn conditions_short_circuit_and_repeated_calls_release_read_guards() {
    run(
        r#"
fn inspect(Text before, edit Text current) returns Bool {
    current = "dog"
    return before == "cat"
}
new Text text = ""
new Int i = 0
while i < 64 {
    text = concat("ca", "t")
    if false and inspect(text, edit text) { return 1 }
    while inspect(text, edit text) { break }
    i = i + 1
}
output(i)
output(text)
"#,
        &["64", "dog"],
    );
}

#[test]
fn fallible_call_guards_survive_handlers_and_release_on_error_return() {
    run(
        r#"
label ErrorCode { Ok = 0 Failed = 1 }
danger fn inspect(Text before, edit Text List words) returns Text {
    words = ["dog"]
    output(before)
    return error Failed
}
new Text List words = ["cat"]
new Text result = "unchanged"
result = inspect(words[0], edit words) on error { output("caught") }
output(result)
output(words[0])
"#,
        &["cat", "caught", "unchanged", "dog"],
    );
}

#[test]
fn many_text_arguments_have_sufficient_stack_capacity() {
    let params = (0..16)
        .map(|i| format!("Text p{i}"))
        .chain(std::iter::once("edit Text current".to_string()))
        .collect::<Vec<_>>()
        .join(", ");
    let args = std::iter::repeat_n("text", 16)
        .chain(std::iter::once("edit text"))
        .collect::<Vec<_>>()
        .join(", ");
    let sum = (0..16)
        .map(|i| format!("len(p{i})"))
        .collect::<Vec<_>>()
        .join(" + ");
    run(
        &format!(
            "fn inspect({params}) returns Int {{ current = \"dog\"\nreturn {sum} }}\nnew Text text = concat(\"ca\", \"t\")\noutput(inspect({args}))"
        ),
        &["48"],
    );
}

#[test]
fn literals_null_getters_and_independent_inputs_need_no_managed_header_probe() {
    run(
        r#"
fn inspect(Text a, Text b, edit Text List words) {
    words = ["dog"]
    output(a)
    output(len(b))
}
new Text List words = ["cat"]
inspect("literal", words[99], edit words)
"#,
        &["literal", "0"],
    );
}

#[test]
fn iteration_values_survive_list_replacement_and_loop_exits() {
    run(
        r#"
new Text List words = ["cat"]
iterate words as word {
    words = ["dog"]
    output(word)
    continue
}
words = ["ox"]
iterate words as word {
    words = ["a"]
    word = concat(word, "!")
    output(word)
    break
}
output(words[0])
"#,
        &["cat", "ox!", "a"],
    );
}

#[test]
fn list_array_and_struct_literal_text_fields_survive_sibling_mutation() {
    run(
        r#"
struct Pair { Text a Text b }
fn replace_value(edit Text current) returns Text { current = "dog"
    return "!" }
fn inspect(Text List words) returns Bool { return words[0] == "cat" or words[0] == "dog" }
new Text text = concat("ca", "t")
new Text List words = []
words = [text, replace_value(edit text)]
output(words[0] == "cat" or words[0] == "dog")
text = concat("ca", "t")
output(inspect([text, replace_value(edit text)]))
text = concat("ca", "t")
new Pair pair = {a = text, b = replace_value(edit text)}
output(pair.a == "cat" or pair.a == "dog")
output(pair.b)
"#,
        &["true", "true", "true", "!"],
    );
}

#[test]
fn struct_list_array_payloads_survive_a_mutating_sibling() {
    run(
        r#"
struct Item { Text name }
fn replace_value(edit Item item) returns Item { item.name = "dog"
    return item }
fn inspect(Item List items) returns Bool {
    new Item first = items[0]
    return first.name == "cat" or first.name == "dog"
}
new Item item = {name = "cat"}
new Item List items = []
items = [item, replace_value(edit item)]
output(inspect(items))
item.name = "cat"
output(inspect([item, replace_value(edit item)]))
"#,
        &["true", "true"],
    );
}

#[test]
fn value_struct_text_fields_are_protected_before_parameter_copy() {
    run(
        r#"
struct Item { Text name }
fn replace_value(edit Item item) returns Int { item.name = "dog"
    return 0 }
fn inspect(Int token, Item before) returns Bool { return before.name == "cat" or before.name == "dog" }
new Item item = {name = "cat"}
output(inspect(replace_value(edit item), item))
"#,
        &["true"],
    );
}

#[test]
fn argument_evaluation_before_function_entry_preserves_any_c_order() {
    run(
        r#"
fn replace_value(edit Text List words) returns Int { words = ["dog"]
    return 0 }
fn inspect(Int token, Text before) returns Bool { return before == "cat" or before == "dog" }
new Text List words = ["cat"]
output(inspect(replace_value(edit words), words[0]))
"#,
        &["true"],
    );
}

#[test]
fn builtin_text_operands_survive_mutating_sibling_expressions() {
    run(
        r#"
fn replace_value(edit Text List words) returns Text { words = ["dog"]
    return "!" }
fn index(edit Text List words) returns Int { words = ["dog"]
    return 0 }
new Text List words = ["cat"]
new Text joined = concat(replace_value(edit words), words[0])
output(joined == "!cat" or joined == "!dog")
words = ["cat"]
output(contains(replace_value(edit words), words[0]))
words = ["cat"]
output(find(replace_value(edit words), words[0]))
words = ["cat"]
output(replace_value(edit words) == words[0])
words = ["cat"]
new Text part = slice(words[0], index(edit words), 3)
output(part == "cat" or part == "dog")
words = ["cat"]
new Char ch = words[0][index(edit words)]
output(ch == 'c' or ch == 'd')
"#,
        &["true", "false", "-1", "false", "true", "true"],
    );
}

#[test]
fn file_path_arguments_survive_mutating_sibling_calls() {
    run(
        r#"
fn contents(edit Text path) returns Text { path = "other.txt"
    return "payload" }
fn mode(edit Path path) returns FileMode { path = "other-open.txt"
    return FileMode.Write }
new Text path = concat("before", ".txt")
write(path, contents(edit path))
output(path)
new Path file_path = concat("before-open", ".txt")
new File handle = fs.open(file_path, mode(edit file_path)) on error { return 1 }
handle.write("payload") on error { return 1 }
handle.close() on error { return 1 }
output(file_path)
"#,
        &["other.txt", "other-open.txt"],
    );
}

#[test]
fn window_title_lowering_protects_against_mutating_dimensions() {
    let c = support::generate(
        "fn width(edit Text title) returns Int { title = \"other\"\nreturn 32 }\nnew Text title = concat(\"ti\", \"tle\")\nWindow window = windows.open(title, width(edit title), 32)",
    );
    assert!(c.contains("sk_window_open(sk_temp_read_text(title),"));
}

#[test]
fn pure_text_argument_reads_do_not_allocate_or_copy_the_payload() {
    for flags in [vec![], vec!["-O2"]] {
        let source = "fn measure(Text value) returns Int { return len(value) }\nnew Text text = concat(\"ca\", \"t\")\ncost_reset()\nnew Int sum = 0\nnew Int i = 0\nwhile i < 128 { sum = sum + measure(text)\ni = i + 1 }\ncost_end()\noutput(sum)";
        let Some(s) = cost_probe::measure(source, "384", &flags) else {
            return;
        };
        assert_eq!((s[0], s[2], s[5], s[6]), (0, 0, 0, 0));
        assert_eq!(
            s[3], 0,
            "known parameter length must pass without rescanning"
        );
    }
}

#[test]
fn worker_local_guards_are_thread_local_and_balanced_after_each_call() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let source = r#"
external fn guard_count() returns i32
fn inspect(Text before, edit Text List words) returns Bool {
    words = ["dog"]
    return before == "cat"
}
fn worker() returns Int {
    new Int i = 0
    while i < 64 {
        new Text List words = ["cat"]
        new Bool valid = inspect(words[0], edit words)
        if not valid or guard_count() != 0 { return 0 }
        i = i + 1
    }
    return 64
}
Task(Int) first = run worker()
Task(Int) second = run worker()
Task(Int) third = run worker()
new Int a = wait first
new Int b = wait second
new Int c = wait third
output(a + b + c)
output(guard_count())
"#;
    for formatted in [false, true] {
        let source = if formatted {
            v01::formatter::format_source(source).unwrap()
        } else {
            source.to_string()
        };
        let c = format!(
            "{}\nint32_t guard_count(void) {{ return (int32_t)sk_text_readers; }}\n",
            support::generate(&source)
        );
        for flags in [vec![], vec!["-O2"]] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
            support::assert_lines(
                &support::execute(&exe, &workspace.0, &[], ""),
                &["192", "0"],
            );
        }
    }
}

#[test]
fn protection_itself_does_not_consume_an_allocation_failure() {
    fault_cases::run(&fault_cases::Case {
        name: "guard_no_allocation_and_oom_unwind",
        source: r#"
label ErrorCode { Ok = 0 NoMemory = 1 }
danger fn inspect(Text before, edit Text current, edit Text List words) {
    current = "dog"
    words[0] = before
    return
}
new Text text = concat("ca", "t")
new Text List words = ["unchanged"]
audit_alloc(0)
inspect(text, edit text, edit words) on error { output("caught") }
output(text)
output(words[0])
output(audit_hits())
"#,
        expected: &["caught", "dog", "unchanged", "1"],
        defect: None,
    });
}
