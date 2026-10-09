mod support;

const RUNTIME: &str = include_str!("../src/codegen/unicode_runtime.c");
const HARNESS: &str = r#"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#define malloc sk_unicode_forbidden_malloc
#define realloc sk_unicode_forbidden_realloc
#define free sk_unicode_forbidden_free
/* RUNTIME */
#undef malloc
#undef realloc
#undef free

static int self_test(void) {
    const unsigned char invalid[][4] = {{0x80}, {0xc0,0x80}, {0xe0,0x80,0x80}, {0xed,0xa0,0x80}, {0xf4,0x90,0x80,0x80}, {0xf5,0x80,0x80,0x80}, {0xe2,0x82}, {0xc2,0x41}};
    const size_t lengths[] = {1,2,3,3,4,4,2,2};
    for (size_t i = 0; i < 8; ++i) {
        SkUtf8Info info = {99,99,99,false}; SkUtf8Error error;
        if (sk_utf8_measure(invalid[i], lengths[i], SIZE_MAX, &info, &error) || error.kind != SK_UTF8_INVALID || error.byte_offset != 0 || info.bytes != 99) return 1;
        size_t cursor = 0; uint32_t scalar = 777;
        if (sk_utf8_decode(invalid[i], lengths[i], &cursor, &scalar, &error) || cursor != 0 || scalar != 777) return 2;
        unsigned char prefixed[6] = {'o','k'}; memcpy(prefixed + 2, invalid[i], lengths[i]);
        if (sk_utf8_measure(prefixed, lengths[i] + 2, SIZE_MAX, &info, &error) || error.byte_offset != 2) return 3;
    }
    SkUtf8Info info = {99,99,99,false}; SkUtf8Error error;
    if (sk_utf8_measure((const unsigned char*)"abc", 3, 2, &info, &error) || error.kind != SK_UTF8_LENGTH_LIMIT || info.bytes != 99) return 4;
    if (sk_utf8_measure(NULL, 1, 1, &info, &error) || error.kind != SK_UTF8_INVALID) return 5;
    if (!sk_utf8_measure(NULL, 0, 0, &info, &error) || info.scalars || !info.ascii) return 6;
    unsigned char data[260];
    for (size_t i = 0; i < 130; ++i) { data[i*2] = 0xd0; data[i*2+1] = 0xaf; }
    if (!sk_utf8_measure(data, sizeof(data), SIZE_MAX, &info, &error) || info.checkpoints != 2) return 7;
    size_t offsets[2] = {777,777}; SkUtf8View view = {NULL, {99,99,99,false}, NULL};
    if (sk_utf8_bind_validated(data, info, offsets, 1, &view, &error) || error.kind != SK_UTF8_INDEX_STORAGE || view.info.bytes != 99 || offsets[0] != 777) return 8;
    if (sk_utf8_bind_validated(data, info, NULL, 2, &view, &error) || error.kind != SK_UTF8_INDEX_STORAGE) return 9;
    if (!sk_utf8_bind_validated(data, info, offsets, 2, &view, &error) || offsets[0] != 128 || offsets[1] != 256) return 10;
    uint32_t scalar = 777; size_t decoded = 777;
    if (sk_utf8_at_signed(&view, -1, &scalar, &decoded, &error) || !error.negative || error.signed_index != -1 || scalar != 777 || decoded != 777) return 11;
    if (sk_utf8_at_signed(&view, INT64_MIN, &scalar, &decoded, &error) || error.signed_index != INT64_MIN || scalar != 777) return 12;
    if (sk_utf8_at(&view, UINT64_MAX, &scalar, &decoded, &error) || error.index != UINT64_MAX || scalar != 777) return 13;
    if (sk_utf8_at(&view, 130, &scalar, &decoded, &error) || scalar != 777 || error.kind != SK_UTF8_BOUNDS) return 14;
    for (uint32_t code = 0; code <= 0x110000; ++code) {
        unsigned char encoded[4] = {77,77,77,77}; size_t length = 777;
        int valid = code <= 0x10ffff && !(code >= 0xd800 && code <= 0xdfff);
        if (sk_unicode_scalar(code) != valid || sk_utf8_encode(code, encoded, &length, &error) != valid) return 15;
        if (!valid) { if (encoded[0] != 77 || length != 777 || error.kind != SK_UTF8_INVALID_SCALAR) return 16; continue; }
        size_t cursor = 0;
        if (!sk_utf8_decode(encoded, length, &cursor, &scalar, &error) || scalar != code || cursor != length) return 17;
    }
    unsigned char encoded[4] = {77,77,77,77}; size_t length = 777;
    if (sk_utf8_encode(UINT32_MAX, encoded, &length, &error) || encoded[0] != 77 || length != 777) return 18;
    const unsigned char nul[] = {'a',0,'b'};
    if (!sk_utf8_measure(nul, 3, 3, &info, &error) || info.scalars != 3) return 19;
    if (!sk_utf8_bind_validated(nul, info, NULL, 0, &view, &error) || !sk_utf8_at(&view, 1, &scalar, &decoded, &error) || scalar != 0) return 20;
    scalar = 777;
    if (sk_utf8_at(&view, 3, &scalar, &decoded, &error) || scalar != 777) return 21;
    size_t start, end;
    if (!sk_utf8_slice_span(&view, -1, INT64_MAX, &start, &end, &error) || start != 0 || end != 3) return 22;
    if (!sk_utf8_slice_bounds(&view, sk_utf8_bound_signed(-1), sk_utf8_bound_unsigned(UINT64_MAX), &start, &end, &error) || start != 0 || end != 3) return 23;
    if (!sk_utf8_slice_bounds(&view, sk_utf8_bound_unsigned(UINT64_MAX), sk_utf8_bound_signed(0), &start, &end, &error) || start != 3 || end != 3) return 24;
    puts("ok"); return 0;
}
int main(int argc, char **argv) {
    if (argc == 2 && strcmp(argv[1], "--self-test") == 0) return self_test();
    if (argc != 2) return 30;
    FILE *file = fopen(argv[1], "rb"); if (!file) return 31;
    if (fseek(file, 0, SEEK_END)) return 32;
    long n = ftell(file); if (n < 0 || fseek(file, 0, SEEK_SET)) return 33;
    unsigned char *input = malloc((size_t)n + 1); if (!input) return 34;
    if (fread(input, 1, (size_t)n, file) != (size_t)n) return 35;
    fclose(file);
    SkUtf8Info info; SkUtf8Error error;
    if (!sk_utf8_measure(input, (size_t)n, SIZE_MAX, &info, &error)) return 36;
    size_t *offsets = info.checkpoints ? malloc(info.checkpoints * sizeof(size_t)) : NULL;
    if (info.checkpoints && !offsets) return 37;
    SkUtf8View view;
    if (!sk_utf8_bind_validated(input, info, offsets, info.checkpoints, &view, &error)) return 38;
    printf("META,%zu,%zu,%u,%zu\n", info.bytes, info.scalars, info.ascii ? 1u : 0u, info.checkpoints);
    for (size_t i = 0; i < info.checkpoints; ++i) printf("POINT,%zu,%zu\n", i, offsets[i]);
    for (size_t i = 0; i < info.scalars; ++i) {
        uint32_t code; size_t decoded;
        if (!sk_utf8_at(&view, i, &code, &decoded, &error) || decoded > SK_UTF8_STRIDE) return 39;
        printf("AT,%zu,%u,%zu\n", i, (unsigned)code, decoded);
        unsigned char encoded[4]; size_t length;
        if (!sk_utf8_encode(code, encoded, &length, &error)) return 41;
        printf("ENC,%zu,", i);
        for (size_t j = 0; j < length; ++j) printf("%02x", (unsigned)encoded[j]);
        putchar('\n');
    }
    const int64_t limits[] = {INT64_MIN,-1,0,1,63,64,65,INT64_MAX};
    for (size_t i = 0; i < 8; ++i) for (size_t j = 0; j < 8; ++j) {
        size_t start, end;
        if (!sk_utf8_slice_span(&view, limits[i], limits[j], &start, &end, &error)) return 40;
        printf("SLICE,%zu,%zu,%zu,%zu\n", i,j,start,end);
    }
    free(offsets); free(input); return 0;
}
"#;

