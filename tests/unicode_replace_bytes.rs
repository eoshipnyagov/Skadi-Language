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
fn byte_fields_and_borrowed_inputs_do_not_alias_saved_text_or_records() {
    run(
        r#"
struct Data { u8 List bytes Text value }
fn decode(view u8 List bytes) returns Text {
    new Text value = text_from_utf8(bytes) on error { return "failed" }
    return value
}
new Data first = {bytes = text_bytes("Я中🙂"), value = "old"}
new Data copied = first
new Text decoded = text_from_utf8(first.bytes) on error { return 1 }
first.value = decoded
first.bytes = [65]
new u8 List original = copied.bytes
output(first.value, "|", decode(view original), "|", copied.value)
"#,
        &["Я中🙂|Я中🙂|old"],
    );
}

#[test]
fn allocation_failures_preserve_replace_and_conversion_targets() {
    for (source, arm, expected) in [
        (
            r#"
danger fn edit_text() returns Text { return replace("Я中🙂", "中", "!") }
new Text target = "old"
target = edit_text() on error { output("caught") }
output(target)
"#,
            "bool empty = !needle.view.info.bytes;",
            vec!["caught", "old"],
        ),
        (
            r#"
danger fn encode() returns u8 List { return text_bytes("Я") }
new u8 List target = [65]
target = encode() on error { output("caught") }
output(target[0])
"#,
            "size_t n = text.view.info.bytes;",
            vec!["caught", "65"],
        ),
        (
            r#"
new u8 List bytes = [208, 175]
new Text target = "old"
target = text_from_utf8(bytes) on error { output("caught") }
output(target)
"#,
            "SkUtf8Info info; SkUtf8Error utf8;",
            vec!["caught", "old"],
        ),
    ] {
        let c = generate(source).unwrap();
        let c=c.replace(arm,&format!("test_fail = true; {arm}"))
            .replace("static void *sk_unicode_memory_allocate(void *context, size_t bytes) {","static bool test_fail;\nstatic void *sk_unicode_memory_allocate(void *context, size_t bytes) {")
            .replace("void *allocation = sk_alloc_bytes_in(region, bytes);","if (test_fail) return NULL; void *allocation = sk_alloc_bytes_in(region, bytes);");
        run_c(&checked(&c), &expected);
    }
}

