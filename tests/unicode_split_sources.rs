mod support;

fn generate(source: &str) -> Result<String, String> {
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap();
    v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
        .map(|output| output.c_code)
}
fn checked(c: &str) -> String {
    support::check_heap_allocations_at_exit(c)
        .replace(
            "static size_t sk_test_allocations = 0;",
            "#include <stdatomic.h>\nstatic _Atomic size_t sk_test_allocations = 0;",
        )
        .replace(
            "if (sk_test_allocations)",
            "if (sk_test_allocations || sk_temp_current || sk_text_readers || sk_mem_current())",
        )
}
fn run_c(c: &str, lines: &[&str]) {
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
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), lines);
    }
}
fn run(source: &str, lines: &[&str]) {
    run_c(
        &checked(&generate(source).unwrap_or_else(|error| panic!("{error}\n{source}"))),
        lines,
    );
}

#[test]
fn split_preserves_empty_fields_unicode_and_nul() {
    run(
        r#"
new Text List words = split(",Я,,中🙂,", ",") on error { return 1 }
output(len(words), "|", words[0], "|", words[1], "|", words[2], "|", words[3], "|", words[4])
new Text List fields = split("Я\0中\0🙂", "\0") on error { return 2 }
output(len(fields), "|", fields[0], "|", fields[1], "|", fields[2])
new Text List kept = split("a\0Я中🙂", "中") on error { return 3 }
output(len(kept[0]), "|", byte_len(kept[0]), "|", kept[0], "|", kept[1])
"#,
        &["5||Я||中🙂|", "3|Я|中|🙂", "3|4|a\0Я|🙂"],
    );
}

#[test]
fn empty_input_absent_long_separator_and_nonoverlapping_matches_are_explicit() {
    run(
        r#"
new Text List empty = split("", ",") on error { return 1 }
output(len(empty), "|", len(empty[0]))
new Text List same = split("中🙂", "中🙂") on error { return 2 }
output(len(same), "|", len(same[0]), "|", len(same[1]))
new Text List longer = split("中", "中🙂") on error { return 3 }
output(len(longer), "|", longer[0])
new Text List overlap = split("aaaaa", "aa") on error { return 4 }
output(len(overlap), "|", overlap[0], "|", overlap[1], "|", overlap[2])
new Text List whole = split("abc", "z") on error { return 5 }
output(whole[0])
"#,
        &["1|0", "2|0|0", "1|中", "3|||a", "abc"],
    );
}

#[test]
fn empty_separator_recovery_preserves_target_and_can_retry() {
    run(
        r#"
new Text List words = ["old", "value"]
words = split("Я中", "") on error { output("empty separator") }
output(len(words), "|", words[0], "|", words[1])
words = split("Я中", "中") on error { return 1 }
output(len(words), "|", words[0], "|", len(words[1]))
"#,
        &["empty separator", "2|old|value", "2|Я|0"],
    );
}

#[test]
fn value_results_slots_and_parameters_remain_independent_of_the_source() {
    run(
        r#"
fn pieces(Text text) returns Text List {
    new Text List result = split(text, "|") on error { return ["failed"] }
    return result
}
new Text text = concat("Я|", "中🙂")
new Text List words = pieces(text)
new Text saved = words[1]
new Text List copy = words
text = "changed"
words[1] = "replaced"
output(saved, "|", copy[1], "|", words[1], "|", text)
new Text popped = ""
popped = words.pop() on error { return 1 }
output(popped, "|", len(words))
"#,
        &["中🙂|中🙂|replaced|changed", "replaced|1"],
    );
}

#[test]
fn later_separator_evaluation_keeps_original_text_and_list_slot() {
    run(
        r#"
fn change(edit Text text) returns Text { text = "changed"
    return "中" }
fn replace_value(edit Text List words) returns Text { words = ["changed"]
    return "中" }
new Text text = concat("Я", "中🙂")
new Text List parts = split(text, change(edit text)) on error { return 1 }
output(parts[0], "|", parts[1], "|", text)
new Text List words = [concat("Я", "中🙂")]
parts = split(words[0], replace_value(edit words)) on error { return 2 }
output(parts[0], "|", parts[1], "|", words[0])
"#,
        &["Я|🙂|changed", "Я|🙂|changed"],
    );
}

