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
fn unicode_search_returns_scalar_positions_and_preserves_nul() {
    run(
        r#"
new Text text = "Я\0中🙂Я\0中"
output(find(text, "🙂"), "|", find(text, "\0中"), "|", find(text, "中"))
output(contains(text, "\0中🙂"), "|", contains(text, "🙂Я"), "|", contains(text, "Я中"))
output(find(text, "missing"), "|", contains(text, "missing"))
output(find(text, text), "|", contains(text, text))
output(find(text, "\0"), "|", contains(text, "\0"), "|", contains("", "\0"))
"#,
        &[
            "3|1|2",
            "true|true|false",
            "-1|false",
            "0|true",
            "1|true|false",
        ],
    );
}

#[test]
fn empty_longer_repeated_and_terminal_matches_have_exact_contracts() {
    run(
        r#"
output(find("", ""), "|", contains("", ""), "|", find("a", ""))
output(find("", "a"), "|", contains("a", "aa"))
output(find("ababababa", "ababa"), "|", find("aaaaaaab", "aaab"))
output(find("aaaaaaa", "aaab"), "|", contains("aaaaaaa", "aaab"))
output(find("a中🙂", "中🙂"), "|", contains("a中🙂", "中🙂"))
"#,
        &["0|true|0", "-1|false", "0|4", "-1|false", "1|true"],
    );
}

#[test]
fn search_is_exact_without_normalization_or_case_folding() {
    run(
        r#"
new Text composed = "é"
new Text decomposed = "é"
output(find(decomposed, "́"), "|", contains(decomposed, composed))
output(contains("Skadi", "skadi"), "|", contains("Я", "я"))
output(find("🙂🙂", "🙂"), "|", contains("🙂🙂", "🙂🙂"))
"#,
        &["1|false", "false|false", "0|true"],
    );
}

#[test]
fn find_positions_compose_with_slice_and_symbol_index() {
    run(
        r#"
fn locate(view Text text, Text needle) returns Int { return find(text, needle) }
new Text text = "имя:中🙂; конец"
new Text needle = "中🙂"
new Int at = locate(view text, needle)
output(at, "|", slice(text, at, at + len(needle)), "|", text[at])
if contains(text, "нет") and text[1000] == "x" { output("unreachable") }
"#,
        &["4|中🙂|中"],
    );
}

#[test]
fn later_needle_evaluation_cannot_invalidate_haystack_or_list_slot() {
    run(
        r#"
fn change(edit Text text) returns Text { text = "changed"
    return "中" }
fn replace_value(edit Text List words) returns Text { words = ["changed"]
    return "🙂" }
new Text text = concat("Я", "中🙂")
output(find(text, change(edit text)), "|", text)
text = concat("Я", "中🙂")
output(contains(text, change(edit text)), "|", text)
new Text List words = [concat("Я", "中🙂")]
output(find(words[0], replace_value(edit words)), "|", words[0])
output(contains(concat("Я", "中🙂"), concat("中", "🙂")))
"#,
        &["1|changed", "true|changed", "2|changed", "true"],
    );
}

#[test]
fn search_requires_two_text_operands_without_path_symbol_or_numeric_coercion() {
    for source in [
        "find(\"a\")",
        "contains(\"a\", \"b\", \"c\")",
        "find(1, \"a\")",
        "contains(\"a\", true)",
        "new Path path = \"a\"\nfind(path, \"a\")",
        "new Path path = \"a\"\ncontains(\"a\", path)",
        "new Symbol item = \"a\"\nfind(\"a\", item)",
    ] {
        let error = generate(source).unwrap_err();
        assert!(
            error.starts_with("Semantic error") && error.contains("SC-SEM-"),
            "{error}"
        );
    }
}

