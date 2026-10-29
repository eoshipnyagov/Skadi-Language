#![allow(dead_code)]
#[path = "memory_probe.rs"]
mod memory;

pub const DECLARATIONS: &str =
    "external fn lp_begin()\nexternal fn lp_end()\nexternal fn lp_read(i32 index) returns i64\n";
pub const METRICS: [&str; 17] = [
    "host_calls",
    "host_requested",
    "peak_extra_live",
    "region_requests",
    "region_payload_bytes",
    "bump_bytes",
    "memcpy_bytes",
    "growth_calls",
    "growth_steps",
    "utf8_measure_bytes",
    "aggregate_copy_calls",
    "aggregate_copy_elements",
    "carrier_growth_bytes",
    "push_calls",
    "push_take_calls",
    "set_calls",
    "set_take_calls",
];

pub fn instrument(c: &str) -> String {
    let c = memory::instrument(c);
    let c = c.replacen(
        "#define SK_UTF8_STRIDE 64u",
        "#define SK_UTF8_STRIDE 64u\nstatic void lp_tick(size_t,size_t);",
        1,
    );
    let seam = "#define memcpy mp_memcpy";
    assert_eq!(c.matches(seam).count(), 1);
    let c = c.replacen(
        seam,
        &format!(
            r#"{seam}
static int64_t lp_values[8], lp_snapshot[8];
void lp_begin(void) {{ memset(lp_values,0,sizeof(lp_values)); mp_begin(); }}
void lp_end(void) {{ mp_end(); memcpy(lp_snapshot,lp_values,sizeof(lp_values)); }}
int64_t lp_read(int index) {{ return index<9 ? mp_read(index) : lp_snapshot[index-9]; }}
static void lp_tick(size_t index,size_t count) {{ if(mp_active) lp_values[index-9]+=count; }}
"#
        ),
        1,
    );
    let seam = "SkUtf8Info *out, SkUtf8Error *error) {";
    assert_eq!(c.matches(seam).count(), 1);
    let c = c.replacen(seam, &format!("{seam}\nlp_tick(9,length);"), 1);
    let seam = "if (list->length) memcpy(data,list->data,list->length*sizeof(*data));";
    assert!(c.contains(seam));
    let c = c.replace(seam, "if (list->length) { lp_tick(12,list->length*sizeof(*data)); memcpy(data,list->data,list->length*sizeof(*data)); }");
    let mut out = String::new();
    for line in c.lines() {
        out.push_str(line);
        out.push('\n');
        if !line.starts_with("static bool ")
            || !line.contains(" sk_unicode_aggregate_list_")
            || !line.ends_with(" {")
        {
            continue;
        }
        let metric = if line.contains("_copy(") {
            out.push_str("lp_tick(11,source->length);\n");
            Some(10)
        } else if line.contains("_push_take(") {
            Some(14)
        } else if line.contains("_push(") {
            Some(13)
        } else if line.contains("_set_take(") {
            Some(16)
        } else if line.contains("_set(") {
            Some(15)
        } else {
            None
        };
        if let Some(metric) = metric {
            out.push_str(&format!("lp_tick({metric},1);\n"));
        }
    }
    out
}
