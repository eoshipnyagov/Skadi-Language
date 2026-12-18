#![allow(dead_code)]
pub const DECLARATIONS: &str =
    "external fn rp_begin()\nexternal fn rp_end()\nexternal fn rp_read(i32 index) returns i64\n";
pub const METRICS: [&str; 14] = [
    "allocation_requests",
    "requested_bytes",
    "memcpy_bytes",
    "utf8_measure_bytes",
    "empty_calls",
    "empty_object_bytes",
    "drop_calls",
    "copy_calls",
    "take_calls",
    "init_calls",
    "fill_calls",
    "reset_calls",
    "fresh_copy_calls",
    "fresh_take_calls",
];

fn hook(c: String, seam: &str, body: &str) -> String {
    assert_eq!(
        c.matches(seam).count(),
        1,
        "record cost seam changed: {seam}"
    );
    c.replacen(seam, &format!("{seam}\n{body}"), 1)
}
pub fn instrument(c: &str) -> String {
    let helpers = r#"
static bool rp_active;
static int64_t rp_values[14], rp_snapshot[14];
static size_t rp_budget=SIZE_MAX;
void rp_begin(void) { memset(rp_values,0,sizeof(rp_values)); rp_active=true; }
void rp_end(void) { rp_active=false; memcpy(rp_snapshot,rp_values,sizeof(rp_values)); }
int64_t rp_read(int index) { return rp_snapshot[index]; }
static void rp_tick(size_t index,size_t n) { if (rp_active) rp_values[index]+=n; }
static void *rp_memcpy(void *d,const void *s,size_t n) { rp_tick(2,n); return memcpy(d,s,n); }
#undef memcpy
#define memcpy rp_memcpy
"#;
    let c = hook(c.to_owned(), "#define SK_UTF8_STRIDE 64u", helpers);
    let c = hook(
        c,
        "static void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
        "rp_tick(0,1); rp_tick(1,bytes); if (rp_budget != SIZE_MAX) { if (!rp_budget) { rp_budget=SIZE_MAX; if (context) ((SkMemoryRegion*)context)->failed=true; return NULL; } --rp_budget; }",
    );
    let c = hook(
        c,
        "SkUtf8Info *out, SkUtf8Error *error) {",
        "rp_tick(3,length);",
    );
    let mut out = String::new();
    let mut definitions = 0;
    for line in c.lines() {
        out.push_str(line);
        out.push('\n');
        if line.starts_with("static ")
            && line.contains(" sk_unicode_record_")
            && line.ends_with(" {")
        {
            let metric = if line.contains("_empty(") {
                Some(4)
            } else if line.contains("_drop(") {
                Some(6)
            } else if line.contains("_copy(") {
                Some(7)
            } else if line.contains("_take(") {
                Some(8)
            } else if line.contains("_init(") {
                Some(9)
            } else if line.contains("_copy_fields(") {
                Some(10)
            } else if line.contains("_reset(") {
                Some(11)
            } else if line.contains("_copy_fresh(") {
                Some(12)
            } else if line.contains("_take_fresh(") {
                Some(13)
            } else {
                None
            };
            if let Some(metric) = metric {
                definitions += 1;
                out.push_str(&format!("rp_tick({metric},1);\n"));
                if metric == 4 {
                    out.push_str(&format!(
                        "rp_tick(5,sizeof({}));\n",
                        line.split_whitespace().nth(1).unwrap()
                    ));
                }
            }
        }
    }
    assert!(definitions > 0, "record helper definitions missing");
    out
}
