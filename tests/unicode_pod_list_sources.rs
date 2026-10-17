mod support;
fn generate(source: &str) -> Result<String, String> {
    let tokens = v01::lexer::lex(source).unwrap();
    let program = v01::parser::parse_program(&tokens).unwrap();
    v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
        .map(|output| output.c_code)
}
fn checked(c: &str) -> String {
    support::check_heap_allocations_at_exit(c).replace(
        "if (sk_test_allocations)",
        "if (sk_test_allocations || sk_temp_current || sk_text_readers || sk_mem_current())",
    )
}
fn run(source: &str, expected: &[&str]) {
    let c = checked(&generate(source).unwrap_or_else(|error| panic!("{error}\n{source}")));
    run_c(&c, expected);
}
fn run_c(c: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(
            &cc,
            c,
            &workspace.0,
            &[
                opt,
                "-Werror=implicit-function-declaration",
                "-Werror=incompatible-pointer-types",
            ],
        )
        .unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
    }
}
#[test]
fn every_supported_pod_element_has_literal_index_push_pop_and_copy_coverage() {
    let mut source = String::new();
    for (i, (ty, value)) in [
        ("Int", "7"),
        ("Bool", "true"),
        ("Float", "1.5"),
        ("f32", "1.5"),
        ("f64", "1.0000000000000002"),
        ("Angle", "90deg"),
        ("i8", "-128"),
        ("i16", "-32768"),
        ("i32", "-2147483648"),
        ("i64", "-9223372036854775808"),
        ("u8", "255"),
        ("u16", "65535"),
        ("u32", "4294967295"),
        ("u64", "18446744073709551615"),
        ("Duration", "1ns"),
        ("Time", "now()"),
        ("ByteSize", "1tb"),
        ("Symbol", "\"Я\""),
        ("Char", "'A'"),
        ("Color", "Color.terminal_blue"),
        ("Rect", "rect(1, 2, 3, 4)"),
        ("FileMode", "FileMode.Read"),
    ]
    .iter()
    .enumerate()
    {
        source.push_str(&format!("fn element{i}() returns Int {{\nnew {ty} value = {value}\nnew {ty} List list = [value]\nnew {ty} List copy = list\nlist.push(value)\nnew {ty} last = value\nlast = list.pop() on error {{ return 1 }}\noutput(len(list)==1 and len(copy)==1 and list[0]==value and copy[0]==last)\nreturn 0\n}}\nelement{i}()\n"));
    }
    run(&source, &["true"; 22]);
}
#[test]
fn lists_sort_and_copy_without_aliasing_saved_elements() {
    run(
        r#"
new Int List list = [4, 1, 3, 2]
new Int List copy = list
new Int i = 1
while i < len(list) {
    new Int value = list[i]
    new Int j = i
    while j > 0 and list[j-1] > value {
        list[j] = list[j-1]
        j--
    }
    list[j] = value
    i++
}
iterate list as item { output(item) }
output(copy[0], "|", copy[3])
list = list
output(len(list))
"#,
        &["1", "2", "3", "4", "4|2", "4"],
    );
}
#[test]
fn record_fields_value_view_edit_parameters_and_returns_keep_owned_arrays() {
    run(
        r#"
struct Samples {
    Text name
    i32 List values
    fn grow() {
        new i32 List values = my.values
        values.push(3)
        my.values = values
    }
    fn snapshot() returns i32 List { return my.values }
}
fn duplicate(i32 List values) returns i32 List { values.push(9)
    return values
}
fn count(view i32 List values) returns Int { return len(values) }
fn change(edit i32 List values) { values[0] = 7 }
new Samples sample = {name = "Я中🙂", values = [1,2]}
new Samples copy = sample
sample.grow()
new i32 List result = duplicate(sample.snapshot())
change(edit result)
output(sample.name, "|", count(view result), "|", result[0], "|", sample.values[0], "|", len(copy.values))
"#,
        &["Я中🙂|4|7|1|2"],
    );
}
#[test]
fn vector_lists_return_values_and_iterate_without_payload_allocations() {
    run(
        r#"
new Vec3 List positions = [{x = 1, y = 2, z = 3}]
new Vec3 value = positions[0]
value = value * 2
positions.push(value)
positions[0] = -value
new Vec4 List rotations = [{x = 1, y = 2, z = 3, w = 4}]
new Vec4 rotation = rotations[0]
rotations.push(rotation * 2)
rotation = rotations.pop() on error { return 3 }
output(rotation.w, "|", len(rotations))
new Vec3 last = {x = 0, y = 0, z = 0}
last = positions.pop() on error { return 1 }
output(last.x, "|", last.z)
iterate positions as item { output(item.x, "|", item.z) }
"#,
        &["8.000000|1", "2.000000|6.000000", "-2.000000|-6.000000"],
    );
}
#[test]
fn later_arguments_and_index_side_effects_do_not_use_stale_list_storage() {
    run(
        r#"
fn replace_value(edit Int List values) returns Int {
    values = [9,8]
    return 0
}
fn observe(Int List values, Int ignored) { output(values[0]) }
new Int List values = [1,2]
observe(values, replace_value(edit values))
values[replace_value(edit values)] = 7
output(values[0])
new Int seen = 0
iterate values as item {
    output(item)
    if seen == 0 { values.push(6) }
    seen++
}
"#,
        &["1", "7", "7", "8", "6"],
    );
}
#[test]
fn cross_region_results_survive_clear_and_pop_failure_preserves_target() {
    run(
        r#"
fn make() returns Duration List {
    new Duration List result = []
    Memory arena = memory(4kb)
    place in arena { new Duration List list = [1ns,2ns]
        result = list
    }
    arena.reset()
    return result
}
new Duration List list = make()
new Duration value = 3ns
value = list.pop() on error { return 1 }
output(as_nanoseconds(value), "|", len(list))
value = list.pop() on error { return 2 }
value = list.pop() on error { output("empty") }
output(as_nanoseconds(value))
"#,
        &["2|1", "empty", "1"],
    );
}
#[test]
fn read_and_set_cost_do_not_grow_or_allocate_with_input_size() {
    for size in [0, 1, 64, 1024] {
        let c = generate("new Int List list = []").unwrap();
        let prelude = &c[..c.find("int main(void) {").unwrap()];
        let program = format!(
            r#"{prelude}
int main(void) {{
    SkUnicodePodList_int list = sk_unicode_pod_list_int_empty(NULL);
    if (!sk_unicode_pod_list_int_reserve(&list,{size},NULL)) abort();
    for (SkInt i=0;i<{size};++i) if (!sk_unicode_pod_list_int_push(&list,&i,NULL)) abort();
    size_t before = sk_test_total;
    SkInt sum = 0;
    for (size_t i=0;i<list.length;++i) {{
        SkInt value = list.data[i]; sum += value;
        if (!sk_unicode_pod_list_int_set(&list,i,&value,NULL)) abort();
    }}
    SkInt value = 7;
    if ({size}) {{
        if (!sk_unicode_pod_list_int_pop(&list,&value,NULL) || !sk_unicode_pod_list_int_push(&list,&value,NULL)) abort();
    }} else if (sk_unicode_pod_list_int_pop(&list,&value,NULL) || value != 7) abort();
    if (sk_test_total != before) abort();
    SkUnicodePodList_int copy = sk_unicode_pod_list_int_empty(NULL);
    if (!sk_unicode_pod_list_int_copy(&copy,&list,NULL)) abort();
    if (sk_test_total != before + ({size} ? 1 : 0)) abort();
    SkUnicodePodList_int taken = sk_unicode_pod_list_int_empty(NULL);
    if (!sk_unicode_pod_list_int_take(&taken,&copy,NULL) || copy.length) abort();
    if (sk_test_total != before + ({size} ? 1 : 0)) abort();
    sk_unicode_pod_list_int_drop(&list); sk_unicode_pod_list_int_drop(&copy); sk_unicode_pod_list_int_drop(&taken);
    printf("%d\n",(int)sum); return 0;
}}
"#
        );
        let c = checked(&program)
            .replace(
                "static size_t sk_test_allocations = 0;",
                "static size_t sk_test_total = 0; static size_t sk_test_allocations = 0;",
            )
            .replace(
                "++sk_test_allocations;",
                "++sk_test_total; ++sk_test_allocations;",
            );
        run_c(&c, &[&(size * (size - 1) / 2).to_string()]);
    }
}
#[test]
fn unsupported_payloads_and_wrong_element_assignments_remain_coded() {
    for source in [
        "new Int List list = [1]\nlist[0] = true",
        "new Duration List list = [1b]",
    ] {
        assert!(generate(source).unwrap_err().contains("SC-SEM-"));
    }
    for source in [
        "local struct Row { Text value }\nnew Row List values = []",
        "local struct Row { Int value }\nfn make() returns Row List { return [] }",
    ] {
        let c = generate(source).unwrap();
        assert!(c.contains("SkUnicodeAggregateList_0"));
    }
}

