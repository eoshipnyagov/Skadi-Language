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
    for formatted in [false, true] {
        let source = if formatted {
            v01::formatter::format_source(source).unwrap()
        } else {
            source.to_string()
        };
        run_c(
            &checked(&generate(&source).unwrap_or_else(|error| panic!("{error}\n{source}"))),
            lines,
        );
    }
}

#[test]
fn join_limits_and_symbol_codes_respect_all_configured_int_profiles() {
    use v01::codegen::{CodegenOptions, IntWidth};
    for width in [IntWidth::I8, IntWidth::I16, IntWidth::I32, IntWidth::I64] {
        let source = r#"
new u32 code = 128578
new Symbol symbol = symbol_from_code(code) on error { return 1 }
new Symbol literal = symbol_from_code(128578) on error { return 2 }
if symbol != literal { return 3 }
literal = symbol_from_code(4294967361) on error { output("wide literal") }
literal = symbol_from_code(-9223372036854775808) on error { output("negative literal") }
if literal != symbol { return 4 }
new Text List parts = [symbol_text(symbol), "Я"]
output(symbol_code(symbol), "|", join(parts, "\0"))
"#;
        let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap();
        let c = v01::codegen::transpile_unicode_program_to_c_with_options(
            &program,
            CodegenOptions {
                int_width: width,
                ..Default::default()
            },
        )
        .unwrap()
        .c_code;
        run_c(
            &checked(&c),
            &["wide literal", "negative literal", "128578|🙂\0Я"],
        );
    }
    for (n, expected) in [(63, vec!["127"]), (64, vec!["limit", "3"])] {
        let source = format!(
            "danger fn compose(view Text List parts) returns Text {{ return join(parts, \"|\") }}\nnew Text List parts = [\"{}\", \"{}\"]\nnew Text target = \"old\"\ntarget = compose(view parts) on error {{ output(\"limit\") }}\noutput(len(target))",
            "a".repeat(n),
            "b".repeat(n)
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
fn runtime_join_rejects_overflow_before_reading_or_allocating_payload() {
    let c = generate("").unwrap();
    let runtime = &c[..c.find("int main(void)").unwrap()];
    let helper = r#"
#define CHECK(expr) do { if (!(expr)) { fprintf(stderr,"check failed at line %d: %s\n",__LINE__,#expr); return 1; } } while (0)
int main(void) {
    SkUnicodeTextBinding target = sk_unicode_binding_empty(NULL);
    CHECK(sk_unicode_binding_assign_utf8(&target,(const unsigned char*)"old",3,SIZE_MAX,NULL));
    const SkUnicodeTextBlock *old = target.value.block;
    SkUnicodeTextBlock huge = {.info = {SIZE_MAX,SIZE_MAX,0,true}};
    SkUnicodeText fields[] = {{&huge}};
    SkUnicodeTextList parts = {fields,1,1,NULL};
    SkUnicodeTextArgument empty = sk_unicode_argument((SkUnicodeText){0});
    SkUnicodeTextError error;
    CHECK(!sk_unicode_join(&target,&parts,empty,&error) && target.value.block == old);
    CHECK(error.kind == SK_UNICODE_TEXT_LENGTH_LIMIT || error.kind == SK_UNICODE_TEXT_SIZE_OVERFLOW);
    SkUnicodeText empties[2] = {{0},{0}};
    parts = (SkUnicodeTextList){empties,2,2,NULL};
    SkUnicodeTextArgument oversized = {.view = {.info = {SIZE_MAX,SIZE_MAX,0,true}}};
    CHECK(!sk_unicode_join(&target,&parts,oversized,&error) && target.value.block == old && error.kind == SK_UNICODE_TEXT_LENGTH_LIMIT);
    parts.length = 0;
    CHECK(sk_unicode_join(&target,&parts,oversized,NULL) && !target.value.block);
    sk_unicode_binding_drop(&target);
    puts("ok"); return 0;
}
"#;
    run_c(&checked(&format!("{runtime}\n{helper}")), &["ok"]);
}

#[test]
fn symbol_recovery_loop_exits_and_region_results_keep_value_semantics() {
    run(
        r#"
fn extract(Memory arena) returns Symbol {
    place in arena {
        new Text text = concat("", "🙂")
        new Symbol value = symbol_from_text(text) on error { return "?" }
        return value
    }
}
Memory arena = memory(1kb)
new Symbol kept = extract(arena)
arena.clear()
output(kept)
new Symbol target = "Я"
new Int count = 0
while count < 3 {
    count++
    target = symbol_from_code(55296) on error {
        if count < 3 { continue }
        break
    }
    output("unreachable")
}
output(target, "|", count)
"#,
        &["🙂", "Я|3"],
    );
}

#[test]
fn new_builtin_policy_does_not_leak_into_the_reference_backend() {
    for source in [
        "output(join([\"a\"], \"|\"))",
        "output(symbol_text(\"Я\"))",
        "output(symbol_code(\"Я\"))",
        "new Symbol symbol = symbol_from_text(\"Я\") on error { return 1 }",
        "new Symbol symbol = symbol_from_code(1071) on error { return 1 }",
    ] {
        generate(source).unwrap();
        let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap();
        let error = v01::semantic_analysis::semantic_analyze(&program).unwrap_err();
        assert!(
            error.starts_with("Semantic error") && error.contains("SC-SEM-"),
            "{error}"
        );
    }
}

#[test]
fn join_cost_is_one_result_allocation_without_validation_or_list_copy() {
    let c = generate("").unwrap();
    let runtime = &c[..c.find("int main(void)").unwrap()];
    let runtime = runtime
        .replace("void *allocation = sk_alloc_bytes_in(region, bytes);", "if (test_armed) ++test_allocations; void *allocation = sk_alloc_bytes_in(region, bytes);")
        .replace("size_t start = *cursor, at = start;", "if (test_armed) ++test_decodes; size_t start = *cursor, at = start;")
        .replace("if (length > max_bytes)", "if (test_armed) ++test_measures; if (length > max_bytes)")
        .replace("unsigned char *data = (unsigned char*)sk_unicode_text_data(block);\n    if (span.info.bytes)", "unsigned char *data = (unsigned char*)sk_unicode_text_data(block);\n    if (test_armed) { ++test_spans; test_bytes += span.info.bytes; }\n    if (span.info.bytes)");
    let c = format!(
        r#"
#include <stddef.h>
#include <stdbool.h>
static bool test_armed;
static size_t test_allocations, test_decodes, test_measures, test_spans, test_bytes;
{runtime}
#define CHECK(expr) do {{ if (!(expr)) {{ fprintf(stderr,"check failed at line %d: %s\n",__LINE__,#expr); return 1; }} }} while (0)
int main(void) {{
    const size_t sizes[] = {{0,1,64,1024,8192}};
    const unsigned char utf8[] = {{0xd0,0xaf,0xe4,0xb8,0xad,0xf0,0x9f,0x99,0x82}};
    const unsigned char sep_utf8[] = {{'e',0xcc,0x81,0}};
    for (size_t variant = 0; variant < 2; ++variant) for (size_t s = 0; s < 5; ++s) {{
        size_t n = sizes[s];
        SkUnicodeTextBinding part = sk_unicode_binding_empty(NULL), sep = sk_unicode_binding_empty(NULL), out = sk_unicode_binding_empty(NULL);
        CHECK(sk_unicode_binding_assign_utf8(&part,variant ? utf8 : (const unsigned char*)"ab",variant ? sizeof(utf8) : 2,SIZE_MAX,NULL));
        CHECK(sk_unicode_binding_assign_utf8(&sep,variant ? sep_utf8 : (const unsigned char*)"|",variant ? sizeof(sep_utf8) : 1,SIZE_MAX,NULL));
        SkUnicodeTextList parts = sk_unicode_list_empty(NULL);
        for (size_t i = 0; i < n; ++i) CHECK(sk_unicode_list_push(&parts,i ? parts.data[0] : part.value,NULL));
        SkUnicodeTextArgument separator = sk_unicode_argument(sep.value);
        test_allocations = test_decodes = test_measures = test_spans = test_bytes = 0;
        test_armed = true;
        CHECK(sk_unicode_join(&out,&parts,separator,NULL));
        test_armed = false;
        SkUtf8View view = sk_unicode_text_view(out.value);
        size_t gaps = n ? n-1 : 0, bytes = n*(variant ? 9 : 2) + gaps*(variant ? 4 : 1);
        CHECK(view.info.bytes == bytes && view.info.scalars == n*(variant ? 3 : 2)+gaps*(variant ? 3 : 1));
        CHECK(test_allocations == (bytes ? 1 : 0) && !test_measures && test_bytes == bytes);
        CHECK(test_spans == (bytes ? n+gaps : 0));
        CHECK(test_decodes <= 63*view.info.checkpoints);
        if (!variant) CHECK(view.info.ascii && !test_decodes);
        if (view.info.scalars) {{ uint32_t last; CHECK(sk_utf8_at(&view,view.info.scalars-1,&last,NULL,NULL)); CHECK(last == (variant ? 0x1f642 : 'b')); }}
        sk_unicode_list_drop(&parts); sk_unicode_binding_drop(&out); sk_unicode_binding_drop(&sep); sk_unicode_binding_drop(&part);
    }}
    puts("ok"); return 0;
}}
"#
    );
    run_c(&checked(&c), &["ok"]);
    let direct =
        generate("new Text List parts = [\"a\", \"b\"]\noutput(join(parts, concat(\"-\", \"-\")))")
            .unwrap();
    let main = &direct[direct.find("int main(void)").unwrap()..];
    assert!(main.contains("sk_unicode_join(") && !main.contains("sk_unicode_list_copy("));
}

fn c_bytes(data: &str) -> String {
    data.as_bytes()
        .iter()
        .map(u8::to_string)
        .chain(std::iter::once("0".into()))
        .collect::<Vec<_>>()
        .join(",")
}

#[test]
fn joined_metadata_and_every_index_match_rust_join_oracle() {
    let alphabet = ['a', 'b', '\0', 'Я', '中', '🙂', 'e', '\u{301}'];
    let mut state = 0x368abcd1u32;
    let mut random = || {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        (state >> 16) as usize
    };
    let mut samples = Vec::new();
    for _ in 0..128 {
        let count = random() % 7;
        let mut parts = Vec::new();
        for _ in 0..count {
            let n = random() % 141;
            parts.push(
                (0..n)
                    .map(|_| alphabet[random() % alphabet.len()])
                    .collect::<String>(),
            );
        }
        let m = random() % 9;
        let sep = (0..m)
            .map(|_| alphabet[random() % alphabet.len()])
            .collect::<String>();
        samples.push((parts, sep));
    }
    samples.push((
        vec!["a".repeat(64), "🙂".repeat(129), "é".repeat(65)],
        "\0中".into(),
    ));
    let mut cases = String::new();
    for (parts, separator) in &samples {
        let fields = if parts.is_empty() {
            "{0}".into()
        } else {
            parts
                .iter()
                .map(|part| {
                    format!(
                        "{{.data=(const unsigned char[]){{{}}},.info.bytes={}}}",
                        c_bytes(part),
                        part.len()
                    )
                })
                .collect::<Vec<_>>()
                .join(",")
        };
        let expected = parts.join(separator);
        cases.push_str(&format!("CHECK(test_join((const SkUtf8View[]){{{fields}}},{},(const unsigned char[]){{{}}},{},(const unsigned char[]){{{}}},{},{},{}) == 0);\n", parts.len(), c_bytes(separator), separator.len(), c_bytes(&expected), expected.len(), expected.chars().count(), if expected.is_ascii() { "true" } else { "false" }));
    }
    let c = generate("").unwrap();
    let runtime = &c[..c.find("int main(void)").unwrap()];
    let helpers = r#"
#define CHECK(expr) do { if (!(expr)) { fprintf(stderr,"check failed at line %d: %s\n",__LINE__,#expr); return 1; } } while (0)
static int test_join(const SkUtf8View *fields, size_t count, const unsigned char *separator, size_t n, const unsigned char *expected, size_t bytes, size_t scalars, bool ascii) {
    SkUnicodeTextBinding part = sk_unicode_binding_empty(NULL), sep = sk_unicode_binding_empty(NULL), out = sk_unicode_binding_empty(NULL);
    SkUnicodeTextList parts = sk_unicode_list_empty(NULL);
    for (size_t i = 0; i < count; ++i) {
        CHECK(sk_unicode_binding_assign_utf8(&part,fields[i].data,fields[i].info.bytes,SIZE_MAX,NULL));
        CHECK(sk_unicode_list_push(&parts,part.value,NULL));
    }
    CHECK(sk_unicode_binding_assign_utf8(&sep,separator,n,SIZE_MAX,NULL));
    CHECK(sk_unicode_join(&out,&parts,sk_unicode_argument(sep.value),NULL));
    SkUtf8View view = sk_unicode_text_view(out.value);
    CHECK(view.info.bytes == bytes && view.info.scalars == scalars && view.info.ascii == ascii);
    CHECK(!memcmp(view.data,expected,bytes));
    size_t cursor = 0;
    for (size_t i = 0; i < scalars; ++i) {
        uint32_t indexed, sequential;
        CHECK(sk_utf8_at(&view,i,&indexed,NULL,NULL));
        CHECK(sk_utf8_decode(expected,bytes,&cursor,&sequential,NULL));
        CHECK(indexed == sequential);
    }
    sk_unicode_list_drop(&parts); sk_unicode_binding_drop(&out); sk_unicode_binding_drop(&sep); sk_unicode_binding_drop(&part);
    return 0;
}
"#;
    run_c(
        &checked(&format!(
            "{runtime}\n{helpers}\nint main(void) {{\n{cases}\nputs(\"ok\");return 0;\n}}"
        )),
        &["ok"],
    );
}

#[test]
fn join_allocation_failure_unwinds_without_replacing_the_old_target() {
    let c = generate(
        r#"
danger fn compose(view Text List parts) returns Text { return join(parts, "|") }
new Text List parts = ["Я", "中🙂"]
new Text target = concat("old", " value")
target = compose(view parts) on error { output("caught") }
output(target, "|", parts[0], "|", parts[1])
"#,
    )
    .unwrap();
    let c = c.replace("size_t limit = sk_unicode_profile_limit(SIZE_MAX);\n    SkUtf8Info info", "test_armed = true; size_t limit = sk_unicode_profile_limit(SIZE_MAX);\n    SkUtf8Info info")
        .replace("void *allocation = sk_alloc_bytes_in(region, bytes);", "if (test_armed) return NULL; void *allocation = sk_alloc_bytes_in(region, bytes);")
        .replace("static void *sk_unicode_memory_allocate(void *context, size_t bytes) {", "static bool test_armed;\nstatic void *sk_unicode_memory_allocate(void *context, size_t bytes) {");
    run_c(&checked(&c), &["caught", "old value|Я|中🙂"]);
}

#[test]
fn symbol_read_conversions_have_no_allocation_or_full_text_scan() {
    let c = generate("").unwrap();
    let runtime = &c[..c.find("int main(void)").unwrap()];
    let runtime = runtime.replace("void *allocation = sk_alloc_bytes_in(region, bytes);", "if (test_armed) ++test_allocations; void *allocation = sk_alloc_bytes_in(region, bytes);")
        .replace("size_t start = *cursor, at = start;", "if (test_armed) ++test_decodes; size_t start = *cursor, at = start;")
        .replace("if (length > max_bytes)", "if (test_armed) ++test_measures; if (length > max_bytes)");
    run_c(
        &checked(&format!(
            r#"
#include <stddef.h>
#include <stdbool.h>
static bool test_armed;
static size_t test_allocations, test_measures, test_decodes;
{runtime}
#define CHECK(expr) do {{ if (!(expr)) {{ fprintf(stderr,"check failed at line %d: %s\n",__LINE__,#expr); return 1; }} }} while (0)
int main(void) {{
    uint32_t scalars[] = {{0,127,128,2047,2048,0xd7ff,0xe000,0xffff,0x10000,0x10ffff}};
    for (size_t i = 0; i < sizeof(scalars)/sizeof(*scalars); ++i) {{
        SkUnicodeTextBinding text = sk_unicode_binding_empty(NULL);
        CHECK(sk_unicode_binding_symbol(&text,scalars[i],SIZE_MAX,NULL));
        uint32_t out = 777; test_allocations = test_measures = test_decodes = 0; test_armed = true;
        CHECK(sk_unicode_symbol_from_text(sk_unicode_argument(text.value),&out,NULL) && out == scalars[i]);
        CHECK(sk_unicode_symbol_from_code(out,&out,NULL));
        test_armed = false;
        CHECK(!test_allocations && !test_measures && test_decodes <= 1);
        sk_unicode_binding_drop(&text);
    }}
    uint32_t out = 777;
    SkUnicodeTextError error;
    CHECK(!sk_unicode_symbol_from_code(UINT64_MAX,&out,&error) && out == 777 && error.kind == SK_UNICODE_TEXT_INVALID_SYMBOL);
    CHECK(!sk_unicode_symbol_from_code(UINT64_C(0xdfff),&out,&error) && out == 777);
    puts("ok"); return 0;
}}
"#
        )),
        &["ok"],
    );
}

#[test]
fn join_preserves_unicode_nul_empty_fields_and_separator_rules() {
    run(
        r#"
new Text List parts = ["", "Я\0", "中🙂", ""]
new Text joined = join(parts, "|")
output(joined, "|", len(joined), "|", byte_len(joined))
output(join(parts, ""))
output(join([], "🙂"), "|", join([""], "🙂"), "|", join(["a"], "🙂"))
output(join(["", "", ""], "Я"))
new Text List empty = []
output(len(join(empty, "x")))
new Text List fields = split("|Я||中🙂|", "|") on error { return 1 }
output(join(fields, "|") == "|Я||中🙂|")
parts[1] = "changed"
output(joined)
"#,
        &[
            "|Я\0|中🙂||7|13",
            "Я\0中🙂",
            "||a",
            "ЯЯ",
            "0",
            "true",
            "|Я\0|中🙂|",
        ],
    );
}

#[test]
fn late_edits_preserve_the_original_list_and_separator_snapshot() {
    run(
        r#"
fn replace(edit Text List words) returns Text {
    words[0] = "changed"
    words.push("extra")
    words = ["replaced"]
    return "|"
}
fn through_alias(view Text List first, edit Text List second) returns Text {
    return join(first, replace(edit second))
}
struct Entry {
    Text List words
    fn change() returns Text { my.words = ["changed"]
        return ":" }
}
new Text List words = ["Я", "中🙂"]
output(join(words, replace(edit words)), "|", words[0])
words = ["one", "two"]
output(through_alias(view words, edit words), "|", words[0])
new Entry entry = {words = ["first", "second"]}
output(join(entry.words, entry.change()), "|", entry.words[0])
words = ["x", "-"]
words[1] = join(words, words[1])
output(words[1])
"#,
        &[
            "Я|中🙂|replaced",
            "one|two|replaced",
            "first:second|changed",
            "x--",
        ],
    );
}

#[test]
fn join_results_respect_function_borrows_records_and_region_reuse() {
    run(
        r#"
fn compose(view Text List parts) returns Text { return join(parts, ":") }
fn make(Memory arena) returns Text {
    place in arena {
        new Text List parts = ["Я", "中🙂"]
        new Text result = join(parts, ":")
        return result
    }
}
struct Message { Text value }
Memory arena = memory(4kb)
new Text saved = ""
saved = make(arena)
arena.clear()
new Text List parts = ["Я", "中🙂"]
new Message message = {value = compose(view parts)}
parts[0] = "changed"
output(saved, "|", message.value)
saved = join([saved, "tail"], "|")
output(saved)
"#,
        &["Я:中🙂|Я:中🙂", "Я:中🙂|tail"],
    );
}

#[test]
fn symbol_conversions_cover_scalar_boundaries_and_nul() {
    run(
        r#"
new Symbol nul = symbol_from_text("\0") on error { return 1 }
new Symbol letter = symbol_from_text("Я") on error { return 2 }
new Symbol emoji = symbol_from_code(128578) on error { return 3 }
new Symbol last = symbol_from_code(1114111) on error { return 4 }
output(symbol_code(nul), "|", symbol_code(letter), "|", symbol_code(emoji), "|", symbol_code(last))
output(symbol_text(nul), "|", symbol_text(letter), "|", symbol_text(emoji))
output(len(symbol_text(nul)), "|", byte_len(symbol_text(letter)), "|", byte_len(symbol_text(emoji)))
output(symbol_code("中"), "|", symbol_text("Я"))
new Text text = symbol_text(emoji)
emoji = "A"
output(text)
"#,
        &["0|1071|128578|1114111", "\0|Я|🙂", "1|2|4", "20013|Я", "🙂"],
    );
}

#[test]
fn invalid_symbol_inputs_recover_without_replacing_the_target() {
    run(
        r#"
new Symbol target = "Я"
target = symbol_from_text("") on error { output("empty") }
target = symbol_from_text("ab") on error { output("many") }
target = symbol_from_text("é") on error { output("combining") }
target = symbol_from_code(-1) on error { output("negative") }
target = symbol_from_code(55296) on error { output("surrogate") }
target = symbol_from_code(1114112) on error { output("too large") }
new u64 wide = 18446744073709551615
target = symbol_from_code(wide) on error { output("wide") }
wide = 4294967361
target = symbol_from_code(wide) on error { output("wrapped") }
new i64 negative = -4294967296
target = symbol_from_code(negative) on error { output("negative wide") }
output(target)
target = symbol_from_code(0) on error { return 1 }
output(symbol_code(target))
"#,
        &[
            "empty",
            "many",
            "combining",
            "negative",
            "surrogate",
            "too large",
            "wide",
            "wrapped",
            "negative wide",
            "Я",
            "0",
        ],
    );
}

#[test]
fn new_operations_reject_bad_types_arity_and_error_contexts() {
    for source in [
        "output(join([1], \"|\"))",
        "output(join([\"a\"], 1))",
        "output(join([\"a\"]))",
        "new Path path = \"x\"\noutput(join([path], \"|\"))",
        "new Text result = join([\"x\"], \"|\") on error { return 1 }",
        "new Symbol letter = symbol_from_text(\"Я\")",
        "new Symbol letter = symbol_from_code(65)",
        "new Symbol letter = symbol_from_text(true) on error { return 1 }",
        "new Symbol letter = symbol_from_code(1.5) on error { return 1 }",
        "new Symbol letter = symbol_from_code(65) on error { output(\"failed\") }",
        "symbol_from_text() on error { return 1 }",
        "symbol_from_code(1, 2) on error { return 1 }",
        "new Path path = \"x\"\nnew Symbol letter = symbol_from_text(path) on error { return 1 }",
        "new Text text = \"Я\"\noutput(symbol_text(text))",
        "output(symbol_code(65))",
        "output(symbol_text(\"ab\"))",
        "output(symbol_code(\"\"))",
        "output(symbol_code('A'))",
        "output(symbol_code())",
        "output(symbol_text(\"A\", \"B\"))",
    ] {
        let error = generate(source).unwrap_err();
        assert!(
            error.starts_with("Semantic error") && error.contains("SC-SEM-"),
            "{error}\n{source}"
        );
    }
}

#[test]
fn checked_symbol_operations_support_ignored_results_and_task_channel_boundaries() {
    run(
        r#"
fn extract(Text text) returns Symbol {
    new Symbol result = symbol_from_text(text) on error { return "?" }
    return result
}
Task(Symbol) task = run extract("🙂")
new Symbol result = wait task
Channel(Symbol) messages = channel(1)
messages.send(result)
new Symbol received = messages.receive()
messages.close()
output(symbol_text(received))
symbol_from_text("ab") on error { output("ignored failure") }
symbol_from_code(65) on error { return 1 }
output(symbol_text(extract("Я")))
"#,
        &["🙂", "ignored failure", "Я"],
    );
}