#[test]
fn byte_profiles_and_replace_growth_limits_are_checked_before_commit() {
    use v01::codegen::{CodegenOptions, IntWidth};
    for width in [IntWidth::I8, IntWidth::I16, IntWidth::I32, IntWidth::I64] {
        let source = r#"
new Text text = text_from_utf8([240, 159, 153, 130, 0]) on error { return 1 }
new u8 List bytes = text_bytes(text)
output(text, "|", bytes[0], "|", len(bytes))
output(replace(text, "", "-"))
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
        run_c(&checked(&c), &["🙂\0|240|5", "-🙂-\0-"]);
    }
    for (n, expected) in [(63, vec!["127"]), (64, vec!["limit", "3"])] {
        let source = format!(
            "danger fn grow() returns Text {{ return replace(\"{}\", \"\", \"-\") }}\nnew Text target = \"old\"\ntarget = grow() on error {{ output(\"limit\") }}\noutput(len(target))",
            "a".repeat(n)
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
fn invalid_utf8_handler_exits_and_region_copies_unwind_cleanly() {
    run(
        r#"
new Text text = "old"
new Int count = 0
while count < 3 {
    count++
    text = text_from_utf8([255]) on error {
        if count < 3 { continue }
        break
    }
    output("unreachable")
}
output(text, "|", count)
fn decode(Memory arena, view u8 List bytes) returns Text {
    place in arena {
        new Text result = text_from_utf8(bytes) on error { return "failed" }
        return result
    }
}
new u8 List bytes = text_bytes("Я\0中🙂")
Memory arena = memory(2kb)
text = decode(arena, view bytes)
arena.clear()
output(text)
"#,
        &["old|3", "Я\0中🙂"],
    );
}

#[test]
fn replace_metadata_and_indexes_match_rust_oracle() {
    let alphabet = ['a', 'b', '\0', 'Я', '中', '🙂', 'e', '\u{301}'];
    let mut seed = 0x934abcdefu64;
    let mut random = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (seed >> 32) as usize
    };
    let mut samples = Vec::new();
    for case in 0..128 {
        let n = random() % 181;
        let text = (0..n)
            .map(|_| alphabet[random() % alphabet.len()])
            .collect::<String>();
        let m = random() % 5;
        let needle = if case % 2 == 0 && n != 0 {
            text.chars().skip(random() % n).take(m).collect::<String>()
        } else {
            (0..m)
                .map(|_| alphabet[random() % alphabet.len()])
                .collect::<String>()
        };
        let k = random() % 5;
        let replacement = (0..k)
            .map(|_| alphabet[random() % alphabet.len()])
            .collect::<String>();
        samples.push((text, needle, replacement));
    }
    samples.push(("Я".repeat(129), "Я".into(), "a".into()));
    samples.push((
        format!("{}中{}", "🙂".repeat(65), "é".repeat(65)),
        "中".into(),
        "".into(),
    ));
    samples.push(("Я".repeat(129), "".into(), "🙂".repeat(65)));
    let bytes = |s: &str| {
        s.as_bytes()
            .iter()
            .map(u8::to_string)
            .chain(std::iter::once("0".into()))
            .collect::<Vec<_>>()
            .join(",")
    };
    let mut cases = String::new();
    for (text, needle, replacement) in &samples {
        let expected = text.replace(needle, replacement);
        cases.push_str(&format!("CHECK(test_replace((const unsigned char[]){{{}}},{},(const unsigned char[]){{{}}},{},(const unsigned char[]){{{}}},{},(const unsigned char[]){{{}}},{},{},{}) == 0);\n",bytes(text),text.len(),bytes(needle),needle.len(),bytes(replacement),replacement.len(),bytes(&expected),expected.len(),expected.chars().count(),if expected.is_ascii(){"true"}else{"false"}));
    }
    let c = generate("").unwrap();
    let runtime = &c[..c.find("int main(void)").unwrap()];
    let helper = r#"
#define CHECK(expr) do { if (!(expr)) { fprintf(stderr,"check failed at line %d: %s\n",__LINE__,#expr); return 1; } } while (0)
static int test_replace(const unsigned char *text,size_t n,const unsigned char *needle,size_t m,const unsigned char *replacement,size_t k,const unsigned char *expected,size_t bytes,size_t scalars,bool ascii) {
    SkUnicodeTextBinding source = sk_unicode_binding_empty(NULL), key = sk_unicode_binding_empty(NULL), value = sk_unicode_binding_empty(NULL), out = sk_unicode_binding_empty(NULL);
    CHECK(sk_unicode_binding_assign_utf8(&source,text,n,SIZE_MAX,NULL));
    CHECK(sk_unicode_binding_assign_utf8(&key,needle,m,SIZE_MAX,NULL));
    CHECK(sk_unicode_binding_assign_utf8(&value,replacement,k,SIZE_MAX,NULL));
    CHECK(sk_unicode_replace(&out,sk_unicode_argument(source.value),sk_unicode_argument(key.value),sk_unicode_argument(value.value),NULL));
    SkUtf8View view = sk_unicode_text_view(out.value);
    CHECK(view.info.bytes == bytes && view.info.scalars == scalars && view.info.ascii == ascii);
    CHECK(!memcmp(view.data,expected,bytes));
    size_t cursor = 0;
    for (size_t i = 0; i < scalars; ++i) {
        uint32_t indexed,sequential;
        CHECK(sk_utf8_at(&view,i,&indexed,NULL,NULL));
        CHECK(sk_utf8_decode(expected,bytes,&cursor,&sequential,NULL));
        CHECK(indexed == sequential);
    }
    sk_unicode_binding_drop(&out);sk_unicode_binding_drop(&value);sk_unicode_binding_drop(&key);sk_unicode_binding_drop(&source);
    return 0;
}
"#;
    run_c(
        &checked(&format!(
            "{runtime}\n{helper}\nint main(void) {{\n{cases}\nputs(\"ok\");return 0;\n}}"
        )),
        &["ok"],
    );
}

#[test]
fn text_utf8_conversion_matches_rust_validation_and_scalar_metadata() {
    let alphabet = ['a', '\0', 'Я', '中', '🙂', 'e', '\u{301}'];
    let mut seed = 0xa8345678u32;
    let mut random = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 16) as usize
    };
    let mut samples = Vec::new();
    for _ in 0..64 {
        let n = random() % 181;
        samples.push(
            (0..n)
                .map(|_| alphabet[random() % alphabet.len()])
                .collect::<String>()
                .into_bytes(),
        );
    }
    for first in 0..=255u8 {
        samples.push(vec![first]);
    }
    for _ in 0..256 {
        let n = random() % 9;
        samples.push((0..n).map(|_| random() as u8).collect::<Vec<_>>());
    }
    let mut cases = String::new();
    for sample in &samples {
        let bytes = sample
            .iter()
            .map(u8::to_string)
            .chain(std::iter::once("0".into()))
            .collect::<Vec<_>>()
            .join(",");
        let valid = std::str::from_utf8(sample);
        cases.push_str(&format!(
            "CHECK(test_utf8((const uint8_t[]){{{bytes}}},{},{},{},{}) == 0);\n",
            sample.len(),
            if valid.is_ok() { "true" } else { "false" },
            valid.map(|text| text.chars().count()).unwrap_or(0),
            if sample.is_ascii() { "true" } else { "false" }
        ));
    }
    let c = generate("new u8 List bytes = []").unwrap();
    let runtime = &c[..c.find("int main(void)").unwrap()];
    let helper = r#"
#define CHECK(expr) do { if (!(expr)) { fprintf(stderr,"check failed at line %d: %s\n",__LINE__,#expr); return 1; } } while (0)
static int test_utf8(const uint8_t *bytes,size_t n,bool valid,size_t scalars,bool ascii) {
    SkUnicodeTextBinding out=sk_unicode_binding_empty(NULL);
    CHECK(sk_unicode_binding_assign_utf8(&out,(const unsigned char*)"old",3,SIZE_MAX,NULL));
    const SkUnicodeTextBlock *old=out.value.block;
    SkUnicodeTextError error;
    CHECK(sk_unicode_text_from_utf8(&out,bytes,n,&error) == valid);
    if (!valid) { CHECK(out.value.block == old && error.kind == SK_UNICODE_TEXT_INVALID_UTF8); }
    else {
        SkUtf8View view=sk_unicode_text_view(out.value);
        CHECK(view.info.bytes == n && view.info.scalars == scalars && view.info.ascii == ascii);
        CHECK(!memcmp(view.data,bytes,n));
        size_t cursor=0;
        for(size_t i=0;i<scalars;++i){uint32_t indexed,sequential;CHECK(sk_utf8_at(&view,i,&indexed,NULL,NULL));CHECK(sk_utf8_decode(bytes,n,&cursor,&sequential,NULL));CHECK(indexed == sequential);}
        SkUnicodePodList_u8 copied=sk_unicode_pod_list_u8_empty(NULL);
        CHECK(sk_unicode_text_bytes(&copied,sk_unicode_argument(out.value),NULL));
        CHECK(copied.length == n && copied.capacity == n && (!n || !memcmp(copied.data,bytes,n)));
        sk_unicode_pod_list_u8_drop(&copied);
    }
    sk_unicode_binding_drop(&out);return 0;
}
"#;
    run_c(
        &checked(&format!(
            "{runtime}\n{helper}\nint main(void) {{{cases}\nputs(\"ok\");return 0;}}"
        )),
        &["ok"],
    );
}

