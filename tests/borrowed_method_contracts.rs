mod support;

fn native(source: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for source in [
        source.to_string(),
        v01::formatter::format_source(source).unwrap(),
    ] {
        let c = support::generate(&source);
        for flags in [
            vec![
                "-Werror=implicit-function-declaration",
                "-Werror=incompatible-pointer-types",
                "-Werror=discarded-qualifiers",
            ],
            vec![
                "-O2",
                "-Werror=implicit-function-declaration",
                "-Werror=incompatible-pointer-types",
                "-Werror=discarded-qualifiers",
            ],
        ] {
            let workspace = support::Workspace::new();
            let exe =
                support::build(&cc, &c, &workspace.0, &flags).expect("const-correct method C");
            support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
        }
    }
}

#[test]
fn borrowed_receiver_reproducer_has_prototypes_and_no_pointer_to_pointer() {
    let source = include_str!("../docs/repros/borrowed-struct-method.skd");
    let c = support::generate(source);
    assert!(c.contains("Item_value(const Item *my, SkInt number);"));
    assert!(
        c.find("Item_value(const Item *my, SkInt number);").unwrap()
            < c.find("sk_user_fn_query(").unwrap()
    );
    assert!(c.contains("Item_value(item, 29)"));
    assert!(!c.contains("Item_value(&item, 29)"));
    native(source, &["29"]);
}

#[test]
fn edit_forwarding_and_later_self_methods_preserve_original_owner() {
    native(
        r#"
struct Counter {
    Int count
    fn next() returns Int { my.bump()
        return my.get() }
    fn get() returns Int { return my.count }
    fn bump() { my.count = my.count + 1 }
}
fn inspect(view Counter item) returns Int { return item.get() }
fn advance(edit Counter item) returns Int { return item.next() }
new Counter item = {count = 4}
output(inspect(view item))
output(advance(edit item))
output(item.count)
"#,
        &["4", "5", "5"],
    );
}

#[test]
fn readonly_text_struct_and_hidden_parameter_signatures_match_definitions() {
    native(
        r#"
label ErrorCode { Ok = 0 Failed = 1 }
struct Leaf { Int value }
struct Item {
    Text title
    fn first(Leaf leaf) returns Int { return my.later(leaf) }
    fn later(Leaf leaf) returns Int { return leaf.value }
    fn title_copy() returns Text { return my.title }
    fn total(Int List items) returns Int { return len(items) }
    fn replace(edit Text value) { value = "changed" }
    danger fn checked() returns Int { return 9 }
}
fn observe(view Item item) returns Text { return item.title_copy() }
fn checked(view Item item) returns Int {
    new Int answer = item.checked() on error { return 0 }
    return answer
}
new Item item = {title = "original"}
output(observe(view item))
output(item.first({value = 23}))
output(item.total([1, 2, 3]))
new Text text = "before"
item.replace(edit text)
output(text)
output(checked(view item))
"#,
        &["original", "23", "3", "changed", "9"],
    );
}

#[test]
fn view_and_constant_reject_direct_transitive_and_conditional_receiver_writes() {
    let methods = [
        "fn change() { my.count = 2 }",
        "fn change() { my.later() }\nfn later() { my.count = 2 }",
        "fn change() { if 1 == 1 { my.count = 2 } }",
        "danger fn change() { my.count = 2 }",
    ];
    for method in methods {
        let call = if method.starts_with("danger") {
            "item.change() on error { return 0 }"
        } else {
            "item.change()"
        };
        let source = format!(
            "label ErrorCode {{ Ok = 0 Failed = 1 }}\nstruct Item {{ Int count\n{method} }}\nfn change_value(edit Item item) {{ item.count = 3 }}\nfn observe(view Item item) {{ {call} }}\nnew Item item = {{count = 1}}"
        );
        let error = support::frontend(&source).expect_err("view cannot mutate receiver");
        assert!(
            error.contains("SC-SEM-040") && error.contains("cannot call mutating method"),
            "{error}"
        );
        let source = format!(
            "label ErrorCode {{ Ok = 0 Failed = 1 }}\nstruct Item {{ Int count\n{method} }}\nfn change_value(edit Item item) {{ item.count = 3 }}\nconstant Item item = {{count = 1}}\n{call}"
        );
        let error = support::frontend(&source).expect_err("constant cannot mutate receiver");
        assert!(
            error.contains("SC-SEM-040") && error.contains("constant binding"),
            "{error}"
        );
    }
}

#[test]
fn pure_recursive_self_methods_and_constant_receivers_are_readonly() {
    native(
        r#"
struct Item {
    Int count
    fn left(Int depth) returns Int {
        if depth > 0 { return my.right(depth - 1) }
        return my.count
    }
    fn right(Int depth) returns Int { return my.left(depth) }
}
fn observe(view Item item) returns Int { return item.left(3) }
constant Item item = {count = 17}
output(item.left(2))
output(observe(view item))
"#,
        &["17", "17"],
    );
    let error = support::frontend(
        r#"
struct Item {
    Int count
    fn left() { my.right() }
    fn right() { my.left()
        my.count = 1 }
}
fn observe(view Item item) { item.left() }
"#,
    )
    .expect_err("mutation propagates through a method cycle");
    assert!(
        error.contains("SC-SEM-040") && error.contains("mutating method"),
        "{error}"
    );
}
