/* Source I/O boundaries: all Text producers validate once, before committing. */
#ifndef ESP_PLATFORM
#ifdef _WIN32
static void sk_unicode_output_lock(void) { _lock_file(stdout); }
static void sk_unicode_output_unlock(void) { _unlock_file(stdout); }
#else
static void sk_unicode_output_lock(void) { flockfile(stdout); }
static void sk_unicode_output_unlock(void) { funlockfile(stdout); }
#endif
#endif
#ifdef _WIN32
#include <windows.h>
#include <io.h>
#include <fcntl.h>
static bool sk_unicode_windows_io_error(SkUnicodeTextError *error, DWORD code) {
    SkUnicodeTextErrorKind kind = SK_UNICODE_TEXT_IO_ERROR;
    if (code == ERROR_FILE_NOT_FOUND || code == ERROR_PATH_NOT_FOUND || code == ERROR_DIRECTORY)
        kind = SK_UNICODE_TEXT_NOT_FOUND;
    else if (code == ERROR_ACCESS_DENIED || code == ERROR_PRIVILEGE_NOT_HELD)
        kind = SK_UNICODE_TEXT_PERMISSION_DENIED;
    return sk_unicode_text_error(error,kind,0);
}
enum { SK_WIN_PATH_LOCAL = 128 };
static void sk_unicode_release_wide_path(SkMemoryRegion *region, wchar_t *wide, const wchar_t *local) {
    if (wide != local) sk_unicode_memory_release(region,wide);
}
/* The caller owns local storage and can reserve room for the search suffix. */
static wchar_t *sk_unicode_widen_path(SkUnicodePathArgument path, SkMemoryRegion *region,
                                     wchar_t local[SK_WIN_PATH_LOCAL], size_t extra,
                                     size_t *characters, SkUnicodeTextError *error) {
    if (path.bytes > INT_MAX) { sk_unicode_text_error(error,SK_UNICODE_TEXT_LENGTH_LIMIT,0); return NULL; }
    if (!path.bytes || memchr(path.data,0,path.bytes)) { sk_unicode_text_error(error,SK_UNICODE_TEXT_INVALID_PATH,0); return NULL; }
    wchar_t *wide = local;
    int count;
    /* A UTF-8 byte count is an upper bound on the UTF-16 code unit count. */
    if (extra < SK_WIN_PATH_LOCAL && path.bytes < SK_WIN_PATH_LOCAL-extra) {
        count = MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,(const char*)path.data,(int)path.bytes,local,(int)path.bytes);
        if (count <= 0) { sk_unicode_text_error(error,SK_UNICODE_TEXT_INVALID_PATH,0); return NULL; }
    } else {
        count = MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,(const char*)path.data,(int)path.bytes,NULL,0);
        if (count <= 0) { sk_unicode_text_error(error,SK_UNICODE_TEXT_INVALID_PATH,0); return NULL; }
        size_t maximum = SIZE_MAX/sizeof(wchar_t);
        if ((size_t)count >= maximum || extra > maximum-(size_t)count-1) { sk_unicode_text_error(error,SK_UNICODE_TEXT_SIZE_OVERFLOW,0); return NULL; }
        size_t needed = (size_t)count+1+extra;
        if (needed > SK_WIN_PATH_LOCAL) {
            wide = sk_unicode_memory_allocate(region,needed*sizeof(*wide));
            if (!wide) { sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0); return NULL; }
        }
        if (MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,(const char*)path.data,(int)path.bytes,wide,count) != count) {
            sk_unicode_release_wide_path(region,wide,local);
            sk_unicode_text_error(error,SK_UNICODE_TEXT_INVALID_PATH,0); return NULL;
        }
    }
    wide[count] = 0;
    if (characters) *characters = (size_t)count;
    return wide;
}
/* A caller that needs an owned result passes NULL and zero capacity. */
static unsigned char *sk_unicode_narrow_wide(const wchar_t *wide, SkMemoryRegion *region,
                                            unsigned char *local, size_t capacity,
                                            size_t *bytes, SkUnicodeTextError *error) {
    size_t chars = wcslen(wide);
    if (chars > INT_MAX) { sk_unicode_text_error(error,SK_UNICODE_TEXT_LENGTH_LIMIT,0); return NULL; }
    int count = chars ? WideCharToMultiByte(CP_UTF8,WC_ERR_INVALID_CHARS,wide,(int)chars,NULL,0,NULL,NULL) : 0;
    if (chars && count <= 0) { sk_unicode_text_error(error,SK_UNICODE_TEXT_INVALID_UTF8,0); return NULL; }
    if ((size_t)count > sk_unicode_profile_limit(SIZE_MAX)) { sk_unicode_text_error(error,SK_UNICODE_TEXT_LENGTH_LIMIT,0); return NULL; }
    unsigned char *data = (size_t)count < capacity ? local : sk_unicode_memory_allocate(region,(size_t)count+1);
    if (!data) { sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0); return NULL; }
    if (chars && WideCharToMultiByte(CP_UTF8,WC_ERR_INVALID_CHARS,wide,(int)chars,(char*)data,count,NULL,NULL) != count) {
        if (data != local) sk_unicode_memory_release(region,data);
        sk_unicode_text_error(error,SK_UNICODE_TEXT_INVALID_UTF8,0); return NULL;
    }
    data[count] = 0; *bytes = (size_t)count; return data;
}
#endif
static FILE *sk_unicode_open_path_mode(SkUnicodePathArgument path, const char *mode, SkUnicodeTextError *error) {
#ifdef _WIN32
    SkMemoryRegion *region = sk_mem_current();
    wchar_t local[SK_WIN_PATH_LOCAL];
    wchar_t *wide = sk_unicode_widen_path(path,region,local,0,NULL,error);
    if (!wide) return NULL;
    wchar_t wide_mode[4] = {0};
    for (size_t i = 0; mode[i] && i < 3; ++i) wide_mode[i] = (wchar_t)mode[i];
    FILE *file = _wfopen(wide,wide_mode);
    int open_error = file ? 0 : errno;
    sk_unicode_release_wide_path(region,wide,local);
#else
    if (memchr(path.data,0,path.bytes)) { sk_unicode_text_error(error,SK_UNICODE_TEXT_INVALID_PATH,0); return NULL; }
    FILE *file = fopen((const char*)path.data,mode);
    int open_error = file ? 0 : errno;
#endif
    if (!file) sk_unicode_io_error(error,open_error);
    return file;
}
static FILE *sk_unicode_open_path(SkUnicodePathArgument path, bool write, SkUnicodeTextError *error) {
    return sk_unicode_open_path_mode(path,write ? "wb" : "rb",error);
}
static bool sk_unicode_read_path(SkUnicodePathArgument path, SkUnicodeTextBinding *target, SkUnicodeTextError *error) {
    FILE *file = sk_unicode_open_path(path,false,error);
    if (!file) return false;
    SkUnicodeTextBinding fresh = sk_unicode_binding_empty(target->region);
    bool success = sk_unicode_read_all(file,&fresh,SIZE_MAX,error);
    if (fclose(file) != 0 && success) { sk_unicode_io_error(error,errno); success = false; }
    if (success) success = sk_unicode_binding_take(target,&fresh,error);
    sk_unicode_binding_drop(&fresh);
    return success;
}
static bool sk_unicode_write_path(SkUnicodePathArgument path, SkUnicodeTextArgument text, SkUnicodeTextError *error) {
    FILE *file = sk_unicode_open_path(path,true,error);
    if (!file) return false;
    bool success = sk_unicode_write(file,text,error);
    if (fclose(file) != 0 && success) { sk_unicode_io_error(error,errno); success = false; }
    return success;
}
static bool sk_unicode_input_push(SkMemoryRegion *region, unsigned char **data,
                                  size_t *length, size_t *capacity, size_t limit,
                                  unsigned char *local, unsigned char value, SkUnicodeTextError *error) {
    if (*length == limit) return sk_unicode_text_error(error,SK_UNICODE_TEXT_LENGTH_LIMIT,0);
    if (*length == *capacity) {
        size_t grown = *capacity ? (*capacity > limit/2 ? limit : *capacity*2) : (limit < 256 ? limit : 256);
        unsigned char *fresh = sk_unicode_memory_allocate(region,grown);
        if (!fresh) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
        if (*length) memcpy(fresh,*data,*length);
        if (*data != local) sk_unicode_memory_release(region,*data);
        *data = fresh; *capacity = grown;
    }
    (*data)[(*length)++] = value;
    return true;
}
static bool sk_unicode_input(SkUnicodeTextArgument prompt, SkUnicodeTextBinding *target, SkUnicodeTextError *error) {
    if (sk_mem_failed(target->region)) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
    if (!sk_unicode_write(stdout,prompt,error) || fflush(stdout) == EOF)
        return sk_unicode_text_error(error,SK_UNICODE_TEXT_IO_ERROR,0);
#ifdef _WIN32
    int previous_mode = _setmode(_fileno(stdin),_O_BINARY);
    if (previous_mode < 0) return sk_unicode_text_error(error,SK_UNICODE_TEXT_IO_ERROR,0);
    DWORD console_mode;
    UINT previous_cp = GetConsoleMode(GetStdHandle(STD_INPUT_HANDLE),&console_mode) ? GetConsoleCP() : 0;
    if (previous_cp && !SetConsoleCP(CP_UTF8)) { _setmode(_fileno(stdin),previous_mode); return sk_unicode_text_error(error,SK_UNICODE_TEXT_IO_ERROR,0); }
#endif
    size_t limit = sk_unicode_profile_limit(SIZE_MAX), length = 0, capacity = 0;
    unsigned char *local = NULL;
#ifndef ESP_PLATFORM
    unsigned char initial[256];
    local = initial;
    capacity = limit < sizeof(initial) ? limit : sizeof(initial);
#endif
    unsigned char *data = local; bool success = false, pending_cr = false;
    while (true) {
        int cp = fgetc(stdin);
        if (pending_cr && cp != '\n') {
            if (!sk_unicode_input_push(target->region,&data,&length,&capacity,limit,local,'\r',error)) break;
            pending_cr = false;
        }
        if (cp == EOF) {
            if (ferror(stdin)) sk_unicode_text_error(error,SK_UNICODE_TEXT_IO_ERROR,0);
            else if (!length) sk_unicode_text_error(error,SK_UNICODE_TEXT_EOF,0);
            else success = sk_unicode_binding_assign_utf8(target,data,length,limit,error);
            break;
        }
        if (cp == '\n') {
            success = sk_unicode_binding_assign_utf8(target,data,length,limit,error); break;
        }
        if (cp == '\r') { pending_cr = true; continue; }
        if (!sk_unicode_input_push(target->region,&data,&length,&capacity,limit,local,(unsigned char)cp,error)) break;
    }
    if (data != local) sk_unicode_memory_release(target->region,data);
#ifdef _WIN32
    if (previous_cp) SetConsoleCP(previous_cp);
    _setmode(_fileno(stdin),previous_mode);
#endif
    return success;
}
