/* Span boundaries come from exact matches of two already validated UTF-8 texts.
   Allocate the final List slot directly: no temporary Text clone per field. */
static bool sk_unicode_split_field(SkMemoryRegion *region, const unsigned char *bytes,
                                   size_t length, SkUnicodeText *out, SkUnicodeTextError *error) {
    if (!length) { *out = (SkUnicodeText){0}; return true; }
    SkUtf8Info info = {length, 0, 0, true};
    for (size_t i = 0; i < length; ++i) {
        if ((bytes[i] & 0xc0) != 0x80) ++info.scalars;
        if (bytes[i] >= 128) info.ascii = false;
    }
    info.checkpoints = info.ascii || info.scalars <= SK_UTF8_STRIDE ? 0 : (info.scalars - 1) / SK_UTF8_STRIDE;
    size_t size;
    if (!sk_unicode_text_size(info, &size, error)) return false;
    SkUnicodeTextBlock *block;
    if (region) {
        block = sk_unicode_memory_allocate(region, size);
        if (!block) return sk_unicode_text_error(error, SK_UNICODE_TEXT_NO_MEMORY, 0);
        block->allocator = sk_unicode_memory_allocator(region);
    } else {
        if (size > SIZE_MAX - offsetof(SkUnicodeTextSlot, block))
            return sk_unicode_text_error(error, SK_UNICODE_TEXT_SIZE_OVERFLOW, 0);
        SkUnicodeTextSlot *slot = sk_unicode_memory_allocate(NULL, offsetof(SkUnicodeTextSlot, block) + size);
        if (!slot) return sk_unicode_text_error(error, SK_UNICODE_TEXT_NO_MEMORY, 0);
        sk_unicode_slot_init(slot);
        block = &slot->block;
        block->allocator = (SkUnicodeAllocator){slot, NULL, sk_unicode_slot_release};
    }
    block->info = info;
    unsigned char *data = (unsigned char*)sk_unicode_text_data(block);
    memcpy(data, bytes, length); data[length] = 0;
    if (info.checkpoints) {
        size_t *offsets = (size_t*)(block + 1), scalar = 0;
        for (size_t i = 0; i < length; ++i) if ((bytes[i] & 0xc0) != 0x80) {
            if (scalar && scalar % SK_UTF8_STRIDE == 0) offsets[scalar / SK_UTF8_STRIDE - 1] = i;
            ++scalar;
        }
    }
    *out = (SkUnicodeText){block};
    return true;
}
static size_t sk_unicode_split_next(SkUtf8View text, SkUtf8View separator,
                                    SkUnicodeSearchPattern pattern, size_t start) {
    SkUtf8View tail = {.data = text.data + start, .info.bytes = text.info.bytes - start};
    size_t relative = sk_unicode_search_prepared(tail, separator, pattern);
    return relative == SIZE_MAX ? SIZE_MAX : start + relative;
}
static bool sk_unicode_split(SkUnicodeTextList *target, SkUnicodeTextArgument text,
                             SkUnicodeTextArgument separator, SkUnicodeTextError *error) {
    if (!separator.view.info.bytes)
        return sk_unicode_text_error(error, SK_UNICODE_TEXT_EMPTY_SEPARATOR, 0);
    if (sk_mem_failed(target->region))
        return sk_unicode_text_error(error, SK_UNICODE_TEXT_NO_MEMORY, 0);
    SkUnicodeSearchPattern pattern = {0};
    if (separator.view.info.bytes > 1 && separator.view.info.bytes <= text.view.info.bytes)
        pattern = sk_unicode_search_prepare(separator.view);
    size_t fields = 1, start = 0, maximum = sk_unicode_profile_limit(SIZE_MAX);
    while (true) {
        size_t at = sk_unicode_split_next(text.view, separator.view, pattern, start);
        if (at == SIZE_MAX) break;
        if (fields == maximum) return sk_unicode_text_error(error, SK_UNICODE_TEXT_LENGTH_LIMIT, at);
        ++fields;
        start = at + separator.view.info.bytes;
    }
    if (fields > SIZE_MAX / sizeof(*target->data))
        return sk_unicode_text_error(error, SK_UNICODE_TEXT_SIZE_OVERFLOW, 0);
    SkUnicodeTextList fresh = sk_unicode_list_empty(target->region);
    fresh.data = sk_unicode_memory_allocate(fresh.region, fields * sizeof(*fresh.data));
    if (!fresh.data) return sk_unicode_text_error(error, SK_UNICODE_TEXT_NO_MEMORY, 0);
    fresh.capacity = fields;
    start = 0;
    while (true) {
        size_t at = sk_unicode_split_next(text.view, separator.view, pattern, start);
        size_t end = at == SIZE_MAX ? text.view.info.bytes : at;
        SkUnicodeText field;
        if (!sk_unicode_split_field(fresh.region, text.view.data + start, end - start, &field, error)) {
            sk_unicode_list_drop(&fresh);
            return false;
        }
        fresh.data[fresh.length++] = field;
        if (at == SIZE_MAX) break;
        start = at + separator.view.info.bytes;
    }
    sk_unicode_list_drop(target);
    *target = fresh;
    if (error) *error = (SkUnicodeTextError){0};
    return true;
}
