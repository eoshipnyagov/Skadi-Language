pub(super) fn emit(out: &mut String, name: &str, c_type: &str, suffix: &str, text: bool) {
    if text {
        out.push_str(&format!("static bool sk_channel_{suffix}_copy({c_type} value, {c_type} *out) {{\n    const char *source = value ? value : \"\";\n    size_t length = strlen(source);\n    char *copy = (char*)sk_alloc_bytes_in(NULL, length + 1);\n    if (!copy) return false;\n    memcpy(copy, source, length + 1);\n    *out = copy;\n    return true;\n}}\nstatic void sk_channel_{suffix}_drop(void *opaque) {{ sk_free_text((void*)*({c_type}*)opaque); }}\n"));
    } else {
        out.push_str(&format!("static bool sk_channel_{suffix}_copy({c_type} value, {c_type} *out) {{ return sk_struct_{name}_try_copy(value, NULL, out); }}\nstatic void sk_channel_{suffix}_drop(void *opaque) {{ sk_struct_{name}_drop(({c_type}*)opaque); }}\n"));
    }
    out.push_str(&format!(r#"
static int64_t sk_channel_send_for_{suffix}(SkChannel *channel, {c_type} value, int64_t timeout_ns) {{
    {c_type} copy = {{0}};
    if (!sk_channel_{suffix}_copy(value, &copy)) return SK_CHANNEL_NO_MEMORY;
    SkChannelStatus status = sk_channel_send_raw(channel, &copy, timeout_ns);
    if (status != SK_CHANNEL_OK) sk_channel_{suffix}_drop(&copy);
    return status;
}}
static int64_t sk_channel_send_{suffix}(SkChannel *channel, {c_type} value) {{
    return sk_channel_send_for_{suffix}(channel, value, -1);
}}
static void sk_channel_send_or_panic_{suffix}(SkChannel *channel, {c_type} value) {{
    int64_t status = sk_channel_send_{suffix}(channel, value);
    if (status != SK_CHANNEL_OK) sk_channel_panic(status == SK_CHANNEL_NO_MEMORY ? "SC-RT-311" : "SC-RT-314", "channel send failed; use 'on error' for recovery");
}}
static bool sk_channel_try_send_{suffix}(SkChannel *channel, {c_type} value) {{
    if (!sk_channel_payload_can_try_send(channel)) return false;
    {c_type} copy = {{0}};
    if (!sk_channel_{suffix}_copy(value, &copy)) return false;
    bool sent = sk_channel_try_send_raw(channel, &copy);
    if (!sent) sk_channel_{suffix}_drop(&copy);
    return sent;
}}
static bool sk_channel_try_receive_{suffix}(SkChannel *channel, {c_type} *out) {{
    return sk_channel_receive_raw(channel, out, -1) == SK_CHANNEL_OK;
}}
static int64_t sk_channel_receive_for_{suffix}(SkChannel *channel, {c_type} *out, int64_t timeout_ns) {{
    return sk_channel_receive_raw(channel, out, timeout_ns < 0 ? 0 : timeout_ns);
}}
static {c_type} sk_channel_receive_{suffix}(SkChannel *channel) {{
    {c_type} value = {{0}};
    if (sk_channel_receive_raw(channel, &value, -1) != SK_CHANNEL_OK) sk_channel_panic("SC-RT-314", "channel receive failed; use 'on error' for recovery");
    return value;
}}
"#));
}
