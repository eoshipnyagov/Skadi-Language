mod support;

fn generate(source: &str) -> String {
    let program = support::frontend(source).unwrap_or_else(|error| panic!("{error}\n{source}"));
    v01::codegen::transpile_unicode_carrier_slice(&program, Default::default())
        .unwrap_or_else(|error| panic!("{error}\n{source}"))
}

fn run(source: &str, lines: &[&str]) {
    let c = support::check_heap_allocations_at_exit(&generate(source));
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), lines);
    }
}

#[test]
fn lists_sort_without_aliasing_saved_elements_or_copies() {
    run(
        r#"
new Text List words = ["cat", "dog", "a", "ox"]
new Text List original = words
new Int i = 0
while i < len(words) {
    new Int j = i + 1
    while j < len(words) {
        if len(words[j]) < len(words[i]) {
            new Text saved = words[i]
            words[i] = words[j]
            words[j] = saved
        }
        j = j + 1
    }
    i = i + 1
}
output(words[0], "|", words[1], "|", words[2], "|", words[3])
output(original[0], "|", original[1], "|", original[2], "|", original[3])
words.push(words[0])
words[0] = words[0]
words = words
output(words[4], "|", len(words))
"#,
        &["a|ox|cat|dog", "cat|dog|a|ox", "a|5"],
    );
}

#[test]
fn list_value_parameters_snapshot_before_edit_and_returns_are_owned() {
    run(
        r#"
fn keep(Text List snapshot, edit Text List original) returns Text List {
    original[0] = concat("new", " value")
    snapshot.push("copied")
    return snapshot
}
fn first(view Text List words) returns Text { return words[0] }
fn identity(Text List words) returns Text List { return words }
new Text List words = [concat("old", " value")]
new Text List saved = keep(words, edit words)
new Text first_saved = first(view saved)
new Text List copied = identity(saved)
saved[0] = "changed"
words.push("other")
output(first_saved, "|", copied[0], "|", copied[1])
output(words[0], "|", saved[0], "|", len(copied), "|", len(words))
"#,
        &["old value|old value|copied", "new value|changed|2|2"],
    );
}

#[test]
fn indexed_argument_survives_replacement_and_growth_in_later_argument() {
    run(
        r#"
fn change(edit Text List words) returns Text {
    words[0] = "new"
    words.push(words[0])
    words.push("a")
    words.push("b")
    words.push("c")
    return "tail"
}
fn combine(Text first, Text second) returns Text { return concat(first, second) }
new Text List words = [concat("old", " value")]
output(combine(words[0], change(edit words)), "|", words[0], "|", len(words))
"#,
        &["old valuetail|new|5"],
    );
}

#[test]
fn record_fields_value_view_edit_and_result_keep_independent_values() {
    run(
        r#"
struct Row { Text name Int age }
fn keep(Row snapshot, edit Row original) returns Row {
    original.name = concat("new", " value")
    snapshot.age = snapshot.age + 1
    return snapshot
}
fn name(view Row row) returns Text { return row.name }
new Row row = {name = concat("old", " value"), age = 13}
new Row saved = keep(row, edit row)
new Text remembered = name(view saved)
saved.name = "changed"
row = row
output(remembered, "|", saved.name, "|", row.name, "|", saved.age, "|", row.age)
"#,
        &["old value|changed|new value|14|13"],
    );
}

#[test]
fn nested_record_and_list_fields_copy_and_replace_transactionally() {
    run(
        r#"
struct Basket { Leaf leaf Text List words }
struct Leaf { Text name Bool ready }
fn make() returns Basket {
    return {leaf = {name = concat("Я", "中"), ready = true}, words = ["cat", "dog"]}
}
fn copy(Basket value) returns Basket { return value }
new Basket basket = make()
new Basket saved = copy(basket)
basket.leaf = {name = "changed", ready = true}
new Leaf next = {name = "next", ready = false}
saved.leaf = next
next.name = "other"
basket.words = ["new"]
new Leaf saved_leaf = saved.leaf
new Leaf current_leaf = basket.leaf
output(saved_leaf.name, "|", saved_leaf.ready, "|", saved.words[0], "|", saved.words[1])
output(current_leaf.name, "|", basket.words[0], "|", len(saved.words))
"#,
        &["next|false|cat|dog", "changed|new|2"],
    );
}

#[test]
fn lists_and_fields_preserve_embedded_nul_and_utf8_metadata() {
    run(
        r#"
struct Box { Text text }
fn keep(Box item) returns Text { return item.text }
new Text List words = ["A\0Я"]
new Box item = {text = words[0]}
new Text saved = keep(item)
words[0] = "new"
item.text = "other"
output(len(saved), "|", saved)
"#,
        &["4|A\0Я"],
    );
}