#[test]
fn region_results_copy_to_heap_before_clear_and_survive_iteration_replacement() {
    run(
        r#"
fn pieces(Text text, Memory arena) returns Text List {
    place in arena {
        new Text List result = split(text, "|") on error { return ["failed"] }
        return result
    }
}
Memory arena = memory(8kb)
new Text List saved = []
saved = pieces("Я|中🙂", arena)
arena.reset()
iterate saved as word { saved = ["changed"]
    output(word)
    break }
output(saved[0])
"#,
        &["Я", "changed"],
    );
}

#[test]
fn split_requires_checked_text_arguments_and_a_terminating_declaration_handler() {
    for source in [
        "new Text List words = split(\"a\", \",\")",
        "output(split(\"a\", \",\"))",
        "new Text List words = split(1, \",\") on error { return 1 }",
        "new Text List words = split(\"a\", true) on error { return 1 }",
        "new Path path = \"a\"\nnew Text List words = split(path, \",\") on error { return 1 }",
        "new Text List words = split(\"a\") on error { return 1 }",
        "new Text wrong = split(\"a\", \",\") on error { return 1 }",
        "new Text List words = split(\"a\", \",\") on error { output(\"failed\") }",
    ] {
        let error = generate(source).unwrap_err();
        assert!(
            error.starts_with("Semantic error") && error.contains("SC-SEM-"),
            "{error}\n{source}"
        );
    }
}

#[test]
fn every_partial_allocation_failure_preserves_old_list_and_releases_fresh_slots() {
    let c = generate(r#"
new Text List target = ["old"]
target = split("Я,中,🙂", ",") on error { output("caught") }
output(len(target), "|", target[0])
"#).unwrap().replace("void *allocation = sk_alloc_bytes_in(region, bytes);",
        "if (__sku_armed && ++__sku_calls == __sku_fail) return NULL; void *allocation = sk_alloc_bytes_in(region, bytes);")
        .replace("static void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
            "static size_t __sku_fail, __sku_calls; static bool __sku_armed;\nstatic void *sk_unicode_memory_allocate(void *context, size_t bytes) {")
        .replace("if (!separator.view.info.bytes)", "__sku_armed = true; __sku_calls = 0;\n    if (!separator.view.info.bytes)");
    let c = checked(&c).replace(
        "int main(void) {",
        "int main(int argc, char **argv) { __sku_fail = argc > 1 ? strtoull(argv[1],NULL,10) : 0;",
    );
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        for at in 1..=4 {
            support::assert_lines(
                &support::execute(&exe, &workspace.0, &[&at.to_string()], ""),
                &["caught", "1|old"],
            );
        }
        support::assert_lines(&support::execute(&exe, &workspace.0, &["5"], ""), &["3|Я"]);
    }
}

#[test]
fn ignored_results_and_error_handler_loop_exits_release_every_slot() {
    run(
        r#"
split("Я,中,🙂", ",") on error { return 1 }
new Text List words = ["old"]
new Int count = 0
while count < 3 {
    count++
    words = split("x", "") on error {
        if count < 3 { continue }
        break
    }
}
output(count, "|", words[0])
"#,
        &["3|old"],
    );
}

#[test]
fn region_source_can_be_cleared_after_copying_fields_to_a_heap_binding() {
    run(
        r#"
Memory arena = memory(8kb)
new Text List saved = []
place in arena {
    new Text source = concat("Я|", "中🙂")
    saved = split(source, "|") on error { return 1 }
}
arena.reset()
output(saved[0], "|", saved[1])
"#,
        &["Я|中🙂"],
    );
}

#[test]
fn task_workers_can_split_owned_text_and_handle_empty_separator() {
    run(
        r#"
fn count(Text text, Text separator) returns Int {
    new Text List words = split(text, separator) on error { return -1 }
    return len(words)
}
Task(Int) first = run count("Я|中🙂", "|")
Task(Int) second = run count("Я|中🙂", "")
new Int a = wait first
new Int b = wait second
output(a, "|", b)
"#,
        &["2|-1"],
    );
}