#[test]
fn replace_cost_uses_one_allocation_and_bounded_checkpoint_work() {
    let c = generate("").unwrap();
    let runtime = &c[..c.find("int main(void)").unwrap()];
    let runtime=runtime
        .replace("void *allocation = sk_alloc_bytes_in(region, bytes);", "if (test_armed) ++test_allocations; void *allocation = sk_alloc_bytes_in(region, bytes);")
        .replace("size_t start = *cursor, at = start;", "if (test_armed) ++test_decodes; size_t start = *cursor, at = start;")
        .replace("if (length > max_bytes)", "if (test_armed) ++test_measures; if (length > max_bytes)")
        .replace("size_t length = byte_end - byte_start;", "size_t length = byte_end - byte_start; if (test_armed) test_copied += length;")
        .replace("return (left > right) - (left < right);", "if (test_armed) ++test_comparisons; return (left > right) - (left < right);");
    let helper = r#"
#define CHECK(expr) do { if (!(expr)) { fprintf(stderr,"check failed at line %d: %s\n",__LINE__,#expr); return 1; } } while (0)
int main(void) {
    const size_t sizes[]={1,64,1024,8192};
    for(size_t s=0;s<4;++s) for(size_t empty=0;empty<2;++empty) {
        size_t n=sizes[s];unsigned char *raw=malloc(n);CHECK(raw);memset(raw,'a',n);
        SkUnicodeTextBinding text=sk_unicode_binding_empty(NULL),needle=sk_unicode_binding_empty(NULL),replacement=sk_unicode_binding_empty(NULL),out=sk_unicode_binding_empty(NULL);
        CHECK(sk_unicode_binding_assign_utf8(&text,raw,n,SIZE_MAX,NULL));free(raw);
        CHECK(sk_unicode_binding_assign_utf8(&needle,(const unsigned char*)(empty ? "" : "a"),empty ? 0 : 1,SIZE_MAX,NULL));
        unsigned char glyph[]={0xf0,0x9f,0x99,0x82};
        CHECK(sk_unicode_binding_assign_utf8(&replacement,glyph,4,SIZE_MAX,NULL));
        test_allocations=test_decodes=test_measures=test_copied=test_comparisons=0;test_armed=true;
        CHECK(sk_unicode_replace(&out,sk_unicode_argument(text.value),sk_unicode_argument(needle.value),sk_unicode_argument(replacement.value),NULL));test_armed=false;
        SkUtf8View view=sk_unicode_text_view(out.value);
        CHECK(view.info.bytes == (empty ? n+4*(n+1) : 4*n));
        CHECK(view.info.scalars == (empty ? 2*n+1 : n));
        CHECK(test_allocations == 1 && !test_measures && test_copied == view.info.bytes);
        CHECK(test_decodes <= 63*view.info.checkpoints && test_comparisons <= 16*n+64);
        sk_unicode_binding_drop(&out);sk_unicode_binding_drop(&replacement);sk_unicode_binding_drop(&needle);sk_unicode_binding_drop(&text);
    }
    puts("ok");return 0;
}
"#;
    run_c(
        &checked(&format!(
            "#include <stddef.h>\n#include <stdbool.h>\nstatic bool test_armed; static size_t test_allocations,test_decodes,test_measures,test_copied,test_comparisons;\n{runtime}\n{helper}"
        )),
        &["ok"],
    );
}