#[test]
fn list_bounds_failures_clean_up_owners_before_reporting() {
    let Some(cc) = support::compiler() else {
        return;
    };
    for index in [-1, 1] {
        let source = format!(
            "new Text List words = [concat(\"owned\", \" value\")]\noutput(words[{index}])"
        );
        let c = support::check_heap_allocations_at_exit(&generate(&source));
        for opt in ["-O0", "-O2"] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
            let output = support::execute(&exe, &workspace.0, &[], "");
            assert_eq!(output.status.code(), Some(1));
            let error = String::from_utf8_lossy(&output.stderr);
            assert!(
                error.contains("SC-RT-351")
                    && error.contains("outside list length 1")
                    && !error.contains("unreleased"),
                "{error}"
            );
        }
    }
}

#[test]
fn memory_placement_and_cross_region_container_results_survive_clear() {
    run(
        r#"
struct Row { Text name }
fn make(Memory arena) returns Text List {
    place in arena {
        new Text List words = [concat("region", " text")]
        return words
    }
}
Memory arena = memory(8kb)
new Text List words = []
new Row row = {name = ""}
place in arena {
    words = make(arena)
    row.name = concat("copied", " field")
}
arena.clear()
output(words[0], "|", row.name)
"#,
        &["region text|copied field"],
    );
}

#[test]
fn aggregate_calls_unwind_at_every_allocation_failure_point() {
    let source = r#"
struct Row { Text name Text note Text List words }
fn make(Text List words, Row row) returns Row {
    new Row copied = row
    copied.name = concat(copied.name, "!")
    copied.words = words
    copied.words = [copied.name, copied.note]
    return copied
}
fn later(Text List words) returns Row {
    return {name = concat("later", " name"), note = "note", words = words}
}
new Text List words = [concat("old", " value"), "other"]
new Row row = make(words, later(words))
new Row copied = row
copied.name = "changed"
output(row.name, "|", row.words[0], "|", copied.words[1], "|", words[0])
"#;
    let c = generate(source)
        .replace(
            "static void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
            "static size_t __sku_test_budget;\nstatic void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
        )
        .replace(
            "void *allocation = sk_alloc_bytes_in(region, bytes);",
            "if (!__sku_test_budget) { if (region) region->failed = true; return NULL; }\n--__sku_test_budget;\nvoid *allocation = sk_alloc_bytes_in(region, bytes);",
        )
        .replace(
            "int main(void) {",
            "int main(int argc, char **argv) {\n__sku_test_budget = argc > 1 ? (size_t)strtoull(argv[1], NULL, 10) : 0;",
        );
    let c = support::check_heap_allocations_at_exit(&c);
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        let mut failures = 0;
        let mut succeeded = false;
        for budget in 0..64 {
            let budget = budget.to_string();
            let output = support::execute(&exe, &workspace.0, &[&budget], "");
            if output.status.success() {
                support::assert_lines(&output, &["later name!|later name!|note|old value"]);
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
            assert!(output.stdout.is_empty(), "budget={budget}");
        }
        assert!(
            succeeded && failures >= 10,
            "missing allocation coverage: {failures}"
        );
    }
}

#[test]
fn list_view_reads_do_not_allocate_or_scan_text() {
    let source = r#"
fn sum(view Text List words) returns Int {
    new Int i = 0
    new Int total = 0
    while i < len(words) {
        total = total + len(words[i])
        i = i + 1
    }
    return total
}
new Text List words = ["Я", "中", "a"]
output(sum(view words))
"#;
    let c = generate(source);
    // The list needs storage at setup; no allocator calls are allowed inside sum.
    let c = c.replace(
        "void *allocation = sk_alloc_bytes_in(region, bytes);",
        "if (__sku_read_phase) abort();\nvoid *allocation = sk_alloc_bytes_in(region, bytes);",
    ).replace(
        "static void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
        "static bool __sku_read_phase;\nstatic void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
    );
    // Mark the function body, not its forward declaration.
    let signature_end = c.find("*__sku_out) {\n").unwrap() + "*__sku_out) {\n".len();
    let mut c = c;
    c.insert_str(signature_end, "__sku_read_phase = true;\n");
    let c = c.replace(
        "*__sku_out = __sku_",
        "__sku_read_phase = false; *__sku_out = __sku_",
    );
    let c = support::check_heap_allocations_at_exit(&c);
    assert!(!c[c.find("bool __sku_0").unwrap()..].contains("strlen("));
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["6"]);
    }
}

#[test]
fn aggregate_arguments_snapshot_before_later_argument_calls() {
    run(
        r#"
struct Row { Text name Text List words }
fn change(edit Row original) returns Int {
    original.name = "new"
    original.words = ["changed"]
    return 1
}
fn inspect(Row snapshot, Int ignored) returns Text {
    return concat(snapshot.name, snapshot.words[0])
}
new Row row = {name = concat("old", " name"), words = [concat("old", " word")]}
output(inspect(row, change(edit row)), "|", row.name, "|", row.words[0])
"#,
        &["old nameold word|new|changed"],
    );
}

