/* Linear FILE ownership is independent of the Text destination allocator. */
typedef enum { FileMode_Read, FileMode_Write, FileMode_Append, FileMode_ReadWrite } SkUnicodeFileMode;
typedef struct { FILE *handle; SkUnicodeFileMode mode; } SkUnicodeFile;
static SkUnicodeFile sk_unicode_file_empty(SkMemoryRegion *unused) {
    (void)unused;
    return (SkUnicodeFile){NULL,FileMode_Read};
}
static void sk_unicode_file_drop(SkUnicodeFile *file) {
    FILE *handle = file->handle;
    file->handle = NULL;
    if (handle) fclose(handle);
}
static bool sk_unicode_file_take(SkUnicodeFile *target, SkUnicodeFile *source, SkUnicodeTextError *error) {
    (void)error;
    if (target == source) return true;
    sk_unicode_file_drop(target);
    *target = *source;
    source->handle = NULL;
    return true;
}
static bool sk_unicode_file_open(SkUnicodePathArgument path, SkUnicodeFileMode mode,
                                 SkUnicodeFile *target, SkUnicodeTextError *error) {
    const char *modes[] = {"rb","wb","ab","r+b"};
    if ((unsigned)mode >= sizeof(modes)/sizeof(*modes))
        return sk_unicode_text_error(error,SK_UNICODE_TEXT_IO_ERROR,0);
    FILE *handle = sk_unicode_open_path_mode(path,modes[mode],error);
    if (!handle) return false;
    SkUnicodeFile fresh = {handle,mode};
    return sk_unicode_file_take(target,&fresh,error);
}
static bool sk_unicode_file_read_all(SkUnicodeFile *file, SkUnicodeTextBinding *target,
                                     SkUnicodeTextError *error) {
    if (!file->handle || (file->mode != FileMode_Read && file->mode != FileMode_ReadWrite))
        return sk_unicode_text_error(error,SK_UNICODE_TEXT_IO_ERROR,0);
    /* Public File.read_all rewinds on every call, unlike the native streaming helper. */
    errno = 0;
    if (fseek(file->handle,0,SEEK_SET) != 0)
        return sk_unicode_io_error(error,errno);
    return sk_unicode_read_all(file->handle,target,SIZE_MAX,error);
}
static bool sk_unicode_file_write(SkUnicodeFile *file, SkUnicodeTextArgument text,
                                  SkUnicodeTextError *error) {
    if (!file->handle || (file->mode != FileMode_Write && file->mode != FileMode_Append && file->mode != FileMode_ReadWrite))
        return sk_unicode_text_error(error,SK_UNICODE_TEXT_IO_ERROR,0);
    if (!sk_unicode_write(file->handle,text,error)) return false;
    errno = 0;
    if (fflush(file->handle) == EOF) return sk_unicode_io_error(error,errno);
    return true;
}
static bool sk_unicode_file_close(SkUnicodeFile *file, SkUnicodeTextError *error) {
    FILE *handle = file->handle;
    file->handle = NULL;
    if (!handle) return sk_unicode_text_error(error,SK_UNICODE_TEXT_IO_ERROR,0);
    errno = 0;
    if (fclose(handle) != 0) return sk_unicode_io_error(error,errno);
    return true;
}
