#![allow(dead_code)]

pub const DECLARATIONS: &str =
    "external fn mp_begin()\nexternal fn mp_end()\nexternal fn mp_read(i32 index) returns i64\n";
pub const METRICS: [&str; 9] = [
    "host_calls",
    "host_requested",
    "peak_extra_live",
    "region_requests",
    "region_payload_bytes",
    "bump_bytes",
    "memcpy_bytes",
    "growth_calls",
    "growth_steps",
];

fn insert(c: String, seam: &str, text: &str) -> String {
    assert_eq!(
        c.matches(seam).count(),
        1,
        "Memory probe seam changed: {seam}"
    );
    c.replacen(seam, &format!("{seam}\n{text}"), 1)
}

pub fn instrument(c: &str) -> String {
    // Wrapper headers preserve malloc alignment. Their own bytes are excluded.
    // All host allocations are tracked, even outside the measured interval.
    let hooks = r#"
#include <stddef.h>
typedef union { max_align_t alignment; struct { size_t size; } info; } MpHeader;
static int mp_active, mp_registered;
static size_t mp_live, mp_base, mp_peak;
static size_t mp_budget = SIZE_MAX;
static int64_t mp_values[9], mp_snapshot[9];
static void mp_no_leaks(void) { if (mp_live) { fprintf(stderr,"Memory probe leaked %llu host bytes\n",(unsigned long long)mp_live); exit(2); } }
void mp_begin(void) {
    if (!mp_registered) { atexit(mp_no_leaks); mp_registered = 1; }
    memset(mp_values,0,sizeof(mp_values)); mp_base = mp_peak = mp_live; mp_active = 1;
}
void mp_end(void) {
    mp_active = 0; mp_values[2] = mp_peak-mp_base;
    memcpy(mp_snapshot,mp_values,sizeof(mp_values));
}
int64_t mp_read(int index) { return mp_snapshot[index]; }
static void *mp_malloc(size_t n) {
    if (mp_active) { ++mp_values[0]; mp_values[1] += n; }
    if (mp_budget != SIZE_MAX) { if (!mp_budget) { mp_budget = SIZE_MAX; return NULL; } --mp_budget; }
    if (n > SIZE_MAX-sizeof(MpHeader)) return NULL;
    MpHeader *p = malloc(sizeof(*p)+n); if (!p) return NULL;
    p->info.size = n; mp_live += n;
    if (mp_active && mp_live > mp_peak) mp_peak = mp_live;
    return p+1;
}
static void *mp_calloc(size_t count, size_t size) {
    if (size && count > SIZE_MAX/size) return NULL;
    size_t n = count*size; void *p = mp_malloc(n); if (p) memset(p,0,n); return p;
}
static void mp_free(void *p) { if (p) { MpHeader *h = (MpHeader*)p-1; mp_live -= h->info.size; free(h); } }
static void *mp_memcpy(void *d, const void *s, size_t n) {
    if (mp_active) mp_values[6] += n; return memcpy(d,s,n);
}
#define malloc mp_malloc
#define calloc mp_calloc
#define free mp_free
#undef memcpy
#define memcpy mp_memcpy
"#;
    let c = insert(
        c.to_owned(),
        "typedef struct SkTempEntry SkTempEntry;",
        hooks,
    );
    let c = insert(
        c,
        "static SkMemoryChunk* sk_mem_grow(SkMemoryRegion *region, size_t minimum) {",
        "if (mp_active) ++mp_values[7];",
    );
    // Historical baseline loops here; an O(1) replacement has zero loop steps.
    let start = c.find("static SkMemoryChunk* sk_mem_grow(").unwrap();
    let end = c[start..].find("static void* sk_alloc_bytes_in(").unwrap() + start;
    let growth = c[start..end].replace(
        "capacity *= 2;",
        "if (mp_active) ++mp_values[8]; capacity *= 2;",
    );
    let c = format!("{}{}{}", &c[..start], growth, &c[end..]);
    let c = insert(
        c,
        "static void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
        "if (mp_active && context) { ++mp_values[3]; mp_values[4] += bytes; }",
    );
    let seam = "chunk->offset = start + total;";
    assert_eq!(c.matches(seam).count(), 1);
    c.replace(seam,"if (mp_active) mp_values[5] += start+total-chunk->offset;\n        chunk->offset = start + total;")
        .replace(
            "chunk->offset = offset + extra;",
            "if (mp_active) mp_values[5] += extra;\n    chunk->offset = offset + extra;",
        )
}
