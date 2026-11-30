/* Directory names remain paths, not Text. Partial enumeration never commits. */
#include <errno.h>
#ifndef _WIN32
#include <dirent.h>
#include <sys/stat.h>
#include <unistd.h>
#if defined(__APPLE__)
#include <mach-o/dyld.h>
#endif
#endif

static bool sk_unicode_path_set_bytes(SkUnicodePathBinding *target,
                                      const unsigned char *data, size_t bytes,
                                      SkUnicodeTextError *error) {
    SkUtf8Info info;
    SkUtf8Error utf8;
    if (!sk_utf8_measure(data,bytes,sk_unicode_profile_limit(SIZE_MAX),&info,&utf8))
        return sk_unicode_text_error(error,
            utf8.kind == SK_UTF8_LENGTH_LIMIT ? SK_UNICODE_TEXT_LENGTH_LIMIT : SK_UNICODE_TEXT_INVALID_UTF8,
            utf8.byte_offset);
    if (sk_mem_failed(target->region)) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
    unsigned char *copy = sk_unicode_memory_allocate(target->region,bytes+1);
    if (!copy) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
    memcpy(copy,data,bytes);
    copy[bytes] = 0;
    sk_unicode_path_drop(target);
    target->data = copy;
    target->bytes = bytes;
    if (error) *error = (SkUnicodeTextError){0};
    return true;
}

static bool sk_unicode_strip_file_name(unsigned char *data, size_t *bytes) {
    size_t at = *bytes;
    while (at > 0 && data[at-1] != '/' && data[at-1] != '\\') at--;
    if (at == 0) return false;
    *bytes = at == 1 ? 1 : at - 1;
    return true;
}

#ifdef _WIN32
static bool sk_unicode_wide_path_to_target(SkUnicodePathBinding *target,
                                           const wchar_t *wide, size_t characters,
                                           SkUnicodeTextError *error) {
    SkMemoryRegion *region = target->region;
    unsigned char local[SK_WIN_PATH_LOCAL];
    size_t bytes = 0;
    unsigned char *utf8 = sk_unicode_narrow_wide(wide,region,local,sizeof local,&bytes,error);
    if (!utf8) return false;
    bool ok = sk_unicode_path_set_bytes(target,utf8,bytes,error);
    if (utf8 != local) sk_unicode_memory_release(region,utf8);
    (void)characters;
    return ok;
}
#endif

static bool sk_unicode_fs_working_directory(SkUnicodePathBinding *target,
                                            SkUnicodeTextError *error) {
#ifdef _WIN32
    SkMemoryRegion *region = sk_mem_current();
    DWORD needed = GetCurrentDirectoryW(0,NULL);
    if (!needed) return sk_unicode_text_error(error,SK_UNICODE_TEXT_IO_ERROR,0);
    wchar_t *wide = sk_unicode_memory_allocate(region,(size_t)needed*sizeof(wchar_t));
    if (!wide) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
    DWORD written = GetCurrentDirectoryW(needed,wide);
    if (!written || written >= needed) {
        sk_unicode_memory_release(region,wide);
        return sk_unicode_text_error(error,SK_UNICODE_TEXT_IO_ERROR,0);
    }
    bool ok = sk_unicode_wide_path_to_target(target,wide,(size_t)written,error);
    sk_unicode_memory_release(region,wide);
    return ok;
#else
    SkMemoryRegion *region = target->region;
    size_t capacity = 256;
    for (;;) {
        char *buffer = sk_unicode_memory_allocate(region,capacity);
        if (!buffer) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
        if (getcwd(buffer,capacity)) {
            bool ok = sk_unicode_path_set_bytes(target,(const unsigned char*)buffer,strlen(buffer),error);
            sk_unicode_memory_release(region,buffer);
            return ok;
        }
        int code = errno;
        sk_unicode_memory_release(region,buffer);
        if (code != ERANGE) return sk_unicode_text_error(error,SK_UNICODE_TEXT_IO_ERROR,0);
        if (capacity > (size_t)1 << 20) return sk_unicode_text_error(error,SK_UNICODE_TEXT_LENGTH_LIMIT,0);
        capacity *= 2;
    }
#endif
}

