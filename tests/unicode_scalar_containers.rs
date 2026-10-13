mod support;
fn generate(source: &str) -> Result<String, String> {
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap();
    v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
        .map(|output| output.c_code)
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
        )
        .replace(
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

#[test]
fn symbol_list_oom_copy_preserves_both_live_values() {
    let c = generate(
        r#"
danger fn copy(Symbol List values) returns Symbol List { return values }
new Symbol List source = ["Я", "🙂"]
new Symbol List target = ["A"]
target = copy(source) on error { output("caught") }
output(target[0], "|", source[0], "|", source[1])
"#,
    )
    .unwrap();
    let c=c.replace("SkUnicodePodList_symbol fresh = sk_unicode_pod_list_symbol_empty(target->region);", "return false; SkUnicodePodList_symbol fresh = sk_unicode_pod_list_symbol_empty(target->region);");
    let c = support::check_heap_allocations_at_exit(&c);
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        support::assert_lines(
            &support::execute(&exe, &workspace.0, &[], ""),
            &["caught", "A|Я|🙂"],
        );
    }
}

#[test]
fn symbol_and_char_element_access_has_no_hidden_allocation_or_decode() {
    for (ty, value, expected) in [("Symbol", "\"Я\"", "1071"), ("Char", "'A'", "A")] {
        for size in [1, 64, 1024] {
            let source = format!(
                "new {ty} List values = []\nnew Int count = 0\nwhile count < {size} {{ values.push({value})\ncount++ }}\nnew {ty} saved = {value}\ncount = 0\nwhile count < 100 {{ saved = values[0]\nvalues[0] = saved\ncount++ }}\noutput({})",
                if ty == "Symbol" {
                    "symbol_code(saved)"
                } else {
                    "saved"
                }
            );
            let c = generate(&source).unwrap();
            let main = &c[c.find("int main(void)").unwrap()..];
            assert!(
                !main.contains("sk_utf8_at")
                    && !main.contains("sk_utf8_decode")
                    && !main.contains("sk_unicode_binding_copy")
            );
            run(&source, &[expected]);
        }
    }
}

#[test]
fn empty_visual_lists_and_unused_fields_have_required_declarations() {
    run(
        "struct Empty { Color List colors Rect List bounds }\nnew Color List colors = []\nnew Rect List boxes = []\noutput(len(colors), \"|\", len(boxes))",
        &["0|0"],
    );
}

#[test]
fn symbol_lists_cross_tasks_and_channels_as_independent_arrays() {
    run(
        r#"
fn rotate(Symbol List symbols) returns Symbol List { symbols[0] = "中"
symbols.push("🙂")
return symbols }
new Symbol List original = ["Я", "A"]
Task(Symbol List) task = run rotate(original)
original[0] = "B"
new Symbol List result = wait task
Channel(Symbol List) messages = channel(1)
messages.send(result)
result[0] = "C"
new Symbol List received = messages.receive()
messages.close()
output(received[0], "|", received[2], "|", original[0], "|", result[0])
"#,
        &["中|🙂|B|C"],
    );
}

#[test]
fn visual_lists_have_owned_results_fields_and_channel_snapshots() {
    run(
        r#"
struct Scene { Color List colors Rect List boxes }
fn make() returns Scene {
    new Scene scene = {colors = [Color.terminal_blue], boxes = [rect(1, 2, 3, 4)]}
    return scene
}
fn worker(Scene scene) returns Scene { scene.colors[0] = Color.red
return scene }
new Scene scene = make()
Task(Scene) task = run worker(scene)
new Scene result = wait task
Channel(Scene) messages = channel(1)
messages.send(result)
result.boxes[0] = rect(5, 6, 7, 8)
new Scene received = messages.receive()
messages.close()
output(scene.colors[0] == Color.terminal_blue, "|", received.colors[0] == Color.red, "|", received.boxes[0] == rect(1, 2, 3, 4))
"#,
        &["true|true|true"],
    );
}