#[test]
fn byte_conversion_cost_is_linear_and_validates_only_once() {
    let c = generate("new u8 List bytes = []").unwrap();
    let runtime = &c[..c.find("int main(void)").unwrap()];
    let runtime=runtime.replace("void *allocation = sk_alloc_bytes_in(region, bytes);", "if (test_armed) ++test_allocations; void *allocation = sk_alloc_bytes_in(region, bytes);")
        .replace("size_t start = *cursor, at = start;", "if (test_armed) ++test_decodes; size_t start = *cursor, at = start;")
        .replace("if (length > max_bytes)", "if (test_armed) ++test_measures; if (length > max_bytes)");
    let helper = r#"
#define CHECK(expr) do { if (!(expr)) { fprintf(stderr,"check failed at line %d: %s\n",__LINE__,#expr); return 1; } } while (0)
int main(void) {
    const size_t sizes[]={0,1,64,1024,8192};
    for(size_t s=0;s<5;++s){
        size_t n=sizes[s];unsigned char *raw=malloc(n*2+1);CHECK(raw);
        for(size_t i=0;i<n;++i){raw[2*i]=0xd0;raw[2*i+1]=0xaf;}
        SkUnicodeTextBinding text=sk_unicode_binding_empty(NULL),out=sk_unicode_binding_empty(NULL);
        CHECK(sk_unicode_binding_assign_utf8(&text,raw,n*2,SIZE_MAX,NULL));free(raw);
        SkUnicodePodList_u8 bytes=sk_unicode_pod_list_u8_empty(NULL);
        test_allocations=test_decodes=test_measures=0;test_armed=true;
        CHECK(sk_unicode_text_bytes(&bytes,sk_unicode_argument(text.value),NULL));test_armed=false;
        CHECK(test_allocations == (n ? 1 : 0) && !test_decodes && !test_measures && bytes.length == 2*n && bytes.capacity == 2*n);
        test_allocations=test_decodes=test_measures=0;test_armed=true;
        CHECK(sk_unicode_text_from_utf8(&out,bytes.data,bytes.length,NULL));test_armed=false;
        CHECK(test_allocations == (n ? 1 : 0) && test_measures == 1 && test_decodes == n);
        SkUtf8View view=sk_unicode_text_view(out.value);CHECK(view.info.scalars == n && view.info.bytes == 2*n);
        sk_unicode_pod_list_u8_drop(&bytes);sk_unicode_binding_drop(&out);sk_unicode_binding_drop(&text);
    }
    puts("ok");return 0;
}
"#;
    run_c(
        &checked(&format!(
            "#include <stddef.h>\n#include <stdbool.h>\nstatic bool test_armed; static size_t test_allocations,test_decodes,test_measures;\n{runtime}\n{helper}"
        )),
        &["ok"],
    );
}

