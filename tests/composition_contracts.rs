mod support;

fn run(source: &str, expected: &[&str], input: &str, poison: bool) {
    let Some(cc) = support::compiler() else {
        return;
    };
    let c = support::generate(source);
    let c = if poison {
        support::poison_freed_text(&c)
    } else {
        c
    };
    for flags in [vec![], vec!["-O2"]] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &flags)
            .unwrap_or_else(|error| panic!("{error}\n{source}"));
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], input), expected);
    }
}

#[test]
fn e2e_list_methods_and_indexed_stores_cover_scalar_families() {
    for (ty, first, second, zero) in [
        ("i8", "-128", "127", "0"),
        ("i16", "-32768", "32767", "0"),
        ("i32", "-123", "2147483647", "0"),
        ("i64", "-123", "9223372036854775807", "0"),
        ("u8", "0", "255", "0"),
        ("u16", "0", "65535", "0"),
        ("u32", "0", "4294967295", "0"),
        ("u64", "0", "9223372036854775807", "0"),
        ("f32", "-1.5", "2.25", "0.0"),
        ("f64", "-1.5", "2.25", "0.0"),
        ("Bool", "false", "true", "false"),
        ("Char", "'a'", "'z'", "'x'"),
        ("Text", "\"first\"", "\"second\"", "\"\""),
        ("Path", "\"first\"", "\"second\"", "\"\""),
        ("Duration", "1ns", "1min", "0ns"),
        ("ByteSize", "1b", "1tb", "0kb"),
        ("Angle", "0deg", "90deg", "0deg"),
    ] {
        let source = format!(
            "new {ty} first = {first}\nnew {ty} second = {second}\nnew {ty} List values = [first, second]\nvalues[0] = second\nnew {ty} saved = values[0]\noutput(saved == second)\nvalues.push(first)\nnew {ty} popped = {zero}\npopped = values.pop() on error {{ output(false) }}\noutput(popped == first)\noutput(len(values) == 2)\n"
        );
        if matches!(ty, "Text" | "Path") {
            // KR-014 keeps Text/Path pop in the explicitly failing reproducer suite.
            let source = format!(
                "new {ty} first = {first}\nnew {ty} second = {second}\nnew {ty} List values = [first, second]\nvalues[0] = second\nnew {ty} saved = values[0]\noutput(saved == second)\nvalues.push(first)\noutput(len(values) == 3)\n"
            );
            run(&source, &["true", "true"], "", true);
        } else {
            run(&source, &["true", "true", "true"], "", true);
        }
    }
}

#[test]
fn e2e_list_operation_sequences_match_independent_rust_model() {
    let mut model: Vec<i32> = Vec::new();
    let mut source = String::from("new Int List values = []\nnew Int popped = 0\n");
    let mut expected = Vec::new();
    let mut seed = 0x5a17_u32;
    for step in 0..160 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let value = (seed % 1000) as i32;
        match seed % 4 {
            0 | 1 => {
                source.push_str(&format!("values.push({value})\n"));
                model.push(value);
            }
            2 if !model.is_empty() => {
                let index = (seed as usize / 4) % model.len();
                source.push_str(&format!("values[{index}] = {value}\n"));
                model[index] = value;
            }
            _ => {
                if let Some(value) = model.pop() {
                    source.push_str("popped = values.pop() on error {\noutput(\"unexpected empty\")\nreturn 1\n}\noutput(popped)\n");
                    expected.push(value.to_string());
                } else {
                    source.push_str("output(\"empty\")\n");
                    expected.push("empty".into());
                }
            }
        }
        source.push_str("output(len(values))\n");
        expected.push(model.len().to_string());
        if step % 11 == 0 && !model.is_empty() {
            source.push_str("output(values[0])\n");
            expected.push(model[0].to_string());
        }
    }
    source.push_str("iterate values as value {\noutput(value)\n}\n");
    expected.extend(model.iter().map(ToString::to_string));
    run(
        &source,
        &expected.iter().map(String::as_str).collect::<Vec<_>>(),
        "",
        false,
    );
}

