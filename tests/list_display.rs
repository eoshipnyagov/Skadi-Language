mod support;
fn generate(source: &str) -> Result<String, String> {
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap())?;
    v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
        .map(|output| output.c_code)
}
fn run_c(c: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(
            &cc,
            &support::check_heap_allocations_at_exit(c),
            &workspace.0,
            &[opt],
        )
        .unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
    }
}
fn run(source: &str, expected: &[&str]) {
    for source in [
        source.to_string(),
        v01::formatter::format_source(source).unwrap(),
    ] {
        run_c(
            &generate(&source).unwrap_or_else(|error| panic!("{error}\n{source}")),
            expected,
        );
    }
}
#[test]
fn lists_are_streamed_with_nested_brackets_and_compact_elements() {
    run(
        r#"
output([], "|", [1, 2, 3], "|", [[1, 2], [], [3]])
output([true, false], "|", [1.25, 2.0])
new Angle List angles = [90deg, -45deg]
new Duration List times = [16ms, 1500us]
new ByteSize List sizes = [1kb, 1536b]
new Vec2 List points = [{x = 1.0, y = 2.0}, {x = 3.5, y = 4.0}]
output(angles, "|", times, "|", sizes, "|", points)
new i64 low = as_i64(-9223372036854775808) on error { return 1 }
new u64 high = as_u64(18446744073709551615) on error { return 2 }
new i64 List lows = [low]
new u64 List highs = [high]
output(lows, "|", highs)
"#,
        &[
            "[]|[1, 2, 3]|[[1, 2], [], [3]]",
            "[true, false]|[1.25, 2]",
            "[90deg, -45deg]|[16ms, 1.5ms]|[1kb, 1.5kb]|[(1, 2), (3.5, 4)]",
            "[-9223372036854775808]|[18446744073709551615]",
        ],
    );
}
#[test]
fn quoted_unicode_nul_and_bytes_do_not_change_top_level_text() {
    run(
        r#"
new Text List words = ["Я🙂", "", "a\0b", "\"\\\n\r\t"]
new Symbol List symbols = ["Я", "\0", "'"]
new Char List bytes = ['a', '\0', '\n']
new Path List paths = ["folder/file", "quote\"name"]
output(words)
output(symbols, "|", bytes, "|", paths)
output("not quoted")
"#,
        &[
            r#"["Я🙂", "", "a\0b", "\"\\\n\r\t"]"#,
            r#"['Я', '\0', '\'']|['a', '\0', '\n']|["folder/file", "quote\"name"]"#,
            "not quoted",
        ],
    );
}
#[test]
fn temporary_lists_side_effects_and_host_argument_order_keep_owners_alive() {
    run(
        r#"
fn make(edit Int calls) returns Text List {
    calls++
    return [concat("cat", "!"), "dog"]
}
fn change(edit Int List values) returns Int { values.push(9)
    return 7 }
new Int calls = 0
output(make(edit calls), "|", calls)
new Int List values = [1, 2]
output(values, "|", change(edit values), "|", values)
output([["a"], ["b", "c"]][1])
"#,
        &[
            r#"["cat!", "dog"]|1"#,
            "[1, 2]|7|[1, 2, 9]",
            r#"["b", "c"]"#,
        ],
    );
}
#[test]
fn existing_lists_and_indexed_rows_need_no_display_allocations_or_copies() {
    for size in [1, 64, 1024] {
        let source = format!(
            "fn show(view Text List List values) returns Int {{ output(values)\noutput(values[0])\nreturn 0 }}\nnew Text List row = []\niterate range({size}) as i {{ row.push(\"Я\") }}\nnew Text List List matrix = [row]\nshow(view matrix)"
        );
        let c = generate(&source).unwrap();
        let definition = "static void *sk_unicode_memory_allocate(void *context, size_t bytes) {";
        assert!(c.contains(definition));
        let mut c = c.replace(
            definition,
            &format!(
                "static bool sk_display_active;\n{definition}\nif (sk_display_active) abort();"
            ),
        );
        let signature = "*__sku_out) {\n";
        let body = c.find(signature).unwrap() + signature.len();
        c.insert_str(body, "sk_display_active = true;\n");
        // Returning from the display function must not keep the probe active for caller cleanup.
        let end = c[body..].find("return true;").unwrap() + body;
        c.insert_str(end, "sk_display_active = false; ");
        let row = format!("[{}]", vec!["\"Я\""; size].join(", "));
        run_c(&c, &[&format!("[{row}]"), &row]);
    }
}
#[test]
fn list_io_failure_sets_the_existing_status() {
    let c =
        generate("new Int List values = [1, 2]\nnew Int status = output(values)\nreturn status")
            .unwrap();
    let c = c.replace("if (fputc('[',stdout) == EOF)", "if (EOF == EOF)");
    let Some(cc) = support::compiler() else {
        return;
    };
    let workspace = support::Workspace::new();
    let exe = support::build(&cc, &c, &workspace.0, &["-O2"]).unwrap();
    let output = support::execute(&exe, &workspace.0, &[], "");
    assert_eq!(output.status.code(), Some(1));
}
#[test]
fn unsupported_element_types_and_to_text_list_remain_coded_errors() {
    for source in [
        "new Time List values = [now()]\noutput(values)",
        "struct Row { Int x }\nnew Row List values = [{x = 1}]\noutput(values)",
        "new Time List List values = [[]]\noutput(values)",
        "to_text([1, 2])",
    ] {
        let error = generate(source).unwrap_err();
        assert!(
            error.contains("Semantic error") && error.contains("SC-SEM-"),
            "{error}"
        );
    }
}

#[test]
fn esp_output_keeps_nested_calls_outside_the_output_lock_and_rejects_aliasing_mutation() {
    let options = v01::codegen::CodegenOptions {
        target: v01::codegen::CTarget::EspIdf,
        ..Default::default()
    };
    for (source, accepted) in [
        (
            "new Int List values = [1, 2]\noutput(values, \" done\")",
            true,
        ),
        (
            "fn change(edit Int List values) returns Int { values.push(9)\nreturn 7 }\nnew Int List values = [1, 2]\noutput(values, change(edit values))",
            false,
        ),
    ] {
        let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap();
        let result = v01::codegen::transpile_unicode_program_to_c_with_options(&program, options);
        if accepted {
            assert!(result.unwrap().c_code.contains("sk_list_output_quoted"));
        } else {
            let error = result.unwrap_err();
            assert!(
                error.contains("SC-CG-") && error.contains("separate output statements"),
                "{error}"
            );
        }
    }
}
