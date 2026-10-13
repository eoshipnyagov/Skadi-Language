pub(super) fn emit_codec(out: &mut String) {
    out.push_str(include_str!("unicode_runtime.c"));
}

pub(super) fn emit_text_runtime(out: &mut String, shared_threads: bool) {
    out.push_str(include_str!("unicode_text_runtime.c"));
    out.push_str(&format!(
        "\n#define SK_UNICODE_SHARED_THREADS {}\n",
        usize::from(shared_threads)
    ));
    out.push_str(include_str!("unicode_text_slots.c"));
    out.push_str(include_str!("unicode_text_memory.c"));
    out.push_str(include_str!("unicode_text_operations.c"));
    out.push_str(include_str!("unicode_text_search.c"));
    out.push_str(include_str!("unicode_text_split.c"));
    out.push_str(include_str!("unicode_text_join.c"));
    out.push_str(include_str!("unicode_text_replace.c"));
    out.push_str(include_str!("unicode_symbols.c"));
}

pub(super) fn emit_text_payload_runtime(out: &mut String) {
    out.push_str(include_str!("unicode_text_channel.c"));
}