#[test]
fn generated_search_uses_one_shared_length_bearing_kernel() {
    let c =
        generate("new Text text = \"Я\0中\"\noutput(find(text, \"中\"), contains(text, \"中\"))")
            .unwrap();
    let body = &c[c.find("int main(void)").unwrap()..];
    assert!(body.contains("sk_unicode_find("));
    assert!(body.contains("sk_unicode_contains("));
    assert!(!body.contains("strstr(") && !body.contains("strlen("));
    let search = include_str!("../src/codegen/unicode_text_search.c");
    assert!(!search.contains("malloc(") && !search.contains("sk_alloc"));
    assert!(!search.contains("sk_utf8_measure(") && !search.contains("sk_utf8_decode("));
}

fn run_native(helpers: &str, case: &str) {
    let c = generate("").unwrap();
    let runtime = &c[..c.find("int main(void)").unwrap()];
    let c = format!(
        "{runtime}\n#define CHECK(expr) do {{ if (!(expr)) {{ fprintf(stderr, \"check failed at line %d: %s\\n\", __LINE__, #expr); return 1; }} }} while (0)\n{helpers}\nint main(void) {{\n{case}\nputs(\"ok\"); return 0;\n}}\n"
    );
    run_c(&checked(&c), &["ok"]);
}

#[test]
fn byte_kernel_matches_naive_oracle_for_exhaustive_short_patterns() {
    run_native(
        "",
        r#"
size_t powers[] = {1,3,9,27,81,243,729,2187};
unsigned char text[7], needle[4], alphabet[] = {0,'a',255};
for (size_t n = 0; n <= 7; ++n) for (size_t h = 0; h < powers[n]; ++h) {
    size_t digits = h;
    for (size_t i = 0; i < n; ++i) { text[i] = alphabet[digits % 3]; digits /= 3; }
    for (size_t m = 0; m <= 4; ++m) for (size_t p = 0; p < powers[m]; ++p) {
        digits = p;
        for (size_t i = 0; i < m; ++i) { needle[i] = alphabet[digits % 3]; digits /= 3; }
        size_t expected = SIZE_MAX;
        if (m <= n) for (size_t i = 0; i <= n-m; ++i) {
            if (!memcmp(text+i, needle, m)) { expected = i; break; }
        }
        SkUtf8View hay = {.data=text,.info.bytes=n}, query = {.data=needle,.info.bytes=m};
        CHECK(sk_unicode_search_bytes(hay, query) == expected);
    }
}
"#,
    );
}