#[test]
fn unused_fields_and_readonly_signatures_emit_only_their_required_list_types() {
    let source = "struct Unused { u64 List values }\nfn count(view f64 List values) returns Int { return len(values) }\noutput(\"ok\")";
    let c = generate(source).unwrap();
    assert!(c.contains("SkUnicodePodList_u64"));
    assert!(c.contains("SkUnicodePodList_f64"));
    assert!(!c.contains("SkUnicodePodList_int"));
    run_c(&checked(&c), &["ok"]);
}

#[test]
fn allocation_failures_unwind_calls_and_preserve_assignment_destination() {
    let c = generate(
        r#"
label ErrorCode { Ok = 0 Failed = 1 }
danger fn duplicate(Int List source) returns Int List {
    new Int List result = source
    result.push(9)
    return result
}
new Int List original = [7,8]
new Int List source = [1,2]
new Bool caught = false
original = duplicate(source) on error { caught = true }
if caught { output(original[0] == 7 and len(original) == 2) } else { output(original[0] == 1 and len(original) == 3) }
"#,
    )
    .unwrap();
    assert!(c.contains("static void* sk_alloc_bytes_in(SkMemoryRegion *region, size_t size) {"));
    for failed in 2..7 {
        let c = c.replace("static void* sk_alloc_bytes_in(SkMemoryRegion *region, size_t size) {", &format!("static void* sk_alloc_bytes_in(SkMemoryRegion *region, size_t size) {{\nstatic size_t calls; if (!region && calls++ == {failed}) return NULL;"));
        run_c(&checked(&c), &["true"]);
    }
}
