mod support;

#[test]
fn field_and_canvas_literal_reproducers_compile_and_run() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let sources = [
        (
            include_str!("../docs/repros/struct-field-literal.skd"),
            Some("42"),
        ),
        (
            include_str!("../docs/repros/canvas-inline-vector.skd"),
            None,
        ),
    ];
    for flags in [vec![], vec!["-O2"]] {
        for (source, expected) in sources {
            for source in [
                source.to_string(),
                v01::formatter::format_source(source).unwrap(),
            ] {
                let workspace = support::Workspace::new();
                let c = support::generate(&source);
                assert!(!c.contains("item.leaf = {"));
                assert!(!c.contains("sk_canvas_pixel(&frame, {"));
                let exe = support::build(&cc, &c, &workspace.0, &flags)
                    .expect("typed compound literal C");
                let output = support::execute(&exe, &workspace.0, &[], "");
                assert!(
                    output.status.success(),
                    "{}",
                    String::from_utf8_lossy(&output.stderr)
                );
                if let Some(expected) = expected {
                    support::assert_lines(&output, &[expected]);
                }
            }
        }
    }
}

#[test]
fn scalar_struct_function_method_and_edit_field_literals_are_typed() {
    let source = r#"
struct Leaf { Int value }
struct Container {
    Leaf leaf
    fn get(Leaf other) returns Int { return other.value }
}
fn leaf_value(Leaf item) returns Int { return item.value }
fn update(edit Container item) { item.leaf = {value = 23} }
new Container item = {leaf = {value = 0}}
update(edit item)
new Leaf result = item.leaf
output(result.value)
output(leaf_value({value = 17}))
output(item.get({value = 19}))
"#;
    let Some(cc) = support::compiler() else {
        return;
    };
    for flags in [vec![], vec!["-O2"]] {
        let workspace = support::Workspace::new();
        let c = support::generate(&v01::formatter::format_source(source).unwrap());
        let exe =
            support::build(&cc, &c, &workspace.0, &flags).expect("scalar contextual literals");
        support::assert_lines(
            &support::execute(&exe, &workspace.0, &[], ""),
            &["23", "17", "19"],
        );
    }
}

#[test]
fn inline_canvas_vectors_match_named_bindings() {
    let source = r#"
Canvas a = canvas(8, 8)
Canvas b = canvas(8, 8)
new Vec2 origin = {x = 1.0, y = 1.0}
new Vec2 end = {x = 6.0, y = 6.0}
a.pixel({x = 1.0, y = 1.0}, Color.terminal_white)
b.pixel(origin, Color.terminal_white)
a.line({x = 1.0, y = 1.0}, {x = 6.0, y = 6.0}, Color.terminal_white)
b.line(origin, end, Color.terminal_white)
a.circle({x = 1.0, y = 1.0}, 1.0, Color.terminal_white)
b.circle(origin, 1.0, Color.terminal_white)
a.fill_circle({x = 1.0, y = 1.0}, 1.0, Color.terminal_white)
b.fill_circle(origin, 1.0, Color.terminal_white)
output(a.checksum() == b.checksum())
"#;
    let Some(cc) = support::compiler() else {
        return;
    };
    for flags in [vec![], vec!["-O2"]] {
        let workspace = support::Workspace::new();
        let c = support::generate(source);
        let exe = support::build(&cc, &c, &workspace.0, &flags).expect("Canvas literal args");
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["true"]);
    }
}
