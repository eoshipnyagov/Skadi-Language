/* Two linear searches, one exact output allocation, and cached-index rebasing.
   UTF-8 span boundaries are trusted after Text construction, not revalidated. */
static size_t sk_unicode_span_scalars(SkUtf8View text, size_t start, size_t end) {
    if (text.info.ascii) return end - start;
    size_t scalars = 0;
    for (size_t i = start; i < end; ++i) if ((text.data[i] & 0xc0) != 0x80) ++scalars;
    return scalars;
}
static bool sk_unicode_span_ascii(SkUtf8View text, size_t start, size_t end) {
    if (text.info.ascii) return true;
    for (size_t i = start; i < end; ++i) if (text.data[i] >= 128) return false;
    return true;
}
static bool sk_unicode_replace(SkUnicodeTextBinding *target, SkUnicodeTextArgument text,
                               SkUnicodeTextArgument needle, SkUnicodeTextArgument replacement,
                               SkUnicodeTextError *error) {
    if (sk_mem_failed(target->region))
        return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
    bool empty = !needle.view.info.bytes;
    if (empty && !replacement.view.info.bytes) return sk_unicode_binding_copy(target,(SkUnicodeText){text.block},error);
    size_t count = 0, start = 0;
    bool ascii = replacement.view.info.ascii;
    SkUnicodeSearchPattern pattern = {0};
    if (empty) {
        if (text.view.info.scalars == SIZE_MAX) return sk_unicode_text_error(error,SK_UNICODE_TEXT_SIZE_OVERFLOW,0);
        count = text.view.info.scalars + 1;
        ascii = ascii && text.view.info.ascii;
    } else {
        if (needle.view.info.bytes > 1 && needle.view.info.bytes <= text.view.info.bytes)
            pattern = sk_unicode_search_prepare(needle.view);
        while (true) {
            size_t at = sk_unicode_split_next(text.view,needle.view,pattern,start);
            if (at == SIZE_MAX) break;
            if (ascii) ascii = sk_unicode_span_ascii(text.view,start,at);
            ++count; start = at + needle.view.info.bytes;
        }
        if (!count) return sk_unicode_binding_copy(target,(SkUnicodeText){text.block},error);
        if (ascii) ascii = sk_unicode_span_ascii(text.view,start,text.view.info.bytes);
    }
    size_t limit = sk_unicode_profile_limit(SIZE_MAX);
    size_t kept = empty ? text.view.info.bytes : text.view.info.bytes - count * needle.view.info.bytes;
    if (kept > limit || replacement.view.info.bytes > (limit-kept)/count)
        return sk_unicode_text_error(error,SK_UNICODE_TEXT_LENGTH_LIMIT,0);
    SkUtf8Info info = {kept + count * replacement.view.info.bytes,
        text.view.info.scalars - (empty ? 0 : count * needle.view.info.scalars) + count * replacement.view.info.scalars,0,ascii};
    if (!info.bytes) {
        sk_unicode_binding_commit(target,(SkUnicodeText){0});
        if (error) *error = (SkUnicodeTextError){0};
        return true;
    }
    info.checkpoints = info.ascii || info.scalars <= SK_UTF8_STRIDE ? 0 : (info.scalars-1)/SK_UTF8_STRIDE;
    size_t size;
    if (!sk_unicode_text_size(info,&size,error)) return false;
    SkUnicodeAllocator allocator = sk_unicode_memory_allocator(target->region);
    SkUnicodeTextBlock *block = allocator.allocate(allocator.context,size);
    if (!block) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
    block->info = info; block->allocator = allocator;
    size_t bytes = 0, scalars = 0, checkpoint = 0, source_scalar = 0;
    start = 0;
    while (true) {
        size_t at = empty ? start : sk_unicode_split_next(text.view,needle.view,pattern,start);
        size_t end = at == SIZE_MAX ? text.view.info.bytes : at;
        size_t source_end = source_scalar + sk_unicode_span_scalars(text.view,start,end);
        if (!sk_unicode_append_span(block,text.view,start,end,source_scalar,source_end,&bytes,&scalars,&checkpoint,error)) goto failed;
        source_scalar = source_end;
        if (at == SIZE_MAX) break;
        if (!sk_unicode_join_span(block,replacement.view,&bytes,&scalars,&checkpoint,error)) goto failed;
        if (empty) {
            if (start == text.view.info.bytes) break;
            unsigned first = text.view.data[start];
            end = start + (first < 128 ? 1 : first < 0xe0 ? 2 : first < 0xf0 ? 3 : 4);
            if (!sk_unicode_append_span(block,text.view,start,end,source_scalar,source_scalar+1,&bytes,&scalars,&checkpoint,error)) goto failed;
            start = end; ++source_scalar;
        } else { start = at + needle.view.info.bytes; source_scalar += needle.view.info.scalars; }
    }
    ((unsigned char*)sk_unicode_text_data(block))[bytes] = 0;
    sk_unicode_binding_commit(target,(SkUnicodeText){block});
    if (error) *error = (SkUnicodeTextError){0};
    return true;
failed:
    allocator.release(allocator.context,block);
    return false;
}