#[test]
fn profile_limit_rejects_too_many_fields_before_changing_the_target() {
    use v01::codegen::{CodegenOptions, IntWidth};
    for (size, expected) in [(126, vec!["127|"]), (127, vec!["limit", "1|old"])] {
        let source = format!(
            "new Text List target = [\"old\"]\ntarget = split(\"{}\", \",\") on error {{ output(\"limit\") }}\noutput(len(target), \"|\", target[0])",
            ",".repeat(size)
        );
        let program = v01::parser::parse_program(&v01::lexer::lex(&source).unwrap()).unwrap();
        let c = v01::codegen::transpile_unicode_program_to_c_with_options(
            &program,
            CodegenOptions {
                int_width: IntWidth::I8,
                ..Default::default()
            },
        )
        .unwrap()
        .c_code;
        run_c(&checked(&c), &expected);
    }
}

#[test]
fn split_uses_one_vector_and_one_payload_per_nonempty_field_without_revalidation() {
    for size in [1, 64, 1024, 8192] {
        let text = "Я::".repeat(size);
        let source = format!(
            "new Text List parts = split(\"{text}\", \"::\") on error {{ return 1 }}\noutput(len(parts), \"|\", len(parts[0]), \"|\", byte_len(parts[0]), \"|\", len(parts[len(parts)-1]))"
        );
        let c = checked(&generate(&source).unwrap())
            .replace("void *allocation = sk_alloc_bytes_in(region, bytes);", &format!("if (++__sku_allocations > {}) abort(); void *allocation = sk_alloc_bytes_in(region, bytes);", size+1))
            .replace("return (left > right) - (left < right);", &format!("if (++__sku_comparisons > {}) abort(); return (left > right) - (left < right);", 16*(text.len()+2)+64))
            .replace("size_t forward_period, reverse_period;", "if (++__sku_preparations != 1) abort(); size_t forward_period, reverse_period;")
            .replace("size_t start = *cursor, at = start;", "abort(); size_t start = *cursor, at = start;")
            .replace("if (length > max_bytes) return sk_utf8_error(error, SK_UTF8_LENGTH_LIMIT, 0);", "abort(); if (length > max_bytes) return sk_utf8_error(error, SK_UTF8_LENGTH_LIMIT, 0);")
            .replace("if (sk_test_allocations ||", &format!("if (__sku_allocations != {} || sk_test_allocations ||", size+1));
        let c = format!(
            "#include <stddef.h>\nstatic size_t __sku_allocations, __sku_comparisons, __sku_preparations;\n{c}"
        );
        run_c(&c, &[&format!("{}|1|2|0", size + 1)]);
    }
}

#[test]
fn split_reuses_prepared_pattern_when_repeated_near_matches_have_no_separator() {
    for size in [64, 1024, 8192] {
        let text = "a".repeat(size);
        let needle = format!("b{}", "a".repeat(size / 2));
        let source = format!(
            "new Text List parts = split(\"{text}\", \"{needle}\") on error {{ return 1 }}\noutput(len(parts), \"|\", len(parts[0]))"
        );
        let c = checked(&generate(&source).unwrap())
            .replace("return (left > right) - (left < right);", &format!("if (++__sku_comparisons > {}) abort(); return (left > right) - (left < right);",16*(text.len()+needle.len())+64))
            .replace("size_t forward_period, reverse_period;", "if (++__sku_preparations != 1) abort(); size_t forward_period, reverse_period;");
        let c = format!(
            "#include <stddef.h>\nstatic size_t __sku_comparisons, __sku_preparations;\n{c}"
        );
        run_c(&c, &[&format!("1|{size}")]);
    }
}

#[test]
fn long_fields_rebuild_relative_checkpoints_and_preserve_combining_scalars() {
    let source = format!(
        r#"
new Text List parts = split("前缀|{}|{}", "|") on error {{ return 1 }}
output(len(parts[1]), "|", byte_len(parts[1]), "|", parts[1][63], "|", parts[1][64], "|", parts[1][128])
output(len(parts[2]), "|", byte_len(parts[2]), "|", parts[2][64], "|", parts[2][65], "|", parts[2][129])
"#,
        "🙂".repeat(129),
        "é".repeat(65)
    );
    run(&source, &["129|516|🙂|🙂|🙂", "130|195|e|́|́"]);
}

#[test]
fn split_policy_is_scoped_to_unicode_and_does_not_leak_to_reference_analysis() {
    let source = "new Text List words = split(\"Я,中\", \",\") on error { return 1 }";
    generate(source).unwrap();
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap();
    let error = v01::semantic_analysis::semantic_analyze(&program).unwrap_err();
    assert!(error.contains("SC-SEM-"));
    let error = generate("new Text List words = split(\"a\", \",\")").unwrap_err();
    assert!(error.contains("on error"), "{error}");
    let legacy =
        v01::parser::parse_program(&v01::lexer::lex("output(read(\"missing\"))").unwrap()).unwrap();
    v01::semantic_analysis::semantic_analyze(&legacy).unwrap();
}

