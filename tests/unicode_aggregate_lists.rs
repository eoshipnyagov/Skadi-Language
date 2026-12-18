mod support;

fn generate(source: &str) -> Result<String, String> {
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap())?;
    v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
        .map(|output| output.c_code)
}
fn run(source: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for source in [
        source.to_string(),
        v01::formatter::format_source(source).unwrap(),
    ] {
        let c = support::check_heap_allocations_at_exit(&generate(&source).unwrap()).replace(
            "static size_t sk_test_allocations = 0;",
            "#include <stdatomic.h>\nstatic _Atomic size_t sk_test_allocations = 0;",
        );
        for opt in ["-O0", "-O2"] {
            let workspace = support::Workspace::new();
            let exe = support::build(
                &cc,
                &c,
                &workspace.0,
                &[opt, "-Werror=incompatible-pointer-types"],
            )
            .unwrap();
            support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
        }
    }
}

fn run_c(c: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    let c = support::check_heap_allocations_at_exit(c);
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(
            &cc,
            &c,
            &workspace.0,
            &[opt, "-Werror=incompatible-pointer-types"],
        )
        .unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
    }
}

#[test]
fn record_list_copy_index_push_pop_and_fields_are_independent() {
    run(
        r#"
struct Row { Text name Int List numbers }
new Row List rows = [{name = "Я", numbers = [1,2]}]
new Row List saved = rows
new Row first = rows[0]
first.name = "changed"
first.numbers[0] = 9
rows[0] = first
rows.push({name = "🙂", numbers = [3]})
new Row last = {name = "old", numbers = []}
last = rows.pop() on error { return 1 }
new Row original = saved[0]
new Row altered = rows[0]
output(original.name, "|", original.numbers[0], "|", altered.name, "|", last.name)
iterate saved as row { row.name = "local"
output(row.name) }
original = saved[0]
output(original.name)
"#,
        &["Я|1|changed|🙂", "local", "Я"],
    );
}

#[test]
fn multiple_nested_depths_keep_explicit_element_types() {
    run(
        "new Int List List matrix = [[1,2],[3]]\nnew Int List List List cube = [matrix]\noutput(cube[0][1][0], \"|\", len(cube[0][0]))\nstruct Row { Text name }\nnew Row row = {name = \"Я\"}\nnew Row List rows = [row]\nnew Row saved = rows[0]\noutput(saved.name)",
        &["3|2", "Я"],
    );
}

#[test]
fn nested_reads_do_not_copy_rows_or_allocate_per_element() {
    for size in [1, 64, 1024] {
        let source = format!(
            "fn sum_row(view Int List List matrix) returns Int {{ new Int sum = 0\nnew Int i = 0\nwhile i < len(matrix[0]) {{ sum = sum + matrix[0][i]\ni++ }}\nreturn sum }}\nnew Int List row = []\nnew Int i = 0\nwhile i < {size} {{ row.push(1)\ni++ }}\nnew Int List List matrix = [row]\noutput(sum_row(view matrix))"
        );
        let c = generate(&source).unwrap();
        let read = &c[c
            .find("bool __sku_0(const")
            .unwrap_or_else(|| c.find("bool __sku_0(").unwrap())..];
        let read = read.split("int main(void)").next().unwrap();
        assert!(
            !read.contains("sk_unicode_pod_list_int_copy("),
            "row reads copied the backing"
        );
        let mut c = c.replace(
            "static void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
            "static bool sk_test_reading;\nstatic void *sk_unicode_memory_allocate(void *context, size_t bytes) {\nif (sk_test_reading) abort();",
        );
        let body = c.find("*__sku_out) {\n").unwrap() + "*__sku_out) {\n".len();
        c.insert_str(body, "sk_test_reading = true;\n");
        c = c.replace(
            "*__sku_out = __sku_",
            "sk_test_reading = false; *__sku_out = __sku_",
        );
        run_c(&c, &[&size.to_string()]);
        run(&source, &[&size.to_string()]);
    }
}

#[test]
fn indexed_values_survive_later_argument_mutation_and_reallocation() {
    run(
        r#"
fn change(edit Int List List rows) returns Int { rows[0] = [9]
rows.push([8])
rows.push([7])
rows.push([6])
return 0 }
fn first(view Int List row, Int ignored) returns Int { return row[0] }
fn keep(Int List row, Int ignored) returns Int { return row[0] }
new Int List List rows = [[1,2]]
output(rows[0][change(edit rows)])
rows[0] = [3,4]
output(keep(rows[0], change(edit rows)))
output(rows[0][0])
"#,
        &["1", "3", "9"],
    );
}

