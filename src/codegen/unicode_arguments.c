/* argv is a Text boundary, not a flag parser or an implicit Path constructor. */
#ifdef _WIN32
#include <shellapi.h>
#endif
static int sk_unicode_process_argc;
static char **sk_unicode_process_argv;

/* argv has no Text owner to preserve: build each entry directly in its List storage. */
static bool sk_unicode_argument_store(SkMemoryRegion *region, const unsigned char *data,
                                      size_t length, SkUnicodeText *out, SkUnicodeTextError *error) {
    SkUtf8Info info;
    if (!sk_unicode_text_measure(data,length,sk_unicode_profile_limit(SIZE_MAX),&info,error)) return false;
    if (!length) { *out = (SkUnicodeText){0}; return true; }
    size_t size;
    if (!sk_unicode_text_size(info,&size,error)) return false;
    SkUnicodeTextBlock *block;
    if (region) {
        block = sk_unicode_memory_allocate(region,size);
        if (!block) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
        block->allocator = sk_unicode_memory_allocator(region);
    } else {
        SkUnicodeTextSlot *slot = sk_unicode_slot_allocate(size,error);
        if (!slot) return false;
        block = &slot->block;
    }
    if (!sk_unicode_text_fill_validated(block,data,info,error)) {
        block->allocator.release(block->allocator.context,block);
        return false;
    }
    *out = (SkUnicodeText){block};
    return true;
}

static bool sk_unicode_arguments(SkUnicodeTextList *target, SkUnicodeTextError *error) {
    if (sk_mem_failed(target->region)) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
    SkUnicodeTextList fresh = sk_unicode_list_empty(target->region); bool success = true;
#ifdef _WIN32
    int argc = 0; wchar_t **argv = CommandLineToArgvW(GetCommandLineW(),&argc);
    if (!argv) return sk_unicode_text_error(error,SK_UNICODE_TEXT_IO_ERROR,0);
    unsigned char local[256 + 1];
#else
    int argc = sk_unicode_process_argc; char **argv = sk_unicode_process_argv;
#endif
    if (argc > 1 && (size_t)(argc-1) > sk_unicode_profile_limit(SIZE_MAX)) success = sk_unicode_text_error(error,SK_UNICODE_TEXT_LENGTH_LIMIT,0);
    if (success) success = sk_unicode_list_reserve(&fresh,argc > 1 ? (size_t)(argc-1) : 0,error);
    for (int i = 1; success && i < argc; ++i) {
        SkUnicodeText value;
#ifdef _WIN32
        size_t length = 0;
        unsigned char *bytes = sk_unicode_narrow_wide(argv[i],target->region,local,sizeof(local),&length,error);
        if (!bytes) { success = false; break; }
        success = sk_unicode_argument_store(target->region,bytes,length,&value,error);
        if (bytes != local) sk_unicode_memory_release(target->region,bytes);
#else
        if (!argv[i]) { success = sk_unicode_text_error(error,SK_UNICODE_TEXT_IO_ERROR,0); break; }
        size_t length = strlen(argv[i]);
        success = sk_unicode_argument_store(target->region,(const unsigned char*)argv[i],length,&value,error);
#endif
        if (success) fresh.data[fresh.length++] = value;
    }
#ifdef _WIN32
    LocalFree(argv);
#endif
    if (success) success = sk_unicode_list_take(target,&fresh,error);
    sk_unicode_list_drop(&fresh);
    if (success && error) *error = (SkUnicodeTextError){0};
    return success;
}