static bool sk_unicode_fs_executable_directory(SkUnicodePathBinding *target,
                                               SkUnicodeTextError *error) {
#ifdef _WIN32
    SkMemoryRegion *region = sk_mem_current();
    size_t capacity = 1024;
    for (;;) {
        wchar_t *wide = sk_unicode_memory_allocate(region,capacity*sizeof(wchar_t));
        if (!wide) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
        DWORD length = GetModuleFileNameW(NULL,wide,(DWORD)capacity);
        if (!length) {
            sk_unicode_memory_release(region,wide);
            return sk_unicode_text_error(error,SK_UNICODE_TEXT_IO_ERROR,0);
        }
        if ((size_t)length < capacity-1) {
            size_t at = (size_t)length;
            while (at > 0 && wide[at-1] != L'\\' && wide[at-1] != L'/') at--;
            if (at == 0) {
                sk_unicode_memory_release(region,wide);
                return sk_unicode_text_error(error,SK_UNICODE_TEXT_INVALID_PATH,0);
            }
            if (at > 1 && wide[at-2] != L':') at--;
            wide[at] = 0;
            bool ok = sk_unicode_wide_path_to_target(target,wide,at,error);
            sk_unicode_memory_release(region,wide);
            return ok;
        }
        sk_unicode_memory_release(region,wide);
        if (capacity > (size_t)1 << 20) return sk_unicode_text_error(error,SK_UNICODE_TEXT_LENGTH_LIMIT,0);
        capacity *= 2;
    }
#elif defined(__linux__)
    SkMemoryRegion *region = target->region;
    size_t capacity = 256;
    for (;;) {
        char *buffer = sk_unicode_memory_allocate(region,capacity);
        if (!buffer) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
        ssize_t length = readlink("/proc/self/exe",buffer,capacity-1);
        if (length < 0) {
            int code = errno;
            sk_unicode_memory_release(region,buffer);
            return sk_unicode_text_error(error,
                code == ENOENT ? SK_UNICODE_TEXT_NOT_FOUND : SK_UNICODE_TEXT_IO_ERROR,0);
        }
        if ((size_t)length < capacity-1) {
            buffer[length] = 0;
            size_t bytes = (size_t)length;
            if (!sk_unicode_strip_file_name((unsigned char*)buffer,&bytes)) {
                sk_unicode_memory_release(region,buffer);
                return sk_unicode_text_error(error,SK_UNICODE_TEXT_INVALID_PATH,0);
            }
            bool ok = sk_unicode_path_set_bytes(target,(const unsigned char*)buffer,bytes,error);
            sk_unicode_memory_release(region,buffer);
            return ok;
        }
        sk_unicode_memory_release(region,buffer);
        if (capacity > (size_t)1 << 20) return sk_unicode_text_error(error,SK_UNICODE_TEXT_LENGTH_LIMIT,0);
        capacity *= 2;
    }
#elif defined(__APPLE__)
    SkMemoryRegion *region = target->region;
    uint32_t capacity = 0;
    _NSGetExecutablePath(NULL,&capacity);
    if (!capacity) return sk_unicode_text_error(error,SK_UNICODE_TEXT_IO_ERROR,0);
    char *buffer = sk_unicode_memory_allocate(region,capacity);
    if (!buffer) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
    if (_NSGetExecutablePath(buffer,&capacity) != 0) {
        sk_unicode_memory_release(region,buffer);
        return sk_unicode_text_error(error,SK_UNICODE_TEXT_LENGTH_LIMIT,0);
    }
    size_t bytes = strlen(buffer);
    if (!sk_unicode_strip_file_name((unsigned char*)buffer,&bytes)) {
        sk_unicode_memory_release(region,buffer);
        return sk_unicode_text_error(error,SK_UNICODE_TEXT_INVALID_PATH,0);
    }
    bool ok = sk_unicode_path_set_bytes(target,(const unsigned char*)buffer,bytes,error);
    sk_unicode_memory_release(region,buffer);
    return ok;
#else
    (void)target;
    return sk_unicode_text_error(error,SK_UNICODE_TEXT_NOT_FOUND,0);
#endif
}