#[test]
fn seeded_byte_kernel_matches_naive_oracle_with_exact_allocated_boundaries() {
    run_native(
        r#"
static uint32_t random_state = 0x83c921a7;
static uint32_t next_random(void) {
    random_state = random_state * UINT32_C(1664525) + UINT32_C(1013904223);
    return random_state;
}
"#,
        r#"
for (size_t sample = 0; sample < 30000; ++sample) {
    size_t n = next_random() % 257, m = next_random() % 65;
    unsigned char *text = malloc(n ? n : 1), *needle = malloc(m ? m : 1);
    CHECK(text && needle);
    for (size_t i = 0; i < n; ++i) text[i] = (unsigned char)(next_random() >> 24);
    for (size_t i = 0; i < m; ++i) needle[i] = (unsigned char)(next_random() >> 24);
    if (sample % 3 == 0) {
        for (size_t i = 0; i < n; ++i) text[i] %= 3;
        for (size_t i = 0; i < m; ++i) needle[i] %= 3;
    }
    if (sample % 2 && m <= n) memcpy(text + next_random() % (n-m+1), needle, m);
    size_t expected = SIZE_MAX;
    if (m <= n) for (size_t i = 0; i <= n-m; ++i) {
        if (!memcmp(text+i, needle, m)) { expected = i; break; }
    }
    SkUtf8View hay = {.data=text,.info.bytes=n}, query = {.data=needle,.info.bytes=m};
    CHECK(sk_unicode_search_bytes(hay, query) == expected);
    free(needle); free(text);
}
"#,
    );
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
fn utf8_positions_match_rust_oracle_across_widths_and_checkpoints() {
    let alphabet = ['a', 'b', '\0', 'Я', '中', '🙂', 'e', '\u{301}', 'é'];
    let mut state = 0x83c921a7u32;
    let mut random = || {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        state as usize
    };
    let mut samples = Vec::new();
    for sample in 0..512 {
        let n = random() % 81;
        let m = random() % 17;
        let text = (0..n)
            .map(|_| alphabet[(random() >> 16) % alphabet.len()])
            .collect::<String>();
        let needle = if sample % 2 == 1 && !text.is_empty() {
            let start = random() % n;
            text.chars().skip(start).take(m).collect::<String>()
        } else {
            (0..m)
                .map(|_| alphabet[(random() >> 16) % alphabet.len()])
                .collect::<String>()
        };
        samples.push((text, needle));
    }
    for count in [63, 64, 65, 127, 128, 129, 4096] {
        samples.push((format!("{}🙂中", "Я".repeat(count)), "🙂中".into()));
    }
    let case = samples.iter().map(|(text,needle)| {
        let expected = text.find(needle).map(|at| text[..at].chars().count() as i64).unwrap_or(-1);
        format!("CHECK(test_search((const unsigned char[]){{{}}},{},(const unsigned char[]){{{}}},{},{expected}) == 0);", bytes(text),text.len(),bytes(needle),needle.len())
    }).collect::<Vec<_>>().join("\n");
    run_native(
        r#"
static int test_search(const unsigned char *text, size_t n, const unsigned char *needle, size_t m, SkInt expected) {
    SkUtf8Info hay_info, needle_info; SkUtf8View hay, query;
    CHECK(sk_utf8_measure(text,n,SIZE_MAX,&hay_info,NULL));
    CHECK(sk_utf8_measure(needle,m,SIZE_MAX,&needle_info,NULL));
    size_t *hay_offsets = hay_info.checkpoints ? malloc(hay_info.checkpoints * sizeof(size_t)) : NULL;
    size_t *needle_offsets = needle_info.checkpoints ? malloc(needle_info.checkpoints * sizeof(size_t)) : NULL;
    CHECK(sk_utf8_bind_validated(text,hay_info,hay_offsets,hay_info.checkpoints,&hay,NULL));
    CHECK(sk_utf8_bind_validated(needle,needle_info,needle_offsets,needle_info.checkpoints,&query,NULL));
    SkUnicodeTextArgument hay_arg = {hay,NULL}, needle_arg = {query,NULL};
    CHECK(sk_unicode_find(hay_arg,needle_arg) == expected);
    CHECK(sk_unicode_contains(hay_arg,needle_arg) == (expected >= 0));
    free(hay_offsets); free(needle_offsets);
    return 0;
}
"#,
        &case,
    );
}

#[test]
fn repeated_data_search_cost_stays_linear_without_allocating_or_decoding() {
    for size in [64, 1024, 8192] {
        for (text, needle, expected) in [
            (
                format!("{}b", "a".repeat(size)),
                format!("{}b", "a".repeat(size / 2)),
                (size / 2) as i64,
            ),
            ("a".repeat(size), format!("b{}", "a".repeat(size / 2)), -1),
            (
                format!("x{}y", "ab".repeat(size / 2)),
                "ab".repeat(size / 4),
                1,
            ),
        ] {
            let source = format!(
                "new Text text = \"{text}\"\nnew Text needle = \"{needle}\"\noutput(find(text, needle), \"|\", contains(text, needle))"
            );
            let c = checked(&generate(&source).unwrap()).replace(
                "return (left > right) - (left < right);",
                &format!("if (++__sku_comparisons > {}) abort(); return (left > right) - (left < right);",16 * (text.len()+needle.len()) + 64),
            ).replace("void *allocation = sk_alloc_bytes_in(region, bytes);", "abort(); void *allocation = NULL;")
             .replace("size_t start = *cursor, at = start;", "abort(); size_t start = *cursor, at = start;");
            let c = format!("#include <stddef.h>\nstatic size_t __sku_comparisons;\n{c}");
            run_c(&c, &[&format!("{expected}|{}", expected >= 0)]);
        }
    }
}

#[test]
fn successful_find_uses_checkpoints_instead_of_rescanning_the_whole_utf8_prefix() {
    for size in [64, 65, 1024, 8192] {
        let text = format!("{}🙂", "Я".repeat(size));
        let source = format!("new Text text = \"{text}\"\noutput(find(text, \"🙂\"))");
        let c = checked(&generate(&source).unwrap())
            .replace("if ((text.data[at] & 0xc0) != 0x80) ++scalar;", "if (++__sku_prefix_bytes > 256) abort(); if ((text.data[at] & 0xc0) != 0x80) ++scalar;")
            .replace("void *allocation = sk_alloc_bytes_in(region, bytes);", "abort(); void *allocation = NULL;")
            .replace("size_t start = *cursor, at = start;", "abort(); size_t start = *cursor, at = start;");
        let c = format!("#include <stddef.h>\nstatic size_t __sku_prefix_bytes;\n{c}");
        run_c(&c, &[&size.to_string()]);
    }
}

#[test]
fn task_search_uses_the_same_unicode_api_and_owned_capture() {
    run(
        r#"
fn locate(Text text, Text needle) returns Int { return find(text, needle) }
new Text text = concat("Я", "\0中🙂")
Task(Int) task = run locate(text, "🙂")
text = "changed"
new Int at = wait task
output(at, "|", text)
"#,
        &["3|changed"],
    );
}

#[test]
fn find_results_follow_all_configured_int_widths_without_byte_position_overflow() {
    use v01::codegen::{CodegenOptions, IntWidth};
    let source = format!(
        "new Text text = \"{}🙂\"\noutput(find(text, \"🙂\"), \"|\", len(text), \"|\", byte_len(text), \"|\", find(text, \"missing\"), \"|\", contains(text, \"🙂\"))",
        "Я".repeat(60)
    );
    let program = v01::parser::parse_program(&v01::lexer::lex(&source).unwrap()).unwrap();
    for int_width in [IntWidth::I8, IntWidth::I16, IntWidth::I32, IntWidth::I64] {
        let c = v01::codegen::transpile_unicode_program_to_c_with_options(
            &program,
            CodegenOptions {
                int_width,
                ..Default::default()
            },
        )
        .unwrap()
        .c_code;
        run_c(&checked(&c), &["60|61|124|-1|true"]);
    }
}

#[test]
fn failing_needle_producer_unwinds_the_haystack_guard_without_running_search() {
    let Some(cc) = support::compiler() else {
        return;
    };
    for operation in ["find", "contains"] {
        let source = format!(
            "new Text text = concat(\"Я\", \"中🙂\")\noutput({operation}(text, concat(\"中\", \"🙂\")))\noutput(\"unreachable\")"
        );
        let c = checked(&generate(&source).unwrap()).replace(
            "void *allocation = sk_alloc_bytes_in(region, bytes);",
            "if (!__sku_budget) return NULL; --__sku_budget; void *allocation = sk_alloc_bytes_in(region, bytes);",
        );
        let c = format!("#include <stddef.h>\nstatic size_t __sku_budget = 1;\n{c}");
        for opt in ["-O0", "-O2"] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
            let result = support::execute(&exe, &workspace.0, &[], "");
            assert_eq!(result.status.code(), Some(1));
            assert!(result.stdout.is_empty());
            let error = String::from_utf8_lossy(&result.stderr);
            assert!(
                error.contains("Unicode carrier operation failed"),
                "{error}"
            );
            assert!(!error.contains("unreleased"), "{error}");
        }
    }
}