#[test]
fn indexed_assignment_evaluates_index_once_and_uses_current_storage_after_rhs() {
    run(
        r#"
fn position(edit Int hits) returns Int {
    hits = hits + 1
    return 0
}
fn replace(edit Text List words) returns Text {
    words = ["new", "tail"]
    return concat("stored", " value")
}
new Int hits = 0
new Text List words = ["old"]
words[position(edit hits)] = replace(edit words)
output(words[0], "|", words[1], "|", hits)
"#,
        &["stored value|tail|1"],
    );
}

#[test]
fn generated_record_helpers_preserve_targets_on_partial_copy_failure() {
    let c = generate("struct Leaf { Text a Text b }\nstruct Box { Leaf leaf Text List words }");
    let c = c[..c.find("int main(void)").unwrap()].to_string()
        .replace(
            "static void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
            "static size_t __sku_test_budget = SIZE_MAX;\nstatic void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
        )
        .replace(
            "void *allocation = sk_alloc_bytes_in(region, bytes);",
            "if (!__sku_test_budget) { if (region) region->failed = true; return NULL; }\nif (__sku_test_budget != SIZE_MAX) --__sku_test_budget;\nvoid *allocation = sk_alloc_bytes_in(region, bytes);",
        );
    let c = format!(
        r#"{c}
#define CHECK(value) do {{ if (!(value)) {{ fprintf(stderr, "check failed: %s\n", #value); return 1; }} }} while (0)
int main(void) {{
    SkUnicodeRecord_1 source = sk_unicode_record_1_empty(NULL);
    SkUnicodeRecord_1 target = sk_unicode_record_1_empty(NULL);
    CHECK(sk_unicode_binding_assign_utf8(&source.leaf.a, (const unsigned char*)"aa", 2, SIZE_MAX, NULL));
    CHECK(sk_unicode_binding_assign_utf8(&source.leaf.b, (const unsigned char*)"bb", 2, SIZE_MAX, NULL));
    CHECK(sk_unicode_list_push(&source.words, source.leaf.a.value, NULL));
    CHECK(sk_unicode_binding_assign_utf8(&target.leaf.a, (const unsigned char*)"old", 3, SIZE_MAX, NULL));
    CHECK(sk_unicode_binding_assign_utf8(&target.leaf.b, (const unsigned char*)"saved", 5, SIZE_MAX, NULL));
    CHECK(sk_unicode_list_push(&target.words, target.leaf.a.value, NULL));
    const SkUnicodeTextBlock *a = target.leaf.a.value.block;
    const SkUnicodeTextBlock *b = target.leaf.b.value.block;
    SkUnicodeText *slots = target.words.data;
    for (size_t budget = 0; budget < 3; ++budget) {{
        __sku_test_budget = budget;
        CHECK(!sk_unicode_record_1_copy(&target, &source));
        CHECK(target.leaf.a.value.block == a && target.leaf.b.value.block == b);
        CHECK(target.words.data == slots && target.words.length == 1);
        CHECK(source.leaf.a.value.block && source.words.length == 1);
    }}
    __sku_test_budget = 3;
    CHECK(sk_unicode_record_1_copy(&target, &source));
    CHECK(target.leaf.a.value.block != source.leaf.a.value.block);
    CHECK(target.words.data != source.words.data);
    CHECK(target.words.data[0].block == source.words.data[0].block);
    __sku_test_budget = 0;
    CHECK(sk_unicode_record_1_take(&target, &source));
    CHECK(!source.leaf.a.value.block && !source.words.length);
    SkUnicodeTextList moved = sk_unicode_list_empty(NULL);
    slots = target.words.data;
    CHECK(sk_unicode_list_take(&moved, &target.words, NULL));
    CHECK(moved.data == slots && !target.words.length);
    sk_unicode_record_1_drop(&target);
    sk_unicode_record_1_drop(&source);
    sk_unicode_list_drop(&moved);
    puts("ok"); return 0;
}}
"#
    );
    let c = support::check_heap_allocations_at_exit(&c);
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["ok"]);
    }
}

#[test]
fn record_fields_and_methods_outside_the_slice_have_coded_gates() {
    for source in [
        "struct Row { Float value }",
        "struct Row { Char name }",
        "struct Row { Int value fn read() returns Int { return my.value } }",
    ] {
        let program = support::frontend(source).unwrap();
        let error = v01::codegen::transpile_unicode_carrier_slice(&program, Default::default())
            .unwrap_err();
        assert!(
            error.contains("SC-CG-301") && error.contains("Unicode carrier slice"),
            "{error}"
        );
    }
}
