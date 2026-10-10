/* argv is a Text boundary, not a flag parser or an implicit Path constructor. */
#ifdef _WIN32
#include <shellapi.h>
#endif
static int sk_unicode_process_argc;
static char **sk_unicode_process_argv;
static bool sk_unicode_arguments(SkUnicodeTextList *target, SkUnicodeTextError *error) {
    if (sk_mem_failed(target->region)) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
    SkUnicodeTextList fresh = sk_unicode_list_empty(target->region); bool success = true;
#ifdef _WIN32
    int argc = 0; wchar_t **argv = CommandLineToArgvW(GetCommandLineW(),&argc);
    if (!argv) return sk_unicode_text_error(error,SK_UNICODE_TEXT_IO_ERROR,0);
#else
    int argc = sk_unicode_process_argc; char **argv = sk_unicode_process_argv;
#endif
    if (argc > 1 && (size_t)(argc-1) > sk_unicode_profile_limit(SIZE_MAX)) success = sk_unicode_text_error(error,SK_UNICODE_TEXT_LENGTH_LIMIT,0);
    if (success) success = sk_unicode_list_reserve(&fresh,argc > 1 ? (size_t)(argc-1) : 0,error);
    for (int i = 1; success && i < argc; ++i) {
        SkUnicodeTextBinding value = sk_unicode_binding_empty(target->region);
#ifdef _WIN32
        size_t length = 0; unsigned char *bytes = sk_unicode_narrow_wide(argv[i],target->region,&length,error);
        if (!bytes) { success = false; break; }
        success = sk_unicode_binding_assign_utf8(&value,bytes,length,SIZE_MAX,error);
        sk_unicode_memory_release(target->region,bytes);
#else
        if (!argv[i]) { success = sk_unicode_text_error(error,SK_UNICODE_TEXT_IO_ERROR,0); break; }
        size_t length = strlen(argv[i]);
        success = sk_unicode_binding_assign_utf8(&value,(const unsigned char*)argv[i],length,SIZE_MAX,error);
#endif
        if (success) success = sk_unicode_list_push(&fresh,value.value,error);
        sk_unicode_binding_drop(&value);
    }
#ifdef _WIN32
    LocalFree(argv);
#endif
    if (success) success = sk_unicode_list_take(target,&fresh,error);
    sk_unicode_list_drop(&fresh);
    if (success && error) *error = (SkUnicodeTextError){0};
    return success;
}