fn bytes(data: &str) -> String {
    data.as_bytes()
        .iter()
        .map(u8::to_string)
        .chain(std::iter::once("0".into()))
        .collect::<Vec<_>>()
        .join(",")
}

#[test]
fn unicode_fields_and_metadata_match_rust_split_oracle() {
    let alphabet = ['a', 'b', '\0', 'Я', '中', '🙂', 'e', '\u{301}'];
    let mut state = 0x9bc981a7u32;
    let mut random = || {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        (state >> 16) as usize
    };
    let mut samples = Vec::new();
    for sample in 0..256 {
        let n = random() % 81;
        let m = random() % 5 + 1;
        let text = (0..n)
            .map(|_| alphabet[random() % alphabet.len()])
            .collect::<String>();
        let separator = if sample % 2 == 1 && n != 0 {
            let start = random() % n;
            text.chars().skip(start).take(m).collect::<String>()
        } else {
            (0..m)
                .map(|_| alphabet[random() % alphabet.len()])
                .collect::<String>()
        };
        samples.push((text, separator));
    }
    samples.push((
        format!("前缀|{}|{}", "🙂".repeat(129), "é".repeat(65)),
        "|".into(),
    ));
    let mut case = String::new();
    for (text, separator) in &samples {
        let fields = text.split(separator).collect::<Vec<_>>();
        let expected = fields
            .iter()
            .map(|field| {
                format!(
                    "{{.data=(const unsigned char[]){{{}}},.info={{.bytes={},.scalars={}}}}}",
                    bytes(field),
                    field.len(),
                    field.chars().count()
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        case.push_str(&format!("CHECK(test_split((const unsigned char[]){{{}}},{},(const unsigned char[]){{{}}},{},(const SkUtf8View[]){{{expected}}},{}) == 0);\n",bytes(text),text.len(),bytes(separator),separator.len(),fields.len()));
    }
    let c = generate("").unwrap();
    let runtime = &c[..c.find("int main(void)").unwrap()];
    let helper = r#"
#define CHECK(expr) do { if (!(expr)) { fprintf(stderr,"check failed at line %d: %s\n",__LINE__,#expr); return 1; } } while (0)
static int test_split(const unsigned char *text, size_t n, const unsigned char *separator, size_t m, const SkUtf8View *expected, size_t count) {
    SkUnicodeTextBinding source = sk_unicode_binding_empty(NULL), sep = sk_unicode_binding_empty(NULL);
    SkUnicodeTextList out = sk_unicode_list_empty(NULL);
    CHECK(sk_unicode_binding_assign_utf8(&source,text,n,SIZE_MAX,NULL));
    CHECK(sk_unicode_binding_assign_utf8(&sep,separator,m,SIZE_MAX,NULL));
    CHECK(sk_unicode_split(&out,sk_unicode_argument(source.value),sk_unicode_argument(sep.value),NULL));
    CHECK(out.length == count && out.capacity == count);
    for (size_t i = 0; i < count; ++i) {
        SkUtf8View actual = sk_unicode_text_view(out.data[i]);
        CHECK(actual.info.bytes == expected[i].info.bytes && actual.info.scalars == expected[i].info.scalars);
        CHECK(!memcmp(actual.data,expected[i].data,actual.info.bytes));
        size_t cursor = 0;
        for (size_t j = 0; j < actual.info.scalars; ++j) {
            uint32_t indexed, sequential;
            CHECK(sk_utf8_at(&actual,j,&indexed,NULL,NULL));
            CHECK(sk_utf8_decode(expected[i].data,expected[i].info.bytes,&cursor,&sequential,NULL));
            CHECK(indexed == sequential);
        }
    }
    sk_unicode_list_drop(&out); sk_unicode_binding_drop(&sep); sk_unicode_binding_drop(&source);
    return 0;
}
"#;
    run_c(
        &checked(&format!(
            "{runtime}\n{helper}\nint main(void) {{\n{case}\nputs(\"ok\");return 0;\n}}"
        )),
        &["ok"],
    );
}
