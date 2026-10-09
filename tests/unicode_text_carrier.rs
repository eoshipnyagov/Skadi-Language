mod support;

const CODEC: &str = include_str!("../src/codegen/unicode_runtime.c");
const CARRIER: &str = include_str!("../src/codegen/unicode_text_runtime.c");
const HARNESS: &str = r#"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
/* CODEC */
/* CARRIER */
typedef union { max_align_t alignment; size_t bytes; } Header;
typedef struct { size_t calls, live, bytes; bool fail; } Allocations;
static void *allocate(void *opaque, size_t bytes) {
    Allocations *state = opaque;
    if (state->fail) { state->fail = false; return NULL; }
    Header *header = malloc(sizeof(*header) + bytes);
    if (!header) return NULL;
    header->bytes = bytes; ++state->calls; ++state->live; state->bytes += bytes;
    return header + 1;
}
static void release(void *opaque, void *allocation) {
    Allocations *state = opaque; Header *header = (Header*)allocation - 1;
    --state->live; state->bytes -= header->bytes; free(header);
}
static int run(void) {
    Allocations first = {0}, second = {0};
    SkUnicodeAllocator a = {&first, allocate, release}, b = {&second, allocate, release};
    SkUnicodeText text = {0}, copy = {0}; SkUnicodeTextError error;
    const unsigned char input[] = {'A', 0, 0xd0,0xaf, 0xf0,0x90,0x8d,0x88};
    if (!sk_unicode_text_assign_utf8(&text, input, sizeof(input), SIZE_MAX, a, &error) || first.calls != 1) return 1;
    SkUtf8View view = sk_unicode_text_view(text);
    if (view.info.bytes != 8 || view.info.scalars != 4 || view.info.checkpoints || memcmp(view.data, input, 8)) return 2;
    uint32_t scalar = 777; size_t decoded;
    if (!sk_utf8_at(&view, 1, &scalar, &decoded, NULL) || scalar != 0) return 3;
    if (!sk_utf8_at_signed(&view, 3, &scalar, &decoded, NULL) || scalar != 0x10348) return 4;
    unsigned char encoded[4]; size_t length;
    if (!sk_utf8_encode(scalar, encoded, &length, NULL) || length != 4 || !sk_unicode_scalar(scalar)) return 5;
    size_t start, end;
    if (!sk_utf8_slice_span(&view, 1, 3, &start, &end, NULL) || start != 1 || end != 4) return 6;
    if (!sk_utf8_slice_bounds(&view, sk_utf8_bound_signed(-1), sk_utf8_bound_unsigned(UINT64_MAX), &start, &end, NULL) || end != 8) return 7;
    const SkUnicodeTextBlock *old = text.block;
    first.fail = true;
    if (sk_unicode_text_assign_utf8(&text, (const unsigned char*)"next", 4, SIZE_MAX, a, &error) || error.kind != SK_UNICODE_TEXT_NO_MEMORY || text.block != old || first.live != 1) return 8;
    const unsigned char bad[] = {'x', 0x80};
    if (sk_unicode_text_assign_utf8(&text, bad, 2, SIZE_MAX, a, &error) || error.kind != SK_UNICODE_TEXT_INVALID_UTF8 || error.byte_offset != 1 || text.block != old || first.calls != 1) return 9;
    if (sk_unicode_text_assign_utf8(&text, input, 8, 7, a, &error) || error.kind != SK_UNICODE_TEXT_LENGTH_LIMIT || text.block != old) return 10;
    if (sk_unicode_text_assign_utf8(&text, input, 8, SIZE_MAX, b, &error) || error.kind != SK_UNICODE_TEXT_ALLOCATOR_MISMATCH || text.block != old || second.calls) return 11;
    if (!sk_unicode_text_clone(&copy, &text, b, &error) || second.calls != 1 || copy.block == text.block) return 12;
    first.fail = true;
    if (sk_unicode_text_clone(&text, &copy, a, &error) || error.kind != SK_UNICODE_TEXT_NO_MEMORY || text.block != old || first.live != 1) return 13;
    if (sk_unicode_text_move(&text, &copy, &error) || error.kind != SK_UNICODE_TEXT_ALLOCATOR_MISMATCH || text.block != old || !copy.block) return 14;
    size_t calls = first.calls;
    if (!sk_unicode_text_clone(&text, &text, a, &error) || first.calls != calls) return 15;
    sk_unicode_text_drop(&text);
    view = sk_unicode_text_view(copy);
    if (memcmp(view.data, input, 8)) return 16;
    if (!sk_unicode_text_move(&text, &copy, &error) || copy.block || !text.block || second.calls != 1) return 17;
    sk_unicode_text_drop(&text); sk_unicode_text_drop(&text);
    if (first.live || second.live) return 18;
    for (size_t count = 0; count <= 130; ++count) {
        unsigned char data[520]; size_t bytes = 0;
        for (size_t i = 0; i < count; ++i) bytes += (sk_utf8_encode(i % 3 == 0 ? 0 : i % 3 == 1 ? 0x42f : 0x10348, data + bytes, &length, NULL) ? length : 0);
        size_t before = first.calls;
        if (!sk_unicode_text_assign_utf8(&text, data, bytes, SIZE_MAX, a, &error) || first.calls != before + (count != 0)) return 19;
        view = sk_unicode_text_view(text);
        if (view.info.scalars != count || view.info.bytes != bytes || view.info.checkpoints != (count <= 64 ? 0 : (count - 1) / 64)) return 20;
        before = first.calls;
        for (size_t i = 0; i < count; ++i) {
            if (!sk_utf8_at(&view, i, &scalar, &decoded, NULL) || decoded > 64 || scalar != (i % 3 == 0 ? 0 : i % 3 == 1 ? 0x42f : 0x10348)) return 21;
        }
        if (first.calls != before) return 22;
        if (!sk_unicode_text_clone(&copy, &text, b, &error)) return 23;
        sk_unicode_text_drop(&text);
        if (sk_unicode_text_view(copy).info.scalars != count) return 24;
        sk_unicode_text_drop(&copy);
    }
    size_t total = 777;
    if (sk_unicode_text_size((SkUtf8Info){SIZE_MAX,1,0,false}, &total, &error) || error.kind != SK_UNICODE_TEXT_SIZE_OVERFLOW || total != 777) return 25;
    if (sk_unicode_text_size((SkUtf8Info){1,1,SIZE_MAX,false}, &total, &error) || total != 777) return 26;
    if (!sk_unicode_text_assign_utf8(&text, (const unsigned char*)"abc", 3, SIZE_MAX, a, &error)) return 27;
    if (!sk_unicode_text_assign_utf8(&text, sk_unicode_text_view(text).data, 3, SIZE_MAX, a, &error) || memcmp(sk_unicode_text_view(text).data, "abc", 3)) return 28;
    sk_unicode_text_drop(&text);
    if (first.live || second.live || first.bytes || second.bytes) return 29;
    puts("ok"); return 0;
}
int main(void) { return run(); }
"#;

#[test]
fn owned_carrier_preserves_metadata_allocator_and_failure_atomicity() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let c = HARNESS
        .replace("/* CODEC */", CODEC)
        .replace("/* CARRIER */", CARRIER);
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe =
            support::build(&cc, &c, &workspace.0, &[opt, "-Wall", "-Wextra", "-Werror"]).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["ok"]);
    }
}
