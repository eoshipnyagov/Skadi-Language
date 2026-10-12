/* Validated parts carry their own lengths and sparse UTF-8 checkpoints.
   Build only the final allocation; do not repeatedly concatenate or remeasure. */
static bool sk_unicode_append_span(SkUnicodeTextBlock *block, SkUtf8View span,
                                   size_t byte_start, size_t byte_end,
                                   size_t scalar_start, size_t scalar_end,
                                 size_t *bytes, size_t *scalars, size_t *checkpoint,
                                 SkUnicodeTextError *error) {
    unsigned char *data = (unsigned char*)sk_unicode_text_data(block);
    size_t length = byte_end - byte_start;
    if (length) memcpy(data + *bytes, span.data + byte_start, length);
    size_t end = *scalars + (scalar_end - scalar_start);
    while (*checkpoint < block->info.checkpoints) {
        size_t global = (*checkpoint + 1) * SK_UTF8_STRIDE;
        if (global >= end) break;
        size_t local = scalar_start + (global - *scalars), at = local;
        if (!span.info.ascii) {
            size_t ignored; SkUtf8Error utf8;
            if (!sk_utf8_slice_bounds(&span, sk_utf8_bound_unsigned(local),
                                      sk_utf8_bound_unsigned(local), &at, &ignored, &utf8))
                return sk_unicode_text_error(error, SK_UNICODE_TEXT_INVALID_UTF8, utf8.byte_offset);
        }
        ((size_t*)(block + 1))[(*checkpoint)++] = *bytes + (at - byte_start);
    }
    *bytes += length; *scalars = end;
    return true;
}
static bool sk_unicode_join_span(SkUnicodeTextBlock *block, SkUtf8View span,
                                 size_t *bytes, size_t *scalars, size_t *checkpoint,
                                 SkUnicodeTextError *error) {
    return sk_unicode_append_span(block,span,0,span.info.bytes,0,span.info.scalars,bytes,scalars,checkpoint,error);
}
static bool sk_unicode_join(SkUnicodeTextBinding *target, const SkUnicodeTextList *parts,
                            SkUnicodeTextArgument separator, SkUnicodeTextError *error) {
    if (sk_mem_failed(target->region))
        return sk_unicode_text_error(error, SK_UNICODE_TEXT_NO_MEMORY, 0);
    size_t limit = sk_unicode_profile_limit(SIZE_MAX);
    SkUtf8Info info = {0,0,0,true};
    for (size_t i = 0; i < parts->length; ++i) {
        SkUtf8Info part = sk_unicode_text_view(parts->data[i]).info;
        if (part.bytes > limit - info.bytes)
            return sk_unicode_text_error(error, SK_UNICODE_TEXT_LENGTH_LIMIT, 0);
        info.bytes += part.bytes; info.scalars += part.scalars;
        info.ascii = info.ascii && part.ascii;
    }
    size_t separators = parts->length ? parts->length - 1 : 0;
    if (separators) {
        if (separator.view.info.bytes > (limit - info.bytes) / separators)
            return sk_unicode_text_error(error, SK_UNICODE_TEXT_LENGTH_LIMIT, 0);
        info.bytes += separators * separator.view.info.bytes;
        info.scalars += separators * separator.view.info.scalars;
        info.ascii = info.ascii && separator.view.info.ascii;
    }
    if (!info.bytes) {
        sk_unicode_binding_commit(target, (SkUnicodeText){0});
        if (error) *error = (SkUnicodeTextError){0};
        return true;
    }
    info.checkpoints = info.ascii || info.scalars <= SK_UTF8_STRIDE ? 0 : (info.scalars - 1) / SK_UTF8_STRIDE;
    size_t size;
    if (!sk_unicode_text_size(info, &size, error)) return false;
    SkUnicodeAllocator allocator = sk_unicode_memory_allocator(target->region);
    SkUnicodeTextBlock *block = allocator.allocate(allocator.context, size);
    if (!block) return sk_unicode_text_error(error, SK_UNICODE_TEXT_NO_MEMORY, 0);
    block->info = info; block->allocator = allocator;
    size_t bytes = 0, scalars = 0, checkpoint = 0;
    for (size_t i = 0; i < parts->length; ++i) {
        if ((i && !sk_unicode_join_span(block, separator.view, &bytes, &scalars, &checkpoint, error)) ||
            !sk_unicode_join_span(block, sk_unicode_text_view(parts->data[i]), &bytes, &scalars, &checkpoint, error)) {
            allocator.release(allocator.context, block);
            return false;
        }
    }
    ((unsigned char*)sk_unicode_text_data(block))[bytes] = 0;
    sk_unicode_binding_commit(target, (SkUnicodeText){block});
    if (error) *error = (SkUnicodeTextError){0};
    return true;
}
