mod support;

const INSTRUMENTATION: &str = r#"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
static size_t cost_allocations, cost_requests, cost_copied;
static void *cost_malloc(size_t bytes) { ++cost_allocations; cost_requests += bytes; return malloc(bytes); }
static void *cost_realloc(void *value, size_t bytes) { ++cost_allocations; cost_requests += bytes; return realloc(value, bytes); }
static void *cost_memcpy(void *out, const void *source, size_t bytes) { cost_copied += bytes; return memcpy(out, source, bytes); }
static void cost_reset(void) { cost_allocations = cost_requests = cost_copied = 0; }
#define malloc cost_malloc
#define realloc cost_realloc
#undef memcpy
#define memcpy cost_memcpy
"#;

const BENCHMARK: &str = r#"
int main(void) {
    const size_t sizes[] = {32,1024}, widths[] = {16,4096};
    puts("backend,elements,payload_bytes,iterations,allocation_requests,requested_bytes,memcpy_bytes,cpu_ms");
    for (size_t a = 0; a < 2; ++a) for (size_t b = 0; b < 2; ++b) {
        size_t count = sizes[a], width = widths[b], iterations = width == 16 ? 64 : 8;
        unsigned char *bytes = malloc(width + 1);
        if (!bytes) return 1;
        for (size_t i = 0; i < width; i += 2) { bytes[i] = 0xd0; bytes[i+1] = 0xaf; }
        bytes[width] = 0;
        SkadiList_text old = sk_list_text_new();
        SkUnicodeTextList current = sk_unicode_list_empty(NULL);
        SkUnicodeTextBinding value = sk_unicode_binding_empty(NULL); SkUnicodeTextError error;
        if (!sk_unicode_binding_assign_utf8(&value, bytes, width, SIZE_MAX, &error)) return 2;
        for (size_t i = 0; i < count; ++i) {
            if (sk_list_text_push(&old, (const char*)bytes) != 0 || !sk_unicode_list_push(&current, value.value, &error)) return 3;
        }
        cost_reset(); clock_t begin = clock();
        for (size_t i = 0; i < iterations; ++i) {
            SkadiList_text copy = sk_list_text_copy(old, NULL);
            if (copy.len != count || memcmp(copy.data[count - 1], bytes, width)) return 4;
            sk_list_text_free(&copy);
        }
        double elapsed = (double)(clock() - begin) * 1000 / CLOCKS_PER_SEC;
        printf("legacy,%zu,%zu,%zu,%zu,%zu,%zu,%.3f\n", count,width,iterations,cost_allocations,cost_requests,cost_copied,elapsed);
        cost_reset(); begin = clock();
        for (size_t i = 0; i < iterations; ++i) {
            SkUnicodeTextList copy = sk_unicode_list_empty(NULL);
            if (!sk_unicode_list_copy(&copy, &current, &error) || copy.length != count) return 5;
            SkUtf8View view = sk_unicode_text_view(copy.data[count - 1]);
            if (view.info.scalars != width / 2 || memcmp(view.data, bytes, width)) return 6;
            sk_unicode_list_drop(&copy);
        }
        elapsed = (double)(clock() - begin) * 1000 / CLOCKS_PER_SEC;
        printf("unicode,%zu,%zu,%zu,%zu,%zu,%zu,%.3f\n", count,width,iterations,cost_allocations,cost_requests,cost_copied,elapsed);
        sk_list_text_free(&old); sk_unicode_list_drop(&current); sk_unicode_binding_drop(&value); free(bytes);
    }
    return 0;
}
"#;

#[test]
#[ignore = "opt-in instrumented native cost report, not a timing regression gate"]
fn list_copy_cost_report() {
    let cc = support::compiler().expect("cost report requires a C compiler");
    let mut generated = support::generate("new Text List values = []").replace("\r\n", "\n");
    if let Ok(revision) = std::env::var("SKADI_UNICODE_COST_BASELINE") {
        let path = format!("{revision}:src/codegen/unicode_text_memory.c");
        let baseline = std::process::Command::new("git")
            .args(["show", &path])
            .output()
            .unwrap();
        assert!(
            baseline.status.success(),
            "requested baseline revision is unavailable"
        );
        let baseline = String::from_utf8(baseline.stdout)
            .unwrap()
            .replace("\r\n", "\n");
        let current = include_str!("../src/codegen/unicode_text_memory.c").replace("\r\n", "\n");
        assert!(
            generated.contains(&current),
            "memory carrier instrumentation seam changed"
        );
        generated = generated.replacen(&current, &baseline, 1);
    }
    let main = generated.find("int main(").unwrap();
    let c = support::check_heap_allocations_at_exit(&format!(
        "{INSTRUMENTATION}\n{}\n{BENCHMARK}",
        &generated[..main]
    ));
    let workspace = support::Workspace::new();
    let exe = support::build(&cc, &c, &workspace.0, &["-O2"]).unwrap();
    let output = support::execute(&exe, &workspace.0, &[], "");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let csv = String::from_utf8(output.stdout)
        .unwrap()
        .replace("\r\n", "\n");
    print!("{csv}");
    if let Ok(path) = std::env::var("SKADI_UNICODE_COST_REPORT") {
        std::fs::write(path, csv).expect("write requested generated cost report");
    }
}