#[test]
fn region_aggregate_copies_and_cleanup_survive_clear_and_growth() {
    run(
        r#"
struct Row { Text name Int List numbers }
fn build(Memory arena) returns Row List {
    place in arena {
        new Row List rows = [{name = concat("Я", "🙂"), numbers = [1,2]}]
        rows.push({name = "中", numbers = [3]})
        return rows
    }
}
Memory arena = memory(128b, allow grow)
new Row List saved = []
saved = build(arena)
arena.reset()
new Row value = saved[0]
output(value.name, "|", value.numbers[1])
place in arena {
    new Row List rows = [{name = "A", numbers = [1,2,3]}]
    rows.push({name = "B", numbers = [4,5,6]})
}
arena.reset()
output("cleared")
"#,
        &["Я🙂|2", "cleared"],
    );
}

#[test]
fn list_set_push_self_assignment_and_pop_failure_keep_live_values() {
    run(
        r#"
new Text List List rows = [["Я"],["🙂"]]
rows[0] = rows[0]
rows.push(rows[0])
rows = rows
new Text List value = ["old"]
value = rows.pop() on error { return 1 }
output(value[0])
value = rows.pop() on error { return 2 }
value = rows.pop() on error { return 3 }
value = rows.pop() on error { output("empty") }
output(value[0], "|", len(rows))
"#,
        &["Я", "empty", "Я|0"],
    );
}

#[test]
fn nested_lists_copy_return_and_pop_without_shared_mutation() {
    run(
        r#"
fn make() returns Text List List { return [["Я","🙂"], ["A"]] }
new Text List List lists = make()
new Text List List saved = lists
new Text List first = lists[0]
first[0] = "中"
lists[0] = first
lists.push(["B"])
new Text List tail = ["old"]
tail = lists.pop() on error { return 1 }
output(tail[0], "|", len(lists))
first = saved[0]
output(first[0], "|", first[1])
new Int List List matrix = [[1,2],[3]]
new Int List row = matrix[0]
row[0] = 9
matrix[0] = row
iterate matrix as values { output(values[0]) }
"#,
        &["B|2", "Я|🙂", "9", "3"],
    );
}

#[test]
fn record_list_tasks_and_nested_list_channels_use_owned_snapshots() {
    run(
        r#"
struct Row { Text name }
fn worker(Row List rows) returns Row List { rows[0] = {name = "🙂"}
return rows }
new Row List rows = [{name = "Я"}]
Task(Row List) task = run worker(rows)
rows[0] = {name = "A"}
new Row List result = wait task
Channel(Row List) channel_rows = channel(1)
channel_rows.send(result)
result[0] = {name = "B"}
new Row List received = channel_rows.receive()
channel_rows.close()
new Row row = received[0]
output(row.name)
Channel(Int List List) channel_lists = channel(1)
new Int List List matrix = [[1,2]]
channel_lists.send(matrix)
matrix[0] = [9]
new Int List List copy = channel_lists.receive()
channel_lists.close()
new Int List values = copy[0]
output(values[0], "|", values[1])
"#,
        &["🙂", "1|2"],
    );
}

#[test]
fn nested_list_types_are_preserved_in_fields_parameters_and_returns() {
    let source = "struct Table { Int List List rows }\nfn copy(Table table, view Int List List rows) returns Int List List { return rows }\nnew Table table = {rows = [[1]]}\nnew Int List List result = copy(table, view table.rows)\noutput(len(result))";
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap();
    let v01::ast_nodes::Statement::StructDecl { fields, .. } = &program.statements[0] else {
        panic!()
    };
    assert_eq!(fields[0].field_type, "Int List List");
    assert_eq!(fields[0].name, "rows");
    run(source, &["1"]);
}

#[test]
fn indirect_tree_layouts_copy_through_tasks_and_channels_without_type_recursion() {
    run(
        r#"
struct Node { Text name Node List children }
fn worker(Node node) returns Node { node.name = "worker"
return node }
new Node leaf = {name = "Я", children = []}
new Node tree = {name = "root", children = [leaf]}
Task(Node) task = run worker(tree)
new Node result = wait task
Channel(Node) nodes = channel(1)
nodes.send(result)
result.children = []
new Node copy = nodes.receive()
nodes.close()
new Node child = copy.children[0]
output(copy.name, "|", child.name, "|", len(tree.children), "|", len(result.children))
"#,
        &["worker|Я|1|0"],
    );
}