#[test]
fn native_utf8_helpers_match_rust_oracles_and_keep_failures_atomic() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let source = HARNESS.replace("/* RUNTIME */", RUNTIME);
    for optimization in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(
            &cc,
            &source,
            &workspace.0,
            &[optimization, "-Wall", "-Wextra", "-Werror"],
        )
        .unwrap();
        support::assert_lines(
            &support::execute(&exe, &workspace.0, &["--self-test"], ""),
            &["ok"],
        );
        for pattern in [
            "a\0b",
            "\u{e9}",
            "\u{42f}",
            "\u{4e2d}",
            "\u{10348}",
            "a\u{301}\0\u{10ffff}",
            "\0\u{7f}\u{80}\u{7ff}\u{800}\u{d7ff}\u{e000}\u{ffff}\u{10000}\u{10ffff}",
        ] {
            for count in [0, 1, 63, 64, 65, 127, 128, 129, 4096] {
                let input: String = pattern.chars().cycle().take(count).collect();
                let file = workspace.0.join("input.utf8");
                std::fs::write(&file, input.as_bytes()).unwrap();
                let mut lines = vec![format!(
                    "META,{},{},{},{}",
                    input.len(),
                    count,
                    usize::from(input.is_ascii()),
                    if input.is_ascii() || count <= 64 {
                        0
                    } else {
                        (count - 1) / 64
                    }
                )];
                let positions: Vec<_> = input
                    .char_indices()
                    .map(|(offset, _)| offset)
                    .chain([input.len()])
                    .collect();
                if !input.is_ascii() {
                    for (slot, i) in (64..count).step_by(64).enumerate() {
                        lines.push(format!("POINT,{slot},{}", positions[i]));
                    }
                }
                for (i, cp) in input.chars().enumerate() {
                    lines.push(format!(
                        "AT,{i},{},{}",
                        cp as u32,
                        if input.is_ascii() { 0 } else { i % 64 + 1 }
                    ));
                    let mut encoded = [0; 4];
                    let bytes = cp.encode_utf8(&mut encoded).as_bytes();
                    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
                    lines.push(format!("ENC,{i},{hex}"));
                }
                let limits = [i64::MIN, -1, 0, 1, 63, 64, 65, i64::MAX];
                for (i, start) in limits.into_iter().enumerate() {
                    for (j, end) in limits.into_iter().enumerate() {
                        let a = start.clamp(0, count as i64) as usize;
                        let b = end.clamp(a as i64, count as i64) as usize;
                        lines.push(format!("SLICE,{i},{j},{},{}", positions[a], positions[b]));
                    }
                }
                let output = support::execute(&exe, &workspace.0, &[file.to_str().unwrap()], "");
                support::assert_lines(
                    &output,
                    &lines.iter().map(String::as_str).collect::<Vec<_>>(),
                );
            }
        }
    }
}
