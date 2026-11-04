/* Opaque OS-path bytes. Nonempty bindings are NUL-terminated and have no
   interior NUL: literals, directory names and checked joins establish this.
   OS arguments can also come directly from Text, so those consumers must check. */
typedef struct { const unsigned char *data; size_t bytes; SkMemoryRegion *region; bool borrowed; } SkUnicodePathBinding;
typedef struct { const unsigned char *data; size_t bytes; } SkUnicodePathArgument;
static SkUnicodePathBinding sk_unicode_path_empty(SkMemoryRegion *region) {
    return (SkUnicodePathBinding){NULL,0,region,false};
}
static SkUnicodePathArgument sk_unicode_path_argument(SkUnicodePathBinding value) {
    return (SkUnicodePathArgument){value.data ? value.data : (const unsigned char*)"",value.bytes};
}
static SkUnicodePathArgument sk_unicode_path_guard(SkUnicodePathArgument value) {
    if (value.bytes) sk_temp_read_text((const char*)value.data);
    return value;
}
static SkUnicodePathBinding sk_unicode_path_parameter(SkUnicodePathArgument value, SkMemoryRegion *region) {
    return (SkUnicodePathBinding){value.data,value.bytes,region,true};
}
static int sk_unicode_path_compare(SkUnicodePathArgument left, SkUnicodePathArgument right) {
    size_t common = left.bytes < right.bytes ? left.bytes : right.bytes;
    int order = common ? memcmp(left.data,right.data,common) : 0;
    return order ? order : (left.bytes > right.bytes) - (left.bytes < right.bytes);
}
static void sk_unicode_path_drop(SkUnicodePathBinding *value) {
    if (!value->borrowed) sk_unicode_memory_release(value->region,(void*)value->data);
    value->data = NULL; value->bytes = 0; value->borrowed = false;
}
static bool sk_unicode_path_copy(SkUnicodePathBinding *target, const SkUnicodePathBinding *source, SkUnicodeTextError *error) {
    if (sk_mem_failed(target->region)) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
    if (target == source) return true;
    unsigned char *data = NULL;
    if (source->bytes) {
        if (source->bytes >= SIZE_MAX)
            return sk_unicode_text_error(error,SK_UNICODE_TEXT_INVALID_PATH,0);
        data = sk_unicode_memory_allocate(target->region,source->bytes + 1);
        if (!data) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
        memcpy(data,source->data,source->bytes); data[source->bytes] = 0;
    }
    size_t bytes = source->bytes;
    sk_unicode_path_drop(target); target->data = data; target->bytes = bytes;
    if (error) *error = (SkUnicodeTextError){0};
    return true;
}
static bool sk_unicode_path_take(SkUnicodePathBinding *target, SkUnicodePathBinding *source, SkUnicodeTextError *error) {
    if (sk_mem_failed(target->region)) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
    if (target == source) return true;
    if (!source->borrowed && source->region == target->region) {
        sk_unicode_path_drop(target); *target = *source; *source = sk_unicode_path_empty(source->region);
        return true;
    }
    if (!sk_unicode_path_copy(target,source,error)) return false;
    sk_unicode_path_drop(source);
    return true;
}
/* Pure lexical join; no filesystem access, normalization or absolute-path reset. */
static bool sk_unicode_path_join(SkUnicodePathBinding *target, SkUnicodePathArgument left,
                                 SkUnicodePathArgument right, SkUnicodeTextError *error) {
    if (sk_mem_failed(target->region)) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
    if (memchr(left.data,0,left.bytes) || memchr(right.data,0,right.bytes)) return sk_unicode_text_error(error,SK_UNICODE_TEXT_INVALID_PATH,0);
    bool separator = left.bytes && left.data[left.bytes-1] != '/';
#ifdef _WIN32
    if (left.bytes && left.data[left.bytes-1] == '\\') separator = false;
#endif
    size_t limit = sk_unicode_profile_limit(SIZE_MAX);
    if (left.bytes > limit || right.bytes > limit-left.bytes || (separator && left.bytes+right.bytes == limit))
        return sk_unicode_text_error(error,SK_UNICODE_TEXT_LENGTH_LIMIT,0);
    size_t bytes = left.bytes+right.bytes+(separator ? 1 : 0);
    unsigned char *data = NULL;
    if (bytes) {
        data = sk_unicode_memory_allocate(target->region,bytes+1);
        if (!data) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
        if (left.bytes) memcpy(data,left.data,left.bytes);
        size_t at = left.bytes;
        if (separator) data[at++] = '/';
        if (right.bytes) memcpy(data+at,right.data,right.bytes);
        data[bytes] = 0;
    }
    sk_unicode_path_drop(target); target->data = data; target->bytes = bytes;
    if (error) *error = (SkUnicodeTextError){0};
    return true;
}