#[test]
fn replace_preserves_unicode_nul_and_nonoverlapping_semantics() {
    run(
        r#"
output(replace("aaaaa", "aa", "b"))
output(replace("a", "a", "aa"))
output(replace("Я\0中🙂\0", "\0", "|"))
output(replace("ЯЯ", "Я", "A"), "|", len(replace("ЯЯ", "Я", "A")))
output(replace("abc", "missing", "Я"))
output(replace("abc", "b", ""))
output(replace("ab", "", "-"))
output(replace("Я🙂", "", "\0"))
output(replace("", "", "Я"), "|", replace("", "a", "b"))
output(replace("é", "", "-"))
new Text text = concat("old", " value")
text = replace(text, "old", "new")
output(text)
"#,
        &[
            "bba",
            "aa",
            "Я|中🙂|",
            "AA|2",
            "abc",
            "ac",
            "-a-b-",
            "\0Я\0🙂\0",
            "Я|",
            "-e-́-",
            "new value",
        ],
    );
}

#[test]
fn replace_captures_all_readers_before_later_edits() {
    run(
        r#"
fn change(edit Text text) returns Text { text = "changed"
return "中" }
fn change_list(edit Text List words) returns Text { words = ["changed"]
return "!" }
new Text text = concat("Я", "中🙂")
output(replace(text, change(edit text), "!"), "|", text)
new Text List words = ["Я中🙂", "中"]
output(replace(words[0], words[1], change_list(edit words)), "|", words[0])
"#,
        &["Я!🙂|changed", "Я!🙂|changed"],
    );
}

