pub const STAGES: [&str; 8] = [
    "args", "read", "setup", "parse", "collect", "sort", "output", "cleanup",
];
pub const METRICS: [&str; 12] = [
    "host_calls",
    "requested_bytes",
    "memcpy_bytes",
    "memmove_bytes",
    "strlen_bytes",
    "utf8_measure_bytes",
    "utf8_decode_calls",
    "record_copy_calls",
    "record_take_calls",
    "record_reset_calls",
    "temp_frames",
    "reader_guards",
];

pub fn source(source: &str) -> String {
    let mut out = format!("external fn la_stage(i32 stage)\n{source}");
    for (i, stage) in STAGES.iter().chain(std::iter::once(&"done")).enumerate() {
        let seam = format!("// audit: {stage}");
        assert_eq!(out.matches(&seam).count(), 1);
        out = out.replace(&seam, &format!("la_stage({i})"));
    }
    out
}

pub fn instrument(c: &str, probes: bool) -> String {
    let mut c = c.to_owned();
    if probes {
        let hooks = r#"
typedef union { max_align_t alignment; size_t size; } LaHeader;
static int la_current = -1;
static uint64_t la_counts[8][12];
static size_t la_live, la_peak, la_start;
static size_t la_starts[8], la_ends[8], la_peaks[8];
static void la_tick(size_t i,size_t n) { if (la_current >= 0) la_counts[la_current][i] += n; }
static void *la_malloc(size_t n) {
    la_tick(0,1); la_tick(1,n);
    if (n > SIZE_MAX-sizeof(LaHeader)) return NULL;
    LaHeader *h=malloc(sizeof(*h)+n);
    if (!h) return NULL;
    h->size=n; la_live+=n;
    if (la_live > la_peak) la_peak=la_live;
    return h+1;
}
static void *la_calloc(size_t n,size_t s) {
    if (s && n > SIZE_MAX/s) return NULL;
    void *p=la_malloc(n*s); if (p) memset(p,0,n*s); return p;
}
static void la_free(void *p) { if (p) { LaHeader *h=(LaHeader*)p-1; la_live-=h->size; free(h); } }
static void *la_memcpy(void *d,const void *s,size_t n) { la_tick(2,n); return memcpy(d,s,n); }
static void *la_memmove(void *d,const void *s,size_t n) { la_tick(3,n); return memmove(d,s,n); }
static size_t la_strlen(const char *s) { size_t n=strlen(s); la_tick(4,n); return n; }
#define malloc la_malloc
#define calloc la_calloc
#define free la_free
#undef memcpy
#define memcpy la_memcpy
#undef memmove
#define memmove la_memmove
#undef strlen
#define strlen la_strlen
"#;
        let seam = "#define SK_UTF8_STRIDE 64u";
        assert_eq!(c.matches(seam).count(), 1);
        c = c.replacen(seam, &format!("{hooks}\n{seam}"), 1);
        for (seam, code) in [
            (
                "SkUtf8Info *out, SkUtf8Error *error) {",
                "la_tick(5,length);",
            ),
            ("uint32_t *scalar, SkUtf8Error *error) {", "la_tick(6,1);"),
            (
                "static SkUnicodeTextArgument sk_unicode_argument_guard(SkUnicodeTextArgument value) {",
                "la_tick(11,1);",
            ),
        ] {
            assert_eq!(c.matches(seam).count(), 1, "{seam}");
            c = c.replacen(seam, &format!("{seam}\n{code}"), 1);
        }
        let seam = "static void sk_temp_begin(";
        let start = c.find(seam).expect("temporary frame helper");
        let brace = c[start..].find('{').unwrap() + start;
        c.insert_str(brace + 1, "\nla_tick(10,1);");
        let mut out = String::new();
        for line in c.lines() {
            out.push_str(line);
            out.push('\n');
            if line.starts_with("static ")
                && line.contains(" sk_unicode_record_")
                && line.ends_with(" {")
            {
                let metric = if line.contains("_copy(") || line.contains("_copy_fresh(") {
                    Some(7)
                } else if line.contains("_take(") || line.contains("_take_fresh(") {
                    Some(8)
                } else if line.contains("_reset(") {
                    Some(9)
                } else {
                    None
                };
                if let Some(metric) = metric {
                    out.push_str(&format!("la_tick({metric},1);\n"));
                }
            }
        }
        c = out;
        c.push_str(r#"
void la_stage(int stage) {
    if (la_current >= 0) {
        la_starts[la_current]=la_start; la_ends[la_current]=la_live; la_peaks[la_current]=la_peak;
    }
    la_current=stage < 8 ? stage : -1;
    la_start=la_peak=la_live;
    if (stage == 8) {
        for (size_t s=0;s<8;++s) {
            printf("audit_cost=%llu",(unsigned long long)s);
            for (size_t i=0;i<12;++i) printf(",%llu",(unsigned long long)la_counts[s][i]);
            printf(",%llu,%llu,%llu\n",(unsigned long long)la_starts[s],(unsigned long long)la_ends[s],(unsigned long long)la_peaks[s]);
        }
        if (la_live) { fprintf(stderr,"audit: leaked %llu bytes\n",(unsigned long long)la_live); exit(2); }
    }
}
"#);
    } else {
        c.push_str(
            r#"
static int la_current = -1;
static int64_t la_start, la_times[8];
void la_stage(int stage) {
    int64_t now=sk_time_now();
    if (la_current >= 0) la_times[la_current]+=now-la_start;
    la_current=stage < 8 ? stage : -1;
    la_start=now;
    if (stage == 8) for (int s=0;s<8;++s) printf("audit_time=%d,%lld\n",s,(long long)la_times[s]);
}
"#,
        );
    }
    c
}
