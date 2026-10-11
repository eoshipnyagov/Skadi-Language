mod support;

fn generate(source: &str) -> String {
    let program = support::frontend(source).unwrap_or_else(|error| panic!("{error}\n{source}"));
    v01::codegen::transpile_unicode_carrier_slice(&program, Default::default())
        .unwrap_or_else(|error| panic!("{error}\n{source}"))
}

fn run(source: &str, lines: &[&str]) {
    let c = checked(&generate(source));
    run_c(&c, lines);
}

fn checked(c: &str) -> String {
    support::check_heap_allocations_at_exit(c)
        .replace(
            "if (sk_test_allocations)",
            "if (sk_test_allocations || sk_temp_current || sk_text_readers || sk_mem_current())",
        )
        .replace(
            "unreleased Skadi allocations:",
            "unreleased Skadi allocations/frames/placement:",
        )
}

fn run_c(c: &str, lines: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, c, &workspace.0, &[opt]).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), lines);
    }
}

#[test]
fn iteration_keeps_current_item_across_replacement_continue_and_break() {
    run(
        r#"
new Text List words = [concat("ca", "t")]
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
fn iteration_observes_live_length_and_alias_for_in_keeps_the_same_behavior() {
    for loop_header in ["iterate words as word", "for word in words"] {
        let source = format!(
            r#"
new Text List words = ["first", "old"]
{loop_header} {{
    if word == "first" {{ words = ["unused", "after", "tail"] }}
    output(word)
}}
output(len(words))
"#
        );
        run(&source, &["first", "after", "tail", "3"]);
    }
}

#[test]
fn owned_collection_is_created_once_and_cleaned_on_break_or_return() {
    run(
        r#"
fn make(edit Int calls) returns Text List {
    calls++
    return [concat("owned", " item"), "second"]
}
fn first(edit Int calls) returns Text {
    iterate make(edit calls) as word { return word }
    return "empty"
}
new Int calls = 0
iterate make(edit calls) as word {
    new Text temporary = concat(word, "!")
    output(temporary)
    break
}
new Text saved = first(edit calls)
output(saved, "|", calls)
iterate [] as unused { output("unreachable") }
"#,
        &["owned item!", "owned item|2"],
    );
}

#[test]
fn nested_loop_exits_clean_locals_but_keep_outer_iterator_and_restore_placement() {
    run(
        r#"
Memory tiny = memory(1b)
new Text List words = ["first", "second"]
new Int count = 0
iterate words as word {
    loop {
        new Text nested = concat(word, " nested")
        break
    }
    place in tiny {
        if word == "first" { continue }
        break
    }
}
while count < 3 {
    new Text List owned = [concat("local", " value")]
    count++
    place in tiny {
        if count < 3 { continue }
        break
    }
}
new Text after = concat("after", " loops")
count--
output(after, "|", count)
"#,
        &["after loops|2"],
    );
}

#[test]
fn pop_success_empty_recovery_and_saved_copy_preserve_values() {
    run(
        r#"
new Text List words = ["A\0Я", "second"]
new Text removed = "previous"
new Text List copied = words
removed = words.pop() on error { output("unexpected") }
output(removed, "|", len(words), "|", copied[1])
removed = words.pop() on error { output("unexpected") }
output(len(removed), "|", removed, "|", len(words))
removed = words.pop() on error {
    new Text detail = concat("caught", " empty")
    output(detail)
}
output(len(removed), "|", len(words))
"#,
        &["second|1|second", "3|A\0Я|0", "caught empty", "3|0"],
    );
}

#[test]
fn pop_inside_iteration_keeps_reader_and_can_return_independent_item() {
    run(
        r#"
fn first() returns Text {
    new Text List words = [concat("saved", " item")]
    new Text removed = ""
    iterate words as word {
        removed = words.pop() on error { return "unexpected" }
        words = ["replacement"]
        removed = "changed"
        return word
    }
    return "empty"
}
output(first())
"#,
        &["saved item"],
    );
}

#[test]
fn pop_handler_loop_control_and_early_return_unwind_only_entered_scopes() {
    run(
        r#"
fn work() returns Text {
    new Text List empty = []
    new Text removed = "previous"
    loop {
        removed = empty.pop() on error {
            new Text List details = [concat("early", " result")]
            return details[0]
        }
    }
    return "unreachable"
}
new Text List empty = []
new Text removed = "unchanged"
new Int i = 0
while i < 3 {
    i++
    removed = empty.pop() on error {
        new Text detail = concat("handler", " value")
        if i < 3 { continue }
        break
    }
}
output(work(), "|", removed, "|", i)
"#,
        &["early result|unchanged|3"],
    );
}

#[test]
fn cross_region_pop_survives_source_clear() {
    run(
        r#"
fn make(Memory arena) returns Text List {
    place in arena { return [concat("region", " item")] }
}
Memory arena = memory(4kb)
new Text List words = make(arena)
new Text removed = "previous"
removed = words.pop() on error { return 1 }
arena.clear()
output(removed, "|", len(removed))
"#,
        &["region item|11"],
    );
}

#[test]
fn failed_cross_region_pop_preserves_both_list_and_target() {
    let source = r#"
fn make(Memory arena) returns Text List {
    place in arena { return [concat("region", " item")] }
}
Memory arena = memory(4kb)
new Text List words = make(arena)
new Text removed = concat("old", " target")
removed = words.pop() on error { output("caught") }
output(removed, "|", len(words), "|", words[0])
"#;
    let c = generate(source).replace(
        "static void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
        "static bool __sku_fail_pop;\nstatic void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
    ).replace(
        "void *allocation = sk_alloc_bytes_in(region, bytes);",
        "if (__sku_fail_pop) { if (region) region->failed = true; return NULL; }\nvoid *allocation = sk_alloc_bytes_in(region, bytes);",
    ).replace(
        "if (!sk_unicode_list_pop(",
        "__sku_fail_pop = true;\nif (!sk_unicode_list_pop(",
    );
    run_c(&checked(&c), &["caught", "old target|1|region item"]);
}

#[test]
fn boolean_conditions_short_circuit_calls_and_nested_guards() {
    run(
        r#"
fn touch(edit Int calls, edit Text List words) returns Bool {
    calls++
    words[0] = concat("changed", " item")
    return true
}
new Int calls = 0
new Text List words = ["old"]
output(false and touch(edit calls, edit words))
output(true or touch(edit calls, edit words))
output(not false and (false or touch(edit calls, edit words)))
output(calls, "|", words[0])
while len(words) > 0 and calls < 2 {
    new Text removed = ""
    removed = words.pop() on error { break }
    calls++
}
output(calls, "|", len(words))
"#,
        &["false", "true", "true", "1|changed item", "2|0"],
    );
}

#[test]
fn iterator_reads_do_not_allocate_or_rescan_at_growing_sizes() {
    for size in [0, 1, 64, 1024] {
        let source = format!(
            r#"
fn sum(view Text List words) returns Int {{
    new Int total = 0
    iterate words as word {{ total = total + len(word) }}
    return total
}}
new Text List words = []
new Int i = 0
while i < {size} {{ words.push("Я中")
    i++ }}
output(sum(view words))
"#
        );
        let c = generate(&source).replace(
            "static void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
            "static bool __sku_read_phase;\nstatic void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
        ).replace(
            "void *allocation = sk_alloc_bytes_in(region, bytes);",
            "if (__sku_read_phase) abort();\nvoid *allocation = sk_alloc_bytes_in(region, bytes);",
        );
        assert!(!c[c.find("bool __sku_0").unwrap()..].contains("strlen("));
        let start = c.find("*__sku_out) {\n").unwrap() + "*__sku_out) {\n".len();
        let mut c = c;
        c.insert_str(start, "__sku_read_phase = true;\n");
        let c = c.replace(
            "*__sku_out = __sku_",
            "__sku_read_phase = false; *__sku_out = __sku_",
        );
        let expected = (size * 2).to_string();
        run_c(&checked(&c), &[&expected]);
    }
}

#[test]
fn loop_pop_push_storage_does_not_grow_with_iteration_count() {
    for count in [32, 4096] {
        let source = format!(
            r#"
new Text List words = ["cat"]
new Text removed = ""
new Int i = 0
while i < {count} {{
    removed = words.pop() on error {{ return 1 }}
    words.push("dog")
    i++
}}
output(removed, "|", words[0])
"#
        );
        let c = checked(&generate(&source)).replace(
            "++sk_test_allocations;",
            "++sk_test_allocations; if (sk_test_allocations > 4) abort();",
        );
        run_c(&c, &["dog|dog"]);
    }
}

#[test]
fn allocation_failure_in_nested_condition_unwinds_all_reader_frames_and_owners() {
    let source = r#"
fn make() returns Text List { return [concat("owned", " item"), "second"] }
fn fail(Text before) returns Bool {
    new Text after = concat(before, "!")
    return len(after) > 0
}
fn work() returns Bool {
    iterate make() as word {
        new Text before = concat(word, " before")
        if len(before) > 0 and (false or fail(before)) { return true }
    }
    return false
}
output(work())
"#;
    let c = generate(source).replace(
        "static void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
        "static size_t __sku_test_budget;\nstatic void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
    ).replace(
        "void *allocation = sk_alloc_bytes_in(region, bytes);",
        "if (!__sku_test_budget) { if (region) region->failed = true; return NULL; }\n--__sku_test_budget;\nvoid *allocation = sk_alloc_bytes_in(region, bytes);",
    ).replace(
        "int main(void) {",
        "int main(int argc, char **argv) {\n__sku_test_budget = argc > 1 ? (size_t)strtoull(argv[1], NULL, 10) : 0;",
    );
    let c = checked(&c);
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        let mut succeeded = false;
        let mut failures = 0;
        for budget in 0..32 {
            let budget = budget.to_string();
            let output = support::execute(&exe, &workspace.0, &[&budget], "");
            if output.status.success() {
                support::assert_lines(&output, &["true"]);
                succeeded = true;
                break;
            }
            failures += 1;
            assert_eq!(
                output.status.code(),
                Some(1),
                "budget={budget}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            let error = String::from_utf8_lossy(&output.stderr);
            assert!(
                error.contains("Unicode carrier operation failed") && !error.contains("unreleased"),
                "budget={budget}: {error}"
            );
            assert!(output.stdout.is_empty());
        }
        assert!(
            succeeded && failures >= 6,
            "missing allocation coverage: {failures}"
        );
    }
}

#[test]
fn iteration_binding_does_not_rebind_or_drop_the_shadowed_outer_owner() {
    run(
        r#"
new Text word = concat("outer", " value")
new Text List words = ["inner"]
iterate words as word {
    word = concat(word, "!")
    output(word)
    continue
}
output(word, "|", words[0])
"#,
        &["inner!", "outer value|inner"],
    );
}
