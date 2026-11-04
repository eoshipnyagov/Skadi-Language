/* Owned carrier. Include unicode_runtime.c first.
   Handles have one owner: use clone/move, not raw C struct copies. Views borrow
   immutable storage. Allocator callbacks must outlive their allocations. */
#include <string.h>

typedef struct {
    void *context;
    void *(*allocate)(void *context, size_t bytes);
    void (*release)(void *context, void *allocation);
} SkUnicodeAllocator;
typedef struct {
    SkUtf8Info info;
    SkUnicodeAllocator allocator;
} SkUnicodeTextBlock;
typedef struct { const SkUnicodeTextBlock *block; } SkUnicodeText;
typedef enum {
    SK_UNICODE_TEXT_OK, SK_UNICODE_TEXT_INVALID_UTF8,
    SK_UNICODE_TEXT_LENGTH_LIMIT, SK_UNICODE_TEXT_NO_MEMORY,
    SK_UNICODE_TEXT_SIZE_OVERFLOW, SK_UNICODE_TEXT_ALLOCATOR_MISMATCH,
    SK_UNICODE_TEXT_BOUNDS, SK_UNICODE_TEXT_IO_ERROR,
    SK_UNICODE_TEXT_EOF, SK_UNICODE_TEXT_INVALID_PATH, SK_UNICODE_TEXT_EMPTY_SEPARATOR,
    SK_UNICODE_TEXT_INVALID_SYMBOL, SK_UNICODE_TEXT_NOT_FOUND, SK_UNICODE_TEXT_PERMISSION_DENIED
} SkUnicodeTextErrorKind;
typedef struct { SkUnicodeTextErrorKind kind; size_t byte_offset; } SkUnicodeTextError;

static bool sk_unicode_text_error(SkUnicodeTextError *error, SkUnicodeTextErrorKind kind, size_t offset) {
    if (error) *error = (SkUnicodeTextError){kind, offset};
    return false;
}
static const size_t *sk_unicode_text_offsets(const SkUnicodeTextBlock *block) {
    return (const size_t*)(block + 1);
}
static const unsigned char *sk_unicode_text_data(const SkUnicodeTextBlock *block) {
    return (const unsigned char*)(block + 1) + block->info.checkpoints * sizeof(size_t);
}
static SkUtf8View sk_unicode_text_view(SkUnicodeText text) {
    if (!text.block) return (SkUtf8View){(const unsigned char*)"", {0,0,0,true}, NULL};
    return (SkUtf8View){sk_unicode_text_data(text.block), text.block->info,
        text.block->info.checkpoints ? sk_unicode_text_offsets(text.block) : NULL};
}
static void sk_unicode_text_drop(SkUnicodeText *text) {
    const SkUnicodeTextBlock *block = text->block;
    text->block = NULL;
    if (block) block->allocator.release(block->allocator.context, (void*)block);
}
static bool sk_unicode_text_size(SkUtf8Info info, size_t *out, SkUnicodeTextError *error) {
    if (info.checkpoints > (SIZE_MAX - sizeof(SkUnicodeTextBlock)) / sizeof(size_t))
        return sk_unicode_text_error(error, SK_UNICODE_TEXT_SIZE_OVERFLOW, 0);
    size_t prefix = sizeof(SkUnicodeTextBlock) + info.checkpoints * sizeof(size_t);
    if (info.bytes >= SIZE_MAX - prefix)
        return sk_unicode_text_error(error, SK_UNICODE_TEXT_SIZE_OVERFLOW, 0);
    *out = prefix + info.bytes + 1;
    return true;
}
static bool sk_unicode_text_allocator(const SkUnicodeText *target, SkUnicodeAllocator requested,
                                      SkUnicodeTextError *error) {
    if (!requested.allocate || !requested.release)
        return sk_unicode_text_error(error, SK_UNICODE_TEXT_ALLOCATOR_MISMATCH, 0);
    if (target->block) {
        SkUnicodeAllocator old = target->block->allocator;
        if (old.context != requested.context || old.allocate != requested.allocate || old.release != requested.release)
            return sk_unicode_text_error(error, SK_UNICODE_TEXT_ALLOCATOR_MISMATCH, 0);
    }
    return true;
}
static void sk_unicode_text_commit(SkUnicodeText *target, SkUnicodeTextBlock *fresh) {
    SkUnicodeText previous = *target;
    target->block = fresh;
    sk_unicode_text_drop(&previous);
}
static bool sk_unicode_text_measure(const unsigned char *bytes, size_t length, size_t max_bytes,
                                    SkUtf8Info *info, SkUnicodeTextError *error) {
    SkUtf8Error utf8_error;
    if (!sk_utf8_measure(bytes, length, max_bytes, info, &utf8_error))
        return sk_unicode_text_error(error, utf8_error.kind == SK_UTF8_LENGTH_LIMIT ? SK_UNICODE_TEXT_LENGTH_LIMIT : SK_UNICODE_TEXT_INVALID_UTF8, utf8_error.byte_offset);
    return true;
}
static bool sk_unicode_text_fill_validated(SkUnicodeTextBlock *block, const unsigned char *bytes,
                                           SkUtf8Info info, SkUnicodeTextError *error) {
    block->info = info;
    unsigned char *data = (unsigned char*)sk_unicode_text_data(block);
    memcpy(data, bytes, info.bytes); data[info.bytes] = 0;
    SkUtf8View view; SkUtf8Error utf8_error;
    if (!sk_utf8_bind_validated(data, info, (size_t*)(block + 1), info.checkpoints, &view, &utf8_error))
        return sk_unicode_text_error(error, SK_UNICODE_TEXT_INVALID_UTF8, utf8_error.byte_offset);
    return true;
}
/* One allocation contains header, native-sized checkpoints and UTF-8 payload.
   Caller supplies the destination allocator, including for empty bindings. */
