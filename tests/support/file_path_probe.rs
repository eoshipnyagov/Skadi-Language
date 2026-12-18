#![allow(dead_code)]

pub const DECLARATIONS: &str =
    "external fn fp_begin()\nexternal fn fp_end()\nexternal fn fp_read(i32 index) returns i64\n";
pub const METRICS: [&str; 8] = [
    "allocations",
    "requested_bytes",
    "memcpy_bytes",
    "memchr_bytes",
    "strlen_bytes",
    "wcslen_units",
    "utf8_measure_bytes",
    "checkpoint_bytes",
];

fn hook(c: String, seam: &str, insertion: &str) -> String {
    assert_eq!(
        c.matches(seam).count(),
        1,
        "File/Path probe seam changed: {seam}"
    );
    c.replacen(seam, &format!("{seam}\n{insertion}"), 1)
}

pub fn instrument(c: &str) -> String {
    let helpers = r#"
#include <string.h>
#include <wchar.h>
static int fp_active;
static int64_t fp_values[8], fp_snapshot[8];
void fp_begin(void) { memset(fp_values,0,sizeof(fp_values)); fp_active = 1; }
void fp_end(void) { fp_active = 0; memcpy(fp_snapshot,fp_values,sizeof(fp_values)); }
int64_t fp_read(int index) { return fp_snapshot[index]; }
static void *fp_memcpy(void *d, const void *s, size_t n) {
    if (fp_active) fp_values[2] += n;
    return memcpy(d,s,n);
}
static void *fp_memchr(const void *s, int v, size_t n) {
    if (fp_active) fp_values[3] += n;
    return memchr(s,v,n);
}
static size_t fp_strlen(const char *s) {
    size_t n = strlen(s); if (fp_active) fp_values[4] += n; return n;
}
static size_t fp_wcslen(const wchar_t *s) {
    size_t n = wcslen(s); if (fp_active) fp_values[5] += n; return n;
}
#undef memcpy
#define memcpy fp_memcpy
#undef memchr
#define memchr fp_memchr
#undef strlen
#define strlen fp_strlen
#define wcslen fp_wcslen
"#;
    let c = hook(c.to_owned(), "#define SK_UTF8_STRIDE 64u", helpers);
    let c = hook(
        c,
        "static void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
        "if (fp_active) { ++fp_values[0]; fp_values[1] += bytes; }",
    );
    let c = hook(
        c,
        "SkUtf8Info *out, SkUtf8Error *error) {",
        "if (fp_active) fp_values[6] += length;",
    );
    hook(
        c,
        "SkUtf8View *out, SkUtf8Error *error) {",
        "if (fp_active && info.checkpoints) fp_values[7] += info.bytes;",
    )
}
