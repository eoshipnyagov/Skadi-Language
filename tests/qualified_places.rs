mod support;

fn generate(source: &str) -> Result<String, String> {
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap();
    v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
        .map(|result| result.c_code)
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
        let c = support::check_heap_allocations_at_exit(
            &generate(&source).unwrap_or_else(|error| panic!("{error}\n{source}")),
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

#[test]
fn checked_field_oom_does_not_replace_the_existing_owner() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let c=generate(r#"
struct Data { Text value u8 List bytes }
new Data data = {value = "old", bytes = [208, 175]}
data.value = text_from_utf8(data.bytes) on error { output("caught") }
output(data.value)
"#).unwrap()
    .replace("SkUtf8Info info; SkUtf8Error utf8;","test_fail = true; SkUtf8Info info; SkUtf8Error utf8;")
    .replace("static void *sk_unicode_memory_allocate(void *context, size_t bytes) {","static bool test_fail;\nstatic void *sk_unicode_memory_allocate(void *context, size_t bytes) {")
    .replace("void *allocation = sk_alloc_bytes_in(region, bytes);","if (test_fail) return NULL; void *allocation = sk_alloc_bytes_in(region, bytes);");
    let c = support::check_heap_allocations_at_exit(&c);
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        support::assert_lines(
            &support::execute(&exe, &workspace.0, &[], ""),
            &["caught", "old"],
        );
    }
}

#[test]
fn qualified_paths_keep_backend_reserved_identifiers_segmentwise() {
    run(
        r#"
struct Inner { Text value Int List _values }
struct Data { Inner sk_inner }
fn modify(edit Int List values) { values[0] = 42 }
new Data _data = {sk_inner = {value = "old", _values = [1]}}
_data.sk_inner._values[0] = 7
modify(edit _data.sk_inner._values)
_data.sk_inner.value = input("") on error { _data.sk_inner.value = "failed" }
output(_data.sk_inner._values[0], "|", _data.sk_inner.value)
"#,
        &["42|failed"],
    );
}

#[test]
fn qualified_index_and_rhs_effects_execute_once_and_use_current_field_storage() {
    run(
        r#"
struct Data { Int List items Int visits }
fn position(edit Data data) returns Int { data.visits++
return 0 }
fn replacement(edit Data data) returns Int { data.visits++
data.items = [7, 8]
return 42 }
new Data data = {items = [1], visits = 0}
data.items[position(edit data)] = replacement(edit data)
data.visits += 1
data.visits--
output(data.items[0], "|", data.items[1], "|", data.visits)
"#,
        &["42|8|2"],
    );
}

#[test]
fn qualified_index_bounds_fail_before_storage_access() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let c = support::check_heap_allocations_at_exit(
        &generate(
            "struct Data { Int List items }\nnew Data data = {items = [1]}\ndata.items[1] = 2",
        )
        .unwrap(),
    );
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        let output = support::execute(&exe, &workspace.0, &[], "");
        assert!(
            !output.status.success()
                && String::from_utf8_lossy(&output.stderr).contains("SC-RT-351"),
            "{output:?}"
        );
    }
}

#[test]
fn qualified_borrow_read_does_not_copy_the_record_or_list() {
    let source = r#"
struct Data { Int List items }
fn first(view Int List items) returns Int { return items[0] }
new Data data = {items = [42]}
output(first(view data.items))
"#;
    let c = generate(source).unwrap();
    let main = &c[c.find("int main(void)").unwrap()..];
    assert!(!main.contains("sk_unicode_pod_list_int_copy("));
    run(source, &["42"]);
}

#[test]
fn mutating_nested_receiver_is_not_allowed_through_view_or_constant() {
    for binding in [
        "constant Outer data = {inner = {items = [1]}}\ndata.inner.update()",
        "fn mutate(view Outer data) { data.inner.update() }",
    ] {
        let source = format!(
            "struct Inner {{ Int List items\nfn update() {{ my.items[0] = 42 }} }}\nstruct Outer {{ Inner inner }}\n{binding}"
        );
        let error = generate(&source).unwrap_err();
        assert!(
            error.contains("SC-SEM-040") && error.contains("mutating"),
            "{error}"
        );
    }
}

#[test]
fn methods_can_mutate_my_fields_and_nested_receivers_without_copying() {
    run(
        r#"
struct Inner {
    Int List items
    fn update() { my.items[0] = 42 }
    fn first() returns Int { return my.items[0] }
}
struct Outer {
    Inner inner
    fn update() { my.inner.update() }
    fn first() returns Int { return my.inner.first() }
}
fn inspect_first(view Outer data) returns Int { return data.first() }
new Outer data = {inner = {items = [1]}}
data.update()
output(data.inner.items[0])
data.inner.update()
output(inspect_first(view data))
"#,
        &["42", "42"],
    );
}