static bool sk_unicode_fs_is_dir(SkUnicodePathArgument path, SkUnicodeTextError *error) {
    if (error) *error = (SkUnicodeTextError){0};
#ifdef _WIN32
    SkMemoryRegion *region = sk_mem_current();
    wchar_t local[SK_WIN_PATH_LOCAL];
    wchar_t *wide = sk_unicode_widen_path(path,region,local,0,NULL,error);
    if (!wide) return false;
    DWORD attributes = GetFileAttributesW(wide);
    sk_unicode_release_wide_path(region,wide,local);
    return attributes != INVALID_FILE_ATTRIBUTES && (attributes & FILE_ATTRIBUTE_DIRECTORY) != 0;
#else
    if (memchr(path.data,0,path.bytes)) return sk_unicode_text_error(error,SK_UNICODE_TEXT_INVALID_PATH,0);
    struct stat info;
    return stat((const char*)path.data,&info) == 0 && S_ISDIR(info.st_mode);
#endif
}
static bool sk_unicode_fs_list(SkUnicodePathArgument directory, SkUnicodePathList *target, SkUnicodeTextError *error) {
    if (sk_mem_failed(target->region)) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
    SkUnicodePathList fresh = sk_unicode_path_list_empty(target->region); bool success = true;
#ifdef _WIN32
    size_t chars = 0;
    wchar_t local[SK_WIN_PATH_LOCAL];
    wchar_t *wide = sk_unicode_widen_path(directory,target->region,local,2,&chars,error);
    if (!wide) return false;
    DWORD attributes = GetFileAttributesW(wide);
    if (attributes == INVALID_FILE_ATTRIBUTES || !(attributes & FILE_ATTRIBUTE_DIRECTORY)) {
        DWORD failure = attributes == INVALID_FILE_ATTRIBUTES ? GetLastError() : ERROR_DIRECTORY;
        sk_unicode_release_wide_path(target->region,wide,local); return sk_unicode_windows_io_error(error,failure);
    }
    size_t at = chars; if (at && wide[at-1] != L'/' && wide[at-1] != L'\\') wide[at++] = L'\\';
    wide[at++] = L'*'; wide[at] = 0;
    WIN32_FIND_DATAW entry; HANDLE handle = FindFirstFileW(wide,&entry);
    DWORD first_error = handle == INVALID_HANDLE_VALUE ? GetLastError() : ERROR_SUCCESS;
    sk_unicode_release_wide_path(target->region,wide,local);
    if (handle == INVALID_HANDLE_VALUE) {
        if (first_error != ERROR_FILE_NOT_FOUND) success = sk_unicode_windows_io_error(error,first_error);
    } else {
        do {
            if (!wcscmp(entry.cFileName,L".") || !wcscmp(entry.cFileName,L"..")) continue;
            size_t bytes = 0;
            unsigned char *data = sk_unicode_narrow_wide(entry.cFileName,target->region,NULL,0,&bytes,error);
            if (!data) { success = false; break; }
            if (fresh.length >= sk_unicode_profile_limit(SIZE_MAX)) { sk_unicode_memory_release(target->region,data); success = sk_unicode_text_error(error,SK_UNICODE_TEXT_LENGTH_LIMIT,0); break; }
            if (!sk_unicode_path_list_reserve(&fresh,fresh.length+1,error)) { sk_unicode_memory_release(target->region,data); success = false; break; }
            fresh.data[fresh.length++] = (SkUnicodePathArgument){data,bytes};
        } while (FindNextFileW(handle,&entry));
        DWORD last_error = GetLastError();
        if (success && last_error != ERROR_NO_MORE_FILES) success = sk_unicode_windows_io_error(error,last_error);
        if (!FindClose(handle) && success) success = sk_unicode_windows_io_error(error,GetLastError());
    }
#else
    if (memchr(directory.data,0,directory.bytes)) return sk_unicode_text_error(error,SK_UNICODE_TEXT_INVALID_PATH,0);
    DIR *dir = opendir((const char*)directory.data);
    if (!dir) return sk_unicode_io_error(error,errno);
    struct dirent *entry; errno = 0;
    while ((entry = readdir(dir)) != NULL) {
        if (!strcmp(entry->d_name,".") || !strcmp(entry->d_name,"..")) continue;
        SkUnicodePathBinding value = {(const unsigned char*)entry->d_name,strlen(entry->d_name),NULL,true};
        if (!sk_unicode_path_list_push(&fresh,&value,error)) { success = false; break; }
        errno = 0;
    }
    if (success && errno) success = sk_unicode_io_error(error,errno);
    if (closedir(dir) != 0 && success) success = sk_unicode_io_error(error,errno);
#endif
    if (success) success = sk_unicode_path_list_take(target,&fresh,error);
    sk_unicode_path_list_drop(&fresh);
    if (success && error) *error = (SkUnicodeTextError){0};
    return success;
}
