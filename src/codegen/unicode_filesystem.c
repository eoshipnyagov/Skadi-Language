/* Directory names remain paths, not Text. Partial enumeration never commits. */
#include <errno.h>
#ifndef _WIN32
#include <dirent.h>
#include <sys/stat.h>
#endif
static bool sk_unicode_fs_is_dir(SkUnicodePathArgument path, SkUnicodeTextError *error) {
    if (error) *error = (SkUnicodeTextError){0};
    if (memchr(path.data,0,path.bytes)) return sk_unicode_text_error(error,SK_UNICODE_TEXT_INVALID_PATH,0);
#ifdef _WIN32
    wchar_t *wide = sk_unicode_widen_path(path,sk_mem_current(),error);
    if (!wide) return false;
    DWORD attributes = GetFileAttributesW(wide);
    sk_unicode_memory_release(sk_mem_current(),wide);
    return attributes != INVALID_FILE_ATTRIBUTES && (attributes & FILE_ATTRIBUTE_DIRECTORY) != 0;
#else
    struct stat info;
    return stat((const char*)path.data,&info) == 0 && S_ISDIR(info.st_mode);
#endif
}
static bool sk_unicode_fs_list(SkUnicodePathArgument directory, SkUnicodePathList *target, SkUnicodeTextError *error) {
    if (sk_mem_failed(target->region)) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
    if (memchr(directory.data,0,directory.bytes)) return sk_unicode_text_error(error,SK_UNICODE_TEXT_INVALID_PATH,0);
    SkUnicodePathList fresh = sk_unicode_path_list_empty(target->region); bool success = true;
#ifdef _WIN32
    wchar_t *wide = sk_unicode_widen_path(directory,target->region,error);
    if (!wide) return false;
    DWORD attributes = GetFileAttributesW(wide);
    if (attributes == INVALID_FILE_ATTRIBUTES || !(attributes & FILE_ATTRIBUTE_DIRECTORY)) {
        sk_unicode_memory_release(target->region,wide); return sk_unicode_text_error(error,SK_UNICODE_TEXT_IO_ERROR,0);
    }
    size_t chars = wcslen(wide);
    if (chars > SIZE_MAX/sizeof(wchar_t)-3) { sk_unicode_memory_release(target->region,wide); return sk_unicode_text_error(error,SK_UNICODE_TEXT_SIZE_OVERFLOW,0); }
    wchar_t *search = sk_unicode_memory_allocate(target->region,(chars+3)*sizeof(*search));
    if (!search) { sk_unicode_memory_release(target->region,wide); return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0); }
    memcpy(search,wide,chars*sizeof(*search));
    size_t at = chars; if (at && search[at-1] != L'/' && search[at-1] != L'\\') search[at++] = L'\\';
    search[at++] = L'*'; search[at] = 0;
    WIN32_FIND_DATAW entry; HANDLE handle = FindFirstFileW(search,&entry);
    DWORD first_error = handle == INVALID_HANDLE_VALUE ? GetLastError() : ERROR_SUCCESS;
    sk_unicode_memory_release(target->region,search); sk_unicode_memory_release(target->region,wide);
    if (handle == INVALID_HANDLE_VALUE) {
        if (first_error != ERROR_FILE_NOT_FOUND) success = sk_unicode_text_error(error,SK_UNICODE_TEXT_IO_ERROR,0);
    } else {
        do {
            if (!wcscmp(entry.cFileName,L".") || !wcscmp(entry.cFileName,L"..")) continue;
            size_t bytes = 0;
            unsigned char *data = sk_unicode_narrow_wide(entry.cFileName,target->region,&bytes,error);
            if (!data) { success = false; break; }
            if (fresh.length >= sk_unicode_profile_limit(SIZE_MAX)) { sk_unicode_memory_release(target->region,data); success = sk_unicode_text_error(error,SK_UNICODE_TEXT_LENGTH_LIMIT,0); break; }
            if (!sk_unicode_path_list_reserve(&fresh,fresh.length+1,error)) { sk_unicode_memory_release(target->region,data); success = false; break; }
            fresh.data[fresh.length++] = (SkUnicodePathArgument){data,bytes};
        } while (FindNextFileW(handle,&entry));
        DWORD last_error = GetLastError();
        if (success && last_error != ERROR_NO_MORE_FILES) success = sk_unicode_text_error(error,SK_UNICODE_TEXT_IO_ERROR,0);
        if (!FindClose(handle) && success) success = sk_unicode_text_error(error,SK_UNICODE_TEXT_IO_ERROR,0);
    }
#else
    DIR *dir = opendir((const char*)directory.data);
    if (!dir) return sk_unicode_text_error(error,SK_UNICODE_TEXT_IO_ERROR,0);
    struct dirent *entry; errno = 0;
    while ((entry = readdir(dir)) != NULL) {
        if (!strcmp(entry->d_name,".") || !strcmp(entry->d_name,"..")) continue;
        SkUnicodePathBinding value = {(const unsigned char*)entry->d_name,strlen(entry->d_name),NULL,true};
        if (!sk_unicode_path_list_push(&fresh,&value,error)) { success = false; break; }
        errno = 0;
    }
    if (success && errno) success = sk_unicode_text_error(error,SK_UNICODE_TEXT_IO_ERROR,0);
    if (closedir(dir) != 0 && success) success = sk_unicode_text_error(error,SK_UNICODE_TEXT_IO_ERROR,0);
#endif
    if (success) success = sk_unicode_path_list_take(target,&fresh,error);
    sk_unicode_path_list_drop(&fresh);
    if (success && error) *error = (SkUnicodeTextError){0};
    return success;
}