#[test]
fn unused_nested_geometry_signatures_emit_leaf_declarations() {
    run(
        "struct Table { Color List List colors Rect List List boxes }\nfn count(view FileMode List List modes) returns Int { return len(modes) }\noutput(\"ok\")",
        &["ok"],
    );
}

#[test]
fn nested_lists_do_not_bypass_type_readonly_resource_or_clear_rules() {
    for source in [
        "new Int List List values = [[1]]\nvalues[0] = [true]",
        "fn change(view Int List List values) { values[0] = [1] }",
        "constant Int List List values = [[1]]\nvalues.push([2])",
        "struct Row { Int value }\nnew Row List rows = [1]",
        "struct Row { File file }\nChannel(Row List) messages = channel(1)",
        "struct Node { Node List children Memory arena }\nChannel(Node) messages = channel(1)",
        "new matrix = [[1]]",
        "fn make(Memory arena) returns Int List List { place in arena { return [[1]] } }\nMemory arena = memory(2kb)\nnew Int List List values = make(arena)\narena.reset()\noutput(values[0][0])",
    ] {
        let error = match generate(source) {
            Err(error) => error,
            Ok(_) => panic!("invalid source must be rejected: {source}"),
        };
        assert!(error.contains("SC-SEM-"), "{error}\n{source}");
    }
}

#[test]
fn aggregate_helpers_unwind_partial_oom_and_preserve_copy_set_pop_targets() {
    let c = generate("struct Row { Text name Int List numbers }\nfn count(view Row List rows) returns Int { return len(rows) }").unwrap();
    let prefix = c[..c.find("int main(void)").unwrap()].replace(
        "static void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
        "static size_t sk_test_budget = SIZE_MAX;\nstatic void *sk_unicode_memory_allocate(void *context, size_t bytes) {\nif (!sk_test_budget) { if (context) ((SkMemoryRegion*)context)->failed = true; return NULL; } if (sk_test_budget != SIZE_MAX) --sk_test_budget;",
    );
    let c = format!(
        r#"{prefix}
#define CHECK(expr) do {{ if (!(expr)) {{ fprintf(stderr,"failed: %s\n",#expr); return 1; }} }} while(0)
int main(void) {{
    SkUnicodeRecord_0 row = sk_unicode_record_0_empty(NULL);
    CHECK(sk_unicode_binding_assign_utf8(&row.name,(const unsigned char*)"abc",3,SIZE_MAX,NULL));
    SkInt number = 7;
    CHECK(sk_unicode_pod_list_int_push(&row.numbers,&number,NULL));
    SkUnicodeAggregateList_0 source = sk_unicode_aggregate_list_0_empty(NULL);
    SkUnicodeAggregateList_0 target = sk_unicode_aggregate_list_0_empty(NULL);
    for (size_t i=0;i<4;++i) CHECK(sk_unicode_aggregate_list_0_push(&source,&row,NULL));
    CHECK(sk_unicode_aggregate_list_0_push(&target,&row,NULL));
    SkUnicodeRecord_0 *old = target.data;
    const SkUnicodeTextBlock *old_name = old[0].name.value.block;
    SkInt *old_numbers = old[0].numbers.data;
    for (size_t budget=0;budget<9;++budget) {{
        sk_test_budget = budget;
        CHECK(!sk_unicode_aggregate_list_0_copy(&target,&source,NULL));
        CHECK(target.data == old && target.length == 1);
        CHECK(target.data[0].name.value.block == old_name && target.data[0].numbers.data == old_numbers);
        CHECK(source.length == 4 && source.data[0].numbers.data[0] == 7);
    }}
    for (size_t budget=0;budget<2;++budget) {{
        sk_test_budget=budget;
        CHECK(!sk_unicode_aggregate_list_0_set(&target,0,&row,NULL));
        CHECK(target.data==old && target.data[0].name.value.block==old_name && target.data[0].numbers.data==old_numbers);
    }}
    SkUnicodeRecord_0 *slots = source.data;
    for (size_t budget=0;budget<3;++budget) {{
        sk_test_budget=budget;
        CHECK(!sk_unicode_aggregate_list_0_push(&source,&source.data[0],NULL));
        CHECK(source.length==4 && source.data==slots && source.data[0].numbers.data[0]==7);
    }}
    sk_test_budget=SIZE_MAX;
    CHECK(sk_unicode_aggregate_list_0_push(&source,&source.data[0],NULL));
    CHECK(source.length==5 && source.data[4].numbers.data[0]==7);
    SkMemoryRegion region;
    CHECK(sk_mem_region_init(&region,4096,false));
    SkUnicodeRecord_0 regional = sk_unicode_record_0_empty(&region);
    CHECK(sk_unicode_record_0_copy(&regional,&row));
    const SkUnicodeTextBlock *regional_name=regional.name.value.block;
    SkInt *regional_numbers=regional.numbers.data;
    for(size_t budget=0;budget<2;++budget) {{
        sk_test_budget=budget;
        CHECK(!sk_unicode_aggregate_list_0_pop(&source,&regional,NULL));
        CHECK(source.length==5 && regional.name.value.block==regional_name && regional.numbers.data==regional_numbers);
        sk_mem_clear_failure(&region);
    }}
    sk_test_budget=SIZE_MAX;
    CHECK(sk_unicode_aggregate_list_0_pop(&source,&regional,NULL));
    CHECK(source.length==4 && regional.numbers.data[0]==7);
    sk_unicode_record_0_drop(&regional); sk_mem_region_destroy(&region);
    sk_unicode_aggregate_list_0_drop(&target); sk_unicode_aggregate_list_0_drop(&source);
    sk_unicode_record_0_drop(&row);
    puts("ok"); return 0;
}}
"#
    );
    run_c(&c, &["ok"]);
}

