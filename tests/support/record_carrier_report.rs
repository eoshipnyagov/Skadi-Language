//! Optional native helper workloads for the record ABI report.
pub fn sample_helpers(c: &str) -> String {
    let mut out = "void sp_tick(void);\n".to_owned();
    for line in c.lines() {
        out.push_str(line);
        out.push('\n');
        if line.starts_with("static ")
            && line.contains(" sk_unicode_record_")
            && line.ends_with(" {")
        {
            out.push_str("sp_tick();\n");
        }
    }
    out
}
pub fn workloads(c: &str, managed: bool) -> String {
    let reset = if c.contains("sk_unicode_record_0_reset(") {
        "sk_unicode_record_0_reset(value,NULL);"
    } else {
        "*value=sk_unicode_record_0_empty(NULL);"
    };
    let fresh_copy = if c.contains("sk_unicode_record_0_copy_fresh(") {
        "sk_unicode_record_0_copy_fresh"
    } else {
        "sk_unicode_record_0_copy"
    };
    let initialize = if managed {
        "if(!sk_unicode_binding_assign_utf8(&source.caption,(const unsigned char*)\"ab\",2,SIZE_MAX,NULL)) exit(3);"
    } else {
        ""
    };
    format!(
        r#"
__attribute__((used,noinline)) static void carrier_probe_zero(SkUnicodeRecord_0 *value,SkMemoryRegion *region) {{
    *value=(SkUnicodeRecord_0){{0}}; sk_unicode_record_0_init(value,region);
}}
static void carrier_reset(SkUnicodeRecord_0 *value) {{ {reset} }}
static void carrier_check(bool success) {{ if(!success) exit(3); }}
void carrier_report(void) {{
    SkUnicodeRecord_0 source=sk_unicode_record_0_empty(NULL), target=sk_unicode_record_0_empty(NULL);
    source.f000=7; {initialize}
    sp_start(); int64_t began=sk_time_now();
    for(int i=0;i<2000;++i) carrier_check(sk_unicode_record_0_copy(&target,&source));
    int64_t took=sk_time_elapsed(began), peak=sp_peak();
    if(target.f000!=7 || source.f000!=7) exit(3);
    printf("time,helper_copy,%lld\nhelper_stack,copy,%lld\n",(long long)took,(long long)peak);
    sk_unicode_record_0_drop(&target); carrier_reset(&target);
    sp_start(); began=sk_time_now();
    for(int i=0;i<2000;++i) {{
        carrier_check({fresh_copy}(&target,&source));
        sk_unicode_record_0_drop(&target); carrier_reset(&target);
    }}
    took=sk_time_elapsed(began); peak=sp_peak();
    if(source.f000!=7 || target.f000!=0) exit(3);
    printf("time,helper_fresh,%lld\nhelper_stack,fresh,%lld\n",(long long)took,(long long)peak);
    sp_start(); began=sk_time_now();
    for(int i=0;i<2000;++i) {{
        carrier_check(sk_unicode_record_0_take(&target,&source));
        carrier_check(sk_unicode_record_0_take(&source,&target));
    }}
    took=sk_time_elapsed(began); peak=sp_peak();
    if(source.f000!=7 || target.f000!=0) exit(3);
    printf("time,helper_take,%lld\nhelper_stack,take,%lld\n",(long long)took,(long long)peak);
    sp_start(); began=sk_time_now();
    for(int i=0;i<2000;++i) carrier_reset(&target);
    took=sk_time_elapsed(began); peak=sp_peak();
    if(target.f000!=0) exit(3);
    printf("time,helper_empty,%lld\nhelper_stack,empty,%lld\n",(long long)took,(long long)peak);
    sk_unicode_record_0_drop(&target); sk_unicode_record_0_drop(&source);
}}
"#
    )
}
