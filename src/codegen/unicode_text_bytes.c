/* Mutable byte arrays never alias immutable Text storage. */
static bool sk_unicode_text_bytes(SkUnicodePodList_u8 *target, SkUnicodeTextArgument text,
                                  SkUnicodeTextError *error) {
    if (sk_mem_failed(target->region)) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
    size_t n = text.view.info.bytes;
    if (n > sk_unicode_profile_limit(SIZE_MAX)) return sk_unicode_text_error(error,SK_UNICODE_TEXT_LENGTH_LIMIT,0);
    SkUnicodePodList_u8 fresh = sk_unicode_pod_list_u8_empty(target->region);
    if (n) {
        fresh.data = sk_unicode_memory_allocate(fresh.region,n);
        if (!fresh.data) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
        memcpy(fresh.data,text.view.data,n);
        fresh.length = fresh.capacity = n;
    }
    sk_unicode_pod_list_u8_drop(target); *target = fresh;
    if (error) *error = (SkUnicodeTextError){0};
    return true;
}
static bool sk_unicode_text_from_utf8(SkUnicodeTextBinding *target, const uint8_t *data,
                                     size_t length, SkUnicodeTextError *error) {
    if (sk_mem_failed(target->region)) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
    SkUtf8Info info; SkUtf8Error utf8;
    if (!sk_utf8_measure(data,length,sk_unicode_profile_limit(SIZE_MAX),&info,&utf8))
        return sk_unicode_text_error(error,utf8.kind == SK_UTF8_LENGTH_LIMIT ? SK_UNICODE_TEXT_LENGTH_LIMIT : SK_UNICODE_TEXT_INVALID_UTF8,utf8.byte_offset);
    if (!length) { sk_unicode_binding_commit(target,(SkUnicodeText){0}); if (error) *error = (SkUnicodeTextError){0}; return true; }
    size_t size;
    if (!sk_unicode_text_size(info,&size,error)) return false;
    SkUnicodeAllocator allocator = sk_unicode_memory_allocator(target->region);
    SkUnicodeTextBlock *block = allocator.allocate(allocator.context,size);
    if (!block) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
    block->info = info; block->allocator = allocator;
    unsigned char *bytes = (unsigned char*)sk_unicode_text_data(block);
    memcpy(bytes,data,length); bytes[length] = 0;
    if (info.checkpoints) {
        size_t scalar = 0;
        for (size_t i = 0; i < length; ++i) if ((bytes[i] & 0xc0) != 0x80) {
            if (scalar && scalar % SK_UTF8_STRIDE == 0) ((size_t*)(block+1))[scalar/SK_UTF8_STRIDE-1] = i;
            ++scalar;
        }
    }
    sk_unicode_binding_commit(target,(SkUnicodeText){block});
    if (error) *error = (SkUnicodeTextError){0};
    return true;
}