#[test]
fn region_list_destructors_do_not_traverse_cleared_or_destroyed_backing() {
    let c = generate("struct Row { Int List numbers }\nfn count(view Row List rows) returns Int { return len(rows) }").unwrap();
    let prefix = &c[..c.find("int main(void)").unwrap()];
    let c = format!(
        r#"{prefix}
int main(void) {{
    SkMemoryRegion region;
    if (!sk_mem_region_init(&region,32,true)) return 1;
    SkUnicodeAggregateList_0 list = sk_unicode_aggregate_list_0_empty(&region);
    SkUnicodeRecord_0 row = sk_unicode_record_0_empty(&region);
    SkInt number=7;
    if (!sk_unicode_pod_list_int_push(&row.numbers,&number,NULL)) return 2;
    for(size_t i=0;i<32;++i) if(!sk_unicode_aggregate_list_0_push(&list,&row,NULL)) return 3;
    sk_mem_region_clear(&region);
    sk_mem_region_destroy(&region);
    sk_unicode_aggregate_list_0_drop(&list);
    if(list.data || list.length || list.capacity) return 4;
    puts("ok"); return 0;
}}
"#
    );
    run_c(&c, &["ok"]);
}

#[test]
fn pop_into_ancestor_owner_detaches_child_before_replacing_parent() {
    run(
        r#"
struct Node { Text name Node List children }
new Node leaf = {name = "leaf", children = []}
new Node branch = {name = "branch", children = [leaf]}
new Node tree = {name = "root", children = [leaf, branch]}
tree = tree.children.pop() on error { return 1 }
output(tree.name, "|", len(tree.children))
tree = tree.children.pop() on error { return 2 }
output(tree.name, "|", len(tree.children))
tree = tree.children.pop() on error { output("empty") }
output(tree.name)
"#,
        &["branch|1", "leaf|0", "empty", "leaf"],
    );
}

#[test]
fn record_list_queue_drops_unread_snapshots_and_refuses_full_send_without_aliasing() {
    run(
        r#"
struct Row { Text name Int List numbers }
new Row List rows = [{name = concat("Я", "🙂"), numbers = [1,2]}]
if true {
    Channel(Row List) messages = channel(1)
    messages.send(rows)
    output(messages.try_send(rows))
    rows[0] = {name = "changed", numbers = [9]}
    messages.close()
}
new Row row = rows[0]
output(row.name, "|", row.numbers[0])
if true {
    Channel(Text List List) messages = channel(1)
    new Text List List parts = [[concat("A", "B")]]
    messages.send(parts)
}
"#,
        &["false", "changed|9"],
    );
}