#[test]
fn bytes_roundtrip_is_independent_and_has_no_terminator() {
    run(
        r#"
new Text source = concat("Я\0", "中🙂")
new u8 List bytes = text_bytes(source)
new u8 List saved = bytes
output(len(bytes), "|", bytes[0], "|", bytes[1], "|", bytes[2])
new Text text = text_from_utf8(bytes) on error { return 1 }
bytes[0] = 65
source = "changed"
output(text, "|", len(text), "|", byte_len(text))
new Text original = text_from_utf8(saved) on error { return 2 }
output(original == text)
new Text literal = text_from_utf8([65, 0, 66]) on error { return 3 }
output(literal)
new Text empty = text_from_utf8([]) on error { return 4 }
output(len(empty), "|", len(text_bytes("")))
"#,
        &["10|208|175|0", "Я\0中🙂|4|10", "true", "A\0B", "0|0"],
    );
}

#[test]
fn invalid_utf8_recovers_and_preserves_the_destination() {
    run(
        r#"
new Text target = "old"
new u8 List invalid = [255]
target = text_from_utf8(invalid) on error { output("invalid leading byte") }
target = text_from_utf8([192, 128]) on error { output("overlong") }
target = text_from_utf8([237, 160, 128]) on error { output("surrogate") }
target = text_from_utf8([244, 144, 128, 128]) on error { output("too large") }
target = text_from_utf8([240, 159]) on error { output("truncated") }
target = text_from_utf8([128]) on error { output("continuation") }
output(target)
target = text_from_utf8([0]) on error { return 1 }
output(len(target), "|", byte_len(target), "|", target)
"#,
        &[
            "invalid leading byte",
            "overlong",
            "surrogate",
            "too large",
            "truncated",
            "continuation",
            "old",
            "1|1|\0",
        ],
    );
}

#[test]
fn new_text_operations_enforce_types_arity_and_checked_contexts() {
    for source in [
        "replace(\"a\", \"b\")",
        "output(replace(1, \"a\", \"b\"))",
        "new Path path = \"a\"\noutput(replace(path, \"a\", \"b\"))",
        "replace(\"a\", true, \"b\")",
        "replace(\"a\", \"a\", 1)",
        "new Text text = replace(\"a\", \"a\", \"b\") on error { return 1 }",
        "text_bytes()",
        "text_bytes([65])",
        "new Path path = \"a\"\ntext_bytes(path)",
        "new u8 List bytes = text_bytes(\"a\") on error { return 1 }",
        "new Text text = text_from_utf8([65])",
        "text_from_utf8() on error { return 1 }",
        "new Int List bytes = [65]\nnew Text text = text_from_utf8(bytes) on error { return 1 }",
        "new Text text = text_from_utf8([256]) on error { return 1 }",
        "new Text text = text_from_utf8([-1]) on error { return 1 }",
        "new Text text = text_from_utf8([1.5]) on error { return 1 }",
        "new Text text = text_from_utf8([true]) on error { return 1 }",
        "new Text text = text_from_utf8([65]) on error { output(\"failed\") }",
    ] {
        let error = generate(source).unwrap_err();
        assert!(
            error.starts_with("Semantic error") && error.contains("SC-SEM-"),
            "{error}\n{source}"
        );
    }
}

#[test]
fn regions_and_task_channel_boundaries_keep_owned_byte_and_text_values() {
    run(
        r#"
fn transform(u8 List bytes) returns Text {
    new Text value = text_from_utf8(bytes) on error { return "failed" }
    return replace(value, "Я", "A")
}
fn make(Memory arena) returns u8 List {
    place in arena {
        new u8 List result = text_bytes("Я\0中🙂")
        return result
    }
}
Memory arena = memory(4kb)
new u8 List saved = []
saved = make(arena)
arena.clear()
Task(Text) worker = run transform(saved)
saved[0] = 65
new Text result = wait worker
output(result)
Channel(u8 List) messages = channel(1)
new u8 List payload = text_bytes(result)
messages.send(payload)
payload[0] = 66
new u8 List received = messages.receive()
messages.close()
new Text restored = text_from_utf8(received) on error { return 1 }
output(restored)
"#,
        &["A\0中🙂", "A\0中🙂"],
    );
}
