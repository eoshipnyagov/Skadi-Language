#![allow(dead_code)]

pub const DECLARATIONS: &str =
    "external fn tc_begin()\nexternal fn tc_end()\nexternal fn tc_read(i32 index) returns i64\n";
pub const METRICS: [&str; 11] = [
    "host_calls",
    "requested_bytes",
    "peak_extra_live",
    "memcpy_bytes",
    "utf8_measure_bytes",
    "preflights",
    "send_calls",
    "try_calls",
    "receive_calls",
    "clock_calls",
    "launches",
];

fn hook(c: String, seam: &str, code: &str) -> String {
    assert_eq!(
        c.matches(seam).count(),
        1,
        "concurrency probe seam changed: {seam}"
    );
    c.replacen(seam, &format!("{seam}\n{code}"), 1)
}
pub fn instrument(c: &str) -> String {
    // Begin/end only with all previous workers joined; counters themselves are atomic.
    let helpers = r#"
#include <stdatomic.h>
typedef union { max_align_t alignment; size_t bytes; } TcHeader;
static _Atomic int tc_active;
static _Atomic uint64_t tc_values[11], tc_live, tc_peak;
static uint64_t tc_baseline, tc_snapshot[11];
static int tc_registered;
static void tc_tick(size_t i, uint64_t n) { if (atomic_load_explicit(&tc_active,memory_order_relaxed)) atomic_fetch_add_explicit(&tc_values[i],n,memory_order_relaxed); }
static void tc_verify(void) { if (atomic_load(&tc_live)) { fputs("concurrency probe: leaked runtime storage\n",stderr); exit(2); } }
void tc_begin(void) {
    if (!tc_registered) { atexit(tc_verify); tc_registered=1; }
    for (size_t i=0;i<11;++i) atomic_store(&tc_values[i],0);
    tc_baseline=atomic_load(&tc_live); atomic_store(&tc_peak,tc_baseline); atomic_store(&tc_active,1);
}
void tc_end(void) {
    atomic_store(&tc_active,0);
    for (size_t i=0;i<11;++i) tc_snapshot[i]=atomic_load(&tc_values[i]);
    tc_snapshot[2]=atomic_load(&tc_peak)-tc_baseline;
}
int64_t tc_read(int index) { return (int64_t)tc_snapshot[index]; }
static void *tc_malloc(size_t n) {
    tc_tick(0,1); tc_tick(1,n);
    if (n>SIZE_MAX-sizeof(TcHeader)) return NULL;
    TcHeader *header=malloc(sizeof(*header)+n); if (!header) return NULL;
    header->bytes=n;
    uint64_t live=atomic_fetch_add(&tc_live,n)+n, peak=atomic_load(&tc_peak);
    if (atomic_load(&tc_active)) while (live>peak && !atomic_compare_exchange_weak(&tc_peak,&peak,live)) {}
    return header+1;
}
static void *tc_calloc(size_t n,size_t size) { if (size && n>SIZE_MAX/size) return NULL; void *p=tc_malloc(n*size); if (p) memset(p,0,n*size); return p; }
static void tc_free(void *p) { if (p) { TcHeader *header=(TcHeader*)p-1; atomic_fetch_sub(&tc_live,header->bytes); free(header); } }
static void *tc_memcpy(void *d,const void *s,size_t n) { tc_tick(3,n); return memcpy(d,s,n); }
#ifdef _WIN32
static ULONGLONG tc_clock(void) { tc_tick(9,1); return GetTickCount64(); }
#define GetTickCount64 tc_clock
#else
static int tc_clock(clockid_t id,struct timespec *time) { tc_tick(9,1); return clock_gettime(id,time); }
#define clock_gettime tc_clock
#endif
#define malloc tc_malloc
#define calloc tc_calloc
#define free tc_free
#undef memcpy
#define memcpy tc_memcpy
"#;
    let c = hook(c.to_owned(), "typedef struct SkTask SkTask;", helpers);
    let mut c = c;
    for (seam, index) in [
        (
            "static bool sk_task_start(SkTask *task, SkTaskEntry entry, void *context) {",
            10,
        ),
        (
            "static bool sk_channel_payload_can_try_send(SkChannel *channel) {",
            5,
        ),
        (
            "static SkChannelStatus sk_channel_send_raw(SkChannel *channel, const void *value, int64_t timeout_ns) {",
            6,
        ),
        (
            "static bool sk_channel_try_send_raw(SkChannel *channel, const void *value) {",
            7,
        ),
        (
            "static SkChannelStatus sk_channel_receive_raw(SkChannel *channel, void *out_value, int64_t timeout_ns) {",
            8,
        ),
    ] {
        c = hook(c, seam, &format!("tc_tick({index},1);"));
    }
    hook(
        c,
        "SkUtf8Info *out, SkUtf8Error *error) {",
        "tc_tick(4,length);",
    )
}