static bool sk_unicode_text_assign_utf8(SkUnicodeText *target, const unsigned char *bytes,
                                       size_t length, size_t max_bytes,
                                       SkUnicodeAllocator allocator, SkUnicodeTextError *error) {
    if (!sk_unicode_text_allocator(target, allocator, error)) return false;
    SkUtf8Info info;
    if (!sk_unicode_text_measure(bytes, length, max_bytes, &info, error)) return false;
    if (!length) {
        sk_unicode_text_commit(target, NULL);
        if (error) *error = (SkUnicodeTextError){0};
        return true;
    }
    size_t total;
    if (!sk_unicode_text_size(info, &total, error)) return false;
    SkUnicodeTextBlock *block = allocator.allocate(allocator.context, total);
    if (!block) return sk_unicode_text_error(error, SK_UNICODE_TEXT_NO_MEMORY, 0);
    block->allocator = allocator;
    if (!sk_unicode_text_fill_validated(block, bytes, info, error)) {
        allocator.release(allocator.context, block);
        return false;
    }
    sk_unicode_text_commit(target, block);
    if (error) *error = (SkUnicodeTextError){0};
    return true;
}
/* Copy stored metadata/indexes directly, without another UTF-8 scan. */
static bool sk_unicode_text_clone(SkUnicodeText *target, const SkUnicodeText *source,
                                  SkUnicodeAllocator allocator, SkUnicodeTextError *error) {
    if (!sk_unicode_text_allocator(target, allocator, error)) return false;
    if (target == source) { if (error) *error = (SkUnicodeTextError){0}; return true; }
    if (!source->block) {
        sk_unicode_text_commit(target, NULL);
        if (error) *error = (SkUnicodeTextError){0};
        return true;
    }
    size_t total;
    if (!sk_unicode_text_size(source->block->info, &total, error)) return false;
    SkUnicodeTextBlock *block = allocator.allocate(allocator.context, total);
    if (!block) return sk_unicode_text_error(error, SK_UNICODE_TEXT_NO_MEMORY, 0);
    block->info = source->block->info; block->allocator = allocator;
    memcpy(block + 1, source->block + 1, total - sizeof(*block));
    sk_unicode_text_commit(target, block);
    if (error) *error = (SkUnicodeTextError){0};
    return true;
}
/* Fresh-result adoption is explicit; no copying or hidden shared ownership. */
static bool sk_unicode_text_move(SkUnicodeText *target, SkUnicodeText *source, SkUnicodeTextError *error) {
    if (target == source) { if (error) *error = (SkUnicodeTextError){0}; return true; }
    if (target->block && source->block && !sk_unicode_text_allocator(target, source->block->allocator, error)) return false;
    SkUnicodeText previous = *target;
    *target = *source; source->block = NULL;
    sk_unicode_text_drop(&previous);
    if (error) *error = (SkUnicodeTextError){0};
    return true;
}