#[test]
fn new_pod_region_results_copy_before_clear_and_keep_scalar_values() {
    run(
        r#"
fn make(Memory arena) returns Symbol List {
    place in arena {
        new Symbol List values = ["Я", "🙂"]
        return values
    }
}
Memory arena = memory(2kb)
new Symbol List saved = []
saved = make(arena)
arena.clear()
output(saved[0], "|", saved[1])
new Char List bytes = ['A']
new Char value = 'X'
value = bytes.pop() on error { return 1 }
value = bytes.pop() on error { output("empty") }
output(value)
"#,
        &["Я|🙂", "empty", "A"],
    );
}

#[test]
fn char_literal_policy_and_no_implicit_symbol_conversions_are_preserved() {
    let tokens = v01::lexer::lex("new Char byte = 'Я'").unwrap();
    let error = v01::parser::parse_program(&tokens).unwrap_err();
    assert!(
        error.contains("SC-PARSE-221") && error.contains("ASCII"),
        "{error}"
    );
    for source in [
        "new Char value = 'A'\nnew Symbol symbol = value",
        "new Char value = 'A'\noutput(symbol_text(value))",
        "new Symbol symbol = \"Я\"\nnew Char value = symbol",
    ] {
        assert!(generate(source).unwrap_err().contains("SC-SEM-"));
    }
}

#[test]
fn symbol_and_char_lists_keep_distinct_scalar_and_byte_contracts() {
    run(
        r#"
new Symbol List symbols = ["Я", "🙂", "\0"]
new Symbol List saved = symbols
symbols[0] = "A"
symbols.push("中")
iterate saved as value { output(symbol_code(value)) }
new Symbol last = "?"
last = symbols.pop() on error { return 1 }
output(last, "|", len(symbols), "|", symbols[0])
new Char List bytes = ['A', '\0', 'B']
new Char List copied = bytes
bytes[0] = 'C'
bytes.push('D')
new Char tail = '?'
tail = bytes.pop() on error { return 2 }
output(copied[0], "|", copied[1], "|", copied[2], "|", tail)
"#,
        &["1071", "128578", "0", "中|3|A", "A|\0|B|D"],
    );
}

#[test]
fn color_and_rect_lists_support_values_copy_edit_and_geometry_use() {
    run(
        r#"
fn alter(edit Color List colors) { colors[0] = Color.red }
new Color List colors = [Color.blue, color_hex("22aa44", 255)]
new Color List saved = colors
alter(edit colors)
colors.push(Color.white)
new Color tail = Color.black
tail = colors.pop() on error { return 1 }
output(saved[0] == Color.blue, "|", colors[0] == Color.red, "|", tail == Color.white)
new Rect List boxes = [rect(1, 2, 3, 4)]
new Rect List original = boxes
boxes[0] = rect(5, 6, 7, 8)
boxes.push(rect(9, 10, 11, 12))
new Rect last = rect(0, 0, 0, 0)
last = boxes.pop() on error { return 2 }
output(original[0] == rect(1, 2, 3, 4), "|", last == rect(9, 10, 11, 12))
"#,
        &["true|true|true", "true|true"],
    );
}

#[test]
fn char_values_cross_function_record_task_and_channel_boundaries() {
    run(
        r#"
struct Data { Char value Char List bytes }
fn first(view Char List bytes) returns Char { return bytes[0] }
fn worker(Char value, Char List bytes) returns Char List { bytes[0] = value
return bytes }
new Data data = {value = 'Z', bytes = ['A', 'B']}
Task(Char List) task = run worker(data.value, data.bytes)
data.bytes[0] = 'C'
new Char List result = wait task
Channel(Char) values = channel(1)
values.send(first(view result))
new Char value = values.receive()
values.close()
output(value, "|", data.bytes[0], "|", result[1])
"#,
        &["Z|C|B"],
    );
}

#[test]
fn new_pod_lists_have_coded_rejection_of_mixed_or_invalid_values() {
    for source in [
        "new Symbol List values = [\"ab\"]",
        "new Symbol List values = ['A']",
        "new Char List values = [\"A\"]",
        "new Symbol symbol = 'A'",
        "new Char byte = \"A\"",
        "new Color List values = [1]",
        "new Rect List values = [Color.red]",
    ] {
        let error = generate(source).unwrap_err();
        assert!(error.contains("SC-SEM-"), "{error}\n{source}");
    }
}