#[test]
fn checked_fields_preserve_previous_values_and_destination_allocator() {
    run(
        r#"
label ErrorCode { Ok = 0
Bad = 1 }
danger fn make() returns Text { return "new" }
danger fn fail() returns Text { return error Bad }
struct Data { Text value i64 number }
new Data data = {value = "old", number = 7}
data.value = fail() on error { output("caught") }
output(data.value)
data.value = make() on error { return 1 }
data.number = as_i64(3) on error { return 2 }
output(data.value, "|", data.number)
Memory arena = memory(2kb)
place in arena {
    data.value = make() on error { return 3 }
}
arena.reset()
output(data.value)
"#,
        &["caught", "old", "new|3", "new"],
    );
}

#[test]
fn field_access_after_clear_is_rejected_for_reads_writes_and_borrows() {
    let factory = r#"
struct Data { Text List values }
fn make(Memory arena) returns Data {
    place in arena {
        new Data data = {values = ["old"]}
        return data
    }
}
fn use(view Text List values) { output(values[0]) }
Memory arena = memory(2kb)
new Data data = make(arena)
arena.reset()
"#;
    for statement in [
        "output(data.values[0])",
        "data.values[0] = \"new\"",
        "use(view data.values)",
        "data.values.push(\"new\")",
    ] {
        let error = generate(&format!("{factory}\n{statement}")).unwrap_err();
        assert!(
            error.contains("SC-SEM-061") && error.contains("clear"),
            "{error}"
        );
    }
}

#[test]
fn field_bounds_wrong_types_and_private_nested_fields_are_coded() {
    for source in [
        "struct Data { Int value }\nnew Data data = {value = 0}\ndata.value[0] = 1",
        "struct Data { Int List values }\nnew Data data = {values = [0]}\ndata.values[true] = 1",
        "struct Data { Int List values }\nnew Data data = {values = [0]}\ndata.values[0] = \"wrong\"",
        "struct Data { Text value }\nnew Data data = {value = \"old\"}\ndata.value = symbol_from_code(65) on error { return 1 }",
        "struct Inner { hide Int value }\nstruct Outer { Inner inner }\nnew Outer data = {inner = {value = 0}}\noutput(data.inner.value)",
        "struct Inner { Int value\ndanger fn get() returns Int { return 1 } }\nstruct Outer { hide Inner inner }\nnew Outer data = {inner = {value = 0}}\nnew Int value = 0\nvalue = data.inner.get() on error { return 1 }",
    ] {
        let error = generate(source).unwrap_err();
        assert!(error.contains("SC-SEM-"), "{error}");
    }
}

#[test]
fn field_index_borrows_and_checked_assignment_share_the_existing_owner() {
    run(
        r#"
struct Data { u8 List bytes Text text }
fn first(view u8 List bytes) returns u8 { return bytes[0] }
fn change(edit u8 List bytes) { bytes[0] = 66 }
new Data data = {bytes = text_bytes("ABC"), text = "old"}
data.bytes[0] = 65
output(first(view data.bytes))
change(edit data.bytes)
data.bytes.push(68)
data.text = text_from_utf8(data.bytes) on error { return 1 }
output(data.text, "|", data.bytes[0])
data.text = text_from_utf8([255]) on error { output("caught") }
output(data.text)
new u8 saved = 0
saved = data.bytes.pop() on error { return 2 }
output(saved, "|", len(data.bytes))
"#,
        &["65", "BBCD|66", "caught", "BBCD", "68|3"],
    );
}

#[test]
fn nested_field_reads_writes_and_borrows_keep_paths_and_types() {
    run(
        r#"
struct Inner { Text value Int List items }
struct Outer { Inner inner }
fn update(edit Int List items) { items[0] = 42 }
new Outer data = {inner = {value = "old", items = [1, 2]}}
data.inner.items[1] = 3
update(edit data.inner.items)
data.inner.value = "new"
output(data.inner.value, "|", data.inner.items[0], "|", data.inner.items[1])
"#,
        &["new|42|3"],
    );
}

#[test]
fn qualified_mutation_cannot_bypass_constant_view_or_hidden_fields() {
    for source in [
        "struct Data { Int List items }\nconstant Data data = {items = [1]}\ndata.items[0] = 2",
        "struct Data { Int List items }\nfn mutate(view Data data) { data.items[0] = 2 }",
        "struct Data { Int List items }\nfn mutate(view Data data) { data.items.push(2) }",
        "struct Data { Int List items }\nfn update(edit Int List items) { items[0] = 2 }\nfn mutate(view Data data) { update(edit data.items) }",
        "struct Data { hide Int List items }\nnew Data data = {items = [1]}\noutput(data.items[0])",
    ] {
        let error = generate(source).unwrap_err();
        assert!(
            error.contains("SC-SEM-")
                && (error.contains("view")
                    || error.contains("constant")
                    || error.contains("hidden")),
            "{error}\n{source}"
        );
    }
}