#[test]
fn e2e_input_text_sorting_matches_stable_rust_sort_across_generated_data() {
    let mut words = Vec::new();
    let mut seed = 19_u32;
    for index in 0..32 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let length = (seed % 9) as usize;
        words.push(
            char::from(b'a' + (index % 26) as u8)
                .to_string()
                .repeat(length),
        );
    }
    let input = words.join("\n") + "\n";
    words.sort_by_key(String::len);
    let source = r#"
new Text List words = []
new Int count = 0
while count < 32 {
    new Text word = input("")
    words.push(word)
    count = count + 1
}
new Int sweep = 0
while sweep < len(words) {
    new Int index = 0
    while index + 1 < len(words) {
        if len(words[index + 1]) < len(words[index]) {
            new Text saved = words[index]
            words[index] = words[index + 1]
            words[index + 1] = saved
        }
        index = index + 1
    }
    sweep = sweep + 1
}
iterate words as word { output(word) }
"#;
    run(
        source,
        &words.iter().map(String::as_str).collect::<Vec<_>>(),
        &input,
        true,
    );
}

#[test]
fn e2e_text_slice_concat_comparison_and_index_boundaries() {
    run(
        r#"
new Text value = "abcde"
output(value[-1] == '\0')
output(value[5] == '\0')
output(value[0] == 'a')
new Text suffix = slice(value, 3, 100)
new Text prefix = slice(value, -100, 2)
new Text combined = concat(prefix, suffix)
output(combined == "abde")
output(find(value, "") == 0)
output(slice(value, 4, 2) == "")
output(contains("", ""))
output(not contains("", "a"))
"#,
        &[
            "true", "true", "true", "true", "true", "true", "true", "true",
        ],
        "",
        true,
    );
}

#[test]
fn e2e_short_circuiting_and_evaluation_order_across_functions() {
    run(
        r#"
fn probe() returns Bool {
    output("probe")
    return true
}

output(false and probe())
output(true or probe())
output(true and probe())
output(false or probe())
"#,
        &["false", "true", "probe", "true", "probe", "true"],
        "",
        false,
    );
}

#[test]
fn e2e_allocation_observer_accepts_balanced_text_and_top_level_list_cleanup() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let c = support::generate(
        "new Text text = concat(\"a\", \"b\")\nnew Text List words = [text]\nwords[0] = \"replacement\"\nnew Int List values = [1, 2]\noutput(len(values))\n",
    );
    let c = support::check_heap_allocations_at_exit(&c);
    let workspace = support::Workspace::new();
    let exe = support::build(&cc, &c, &workspace.0, &[]).unwrap_or_else(|error| panic!("{error}"));
    support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["2"]);
}

#[test]
fn e2e_specialized_values_cross_list_task_channel_and_math_boundaries() {
    run(
        r#"
fn calculate() returns Vec3 {
    return {x = 3.0, y = 4.0, z = 0.0}
}
Task(Vec3) task = run calculate()
new Vec3 computed = wait task
new Vec3 List vectors = [computed]
vectors[0] = normalize(computed)
new Vec3 unit = vectors[0]
Channel(Vec3) messages = channel(1)
messages.send(unit)
new Vec3 received = messages.receive()
output(abs(length(received) - 1.0) < 0.0001)
messages.close()
new Duration List budgets = [1ns, 1ms]
budgets[0] = 2us
new Duration budget = budgets[0]
output(as_nanoseconds(budget) == 2000)
new ByteSize List sizes = [1b, 1kb]
sizes[0] = 1mb
new ByteSize size = sizes[0]
output(as_bytes(size) == 1048576)
new Angle List headings = [0deg]
headings[0] = atan2(received.y, received.x)
new Angle heading = headings[0]
output(abs(sin(heading) - 0.8) < 0.0001)
"#,
        &["true", "true", "true", "true"],
        "",
        false,
    );
}
