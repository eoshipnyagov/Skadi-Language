pub(super) fn emit_codec(out: &mut String) {
    out.push_str(include_str!("unicode_runtime.c"));
}

pub(super) fn emit_memory_bridge(out: &mut String) {
    out.push_str(include_str!("unicode_text_runtime.c"));
    out.push_str(include_str!("unicode_text_memory.c"));
    out.push_str(include_str!("unicode_text_operations.c"));
}

pub(super) fn emit_channel_bridge(out: &mut String) {
    out.push_str(include_str!("unicode_text_channel.c"));
}
