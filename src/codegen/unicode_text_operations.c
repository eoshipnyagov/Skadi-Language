/* Operations over validated immutable carriers, not legacy C-string wrappers. */
#include <errno.h>

static bool sk_unicode_io_error(SkUnicodeTextError *error, int code) {
    SkUnicodeTextErrorKind kind = SK_UNICODE_TEXT_IO_ERROR;
    if (code == ENOENT || code == ENOTDIR) kind = SK_UNICODE_TEXT_NOT_FOUND;
    else if (code == EACCES || code == EPERM) kind = SK_UNICODE_TEXT_PERMISSION_DENIED;
    return sk_unicode_text_error(error,kind,0);
}

static bool sk_unicode_binding_from_views(SkUnicodeTextBinding *target, const SkUtf8View *parts,
                                          size_t count, size_t limit, SkUnicodeTextError *error) {
    if (sk_mem_failed(target->region)) return sk_unicode_text_error(error, SK_UNICODE_TEXT_NO_MEMORY, 0);
    limit = sk_unicode_profile_limit(limit);
    SkUtf8Info info = {0,0,0,true};
    for (size_t i = 0; i < count; ++i) {
        if (parts[i].info.bytes > limit - info.bytes)
            return sk_unicode_text_error(error, SK_UNICODE_TEXT_LENGTH_LIMIT, 0);
        info.bytes += parts[i].info.bytes;
        info.scalars += parts[i].info.scalars;
        info.ascii = info.ascii && parts[i].info.ascii;
    }
    if (!info.bytes) {
        sk_unicode_binding_commit(target, (SkUnicodeText){0});
        if (error) *error = (SkUnicodeTextError){0};
        return true;
    }
    info.checkpoints = info.ascii || info.scalars <= SK_UTF8_STRIDE ? 0 : (info.scalars - 1) / SK_UTF8_STRIDE;
    size_t total;
    if (!sk_unicode_text_size(info, &total, error)) return false;
    SkUnicodeAllocator allocator = sk_unicode_memory_allocator(target->region);
    SkUnicodeTextBlock *block = allocator.allocate(allocator.context, total);
    if (!block) return sk_unicode_text_error(error, SK_UNICODE_TEXT_NO_MEMORY, 0);
    block->info = info; block->allocator = allocator;
    unsigned char *data = (unsigned char*)sk_unicode_text_data(block);
    size_t at = 0;
    for (size_t i = 0; i < count; ++i) {
        if (parts[i].info.bytes) memcpy(data + at, parts[i].data, parts[i].info.bytes);
        at += parts[i].info.bytes;
    }
    data[at] = 0;
    SkUtf8View view; SkUtf8Error utf8;
    if (!sk_utf8_bind_validated(data, info, (size_t*)(block + 1), info.checkpoints, &view, &utf8)) {
        allocator.release(allocator.context, block);
        return sk_unicode_text_error(error, SK_UNICODE_TEXT_INVALID_UTF8, utf8.byte_offset);
    }
    sk_unicode_binding_commit(target, (SkUnicodeText){block});
    if (error) *error = (SkUnicodeTextError){0};
    return true;
}
static bool sk_unicode_binding_concat(SkUnicodeTextBinding *target, SkUnicodeTextArgument left,
                                      SkUnicodeTextArgument right, size_t limit, SkUnicodeTextError *error) {
    SkUtf8View parts[2] = {left.view, right.view};
    return sk_unicode_binding_from_views(target, parts, 2, limit, error);
}
static bool sk_unicode_binding_slice(SkUnicodeTextBinding *target, SkUnicodeTextArgument source,
                                     SkUtf8Bound start, SkUtf8Bound end, size_t limit, SkUnicodeTextError *error) {
    size_t byte_start, byte_end; SkUtf8Error utf8;
    if (!sk_utf8_slice_bounds(&source.view, start, end, &byte_start, &byte_end, &utf8))
        return sk_unicode_text_error(error, SK_UNICODE_TEXT_BOUNDS, utf8.byte_offset);
    size_t a = sk_utf8_clamp(start, source.view.info.scalars);
    size_t b = sk_utf8_clamp(end, source.view.info.scalars);
    if (b < a) b = a;
    SkUtf8View part = {source.view.data + byte_start, {byte_end - byte_start, b - a, 0,
        byte_end - byte_start == b - a}, NULL};
    return sk_unicode_binding_from_views(target, &part, 1, limit, error);
}
static int sk_unicode_compare(SkUnicodeTextArgument left, SkUnicodeTextArgument right) {
    size_t common = left.view.info.bytes < right.view.info.bytes ? left.view.info.bytes : right.view.info.bytes;
    int order = common ? memcmp(left.view.data, right.view.data, common) : 0;
    if (order) return order;
    return (left.view.info.bytes > right.view.info.bytes) - (left.view.info.bytes < right.view.info.bytes);
}
typedef struct { SkUtf8View view; size_t cursor; } SkUnicodeTextIterator;
static bool sk_unicode_next(SkUnicodeTextIterator *iterator, uint32_t *out, SkUtf8Error *error) {
    if (iterator->cursor == iterator->view.info.bytes) {
        if (error) *error = (SkUtf8Error){0};
        return false;
    }
    return sk_utf8_decode(iterator->view.data, iterator->view.info.bytes, &iterator->cursor, out, error);
}
static bool sk_unicode_binding_symbol(SkUnicodeTextBinding *target, uint32_t scalar,
                                      size_t limit, SkUnicodeTextError *error) {
    unsigned char bytes[4]; size_t length; SkUtf8Error utf8;
    if (!sk_utf8_encode(scalar, bytes, &length, &utf8))
        return sk_unicode_text_error(error, SK_UNICODE_TEXT_INVALID_UTF8, 0);
    return sk_unicode_binding_assign_utf8(target, bytes, length, limit, error);
}
static bool sk_unicode_single_symbol(SkUnicodeTextArgument text, uint32_t *out, SkUtf8Error *error) {
    if (text.view.info.scalars != 1) return sk_utf8_error(error, SK_UTF8_INVALID_SCALAR, 0);
    return sk_utf8_at(&text.view, 0, out, NULL, error);
}
static bool sk_unicode_write(FILE *file, SkUnicodeTextArgument text, SkUnicodeTextError *error) {
    if (!file) return sk_unicode_text_error(error, SK_UNICODE_TEXT_IO_ERROR, 0);
    errno = 0;
    if (fwrite(text.view.data, 1, text.view.info.bytes, file) != text.view.info.bytes)
        return sk_unicode_io_error(error, errno);
    if (error) *error = (SkUnicodeTextError){0};
    return true;
}
/* Only the private, unpublished read buffer may extend at the current tail. */
static bool sk_unicode_extend_read_scratch(SkMemoryRegion *region, unsigned char *data,
                                           size_t capacity, size_t grown) {
    if (!region || !data) return false;
    SkMemoryChunk *chunk = region->current;
    size_t offset = chunk->offset, extra = grown - capacity;
    if (offset > chunk->capacity || capacity > offset || extra > chunk->capacity - offset ||
        data != chunk->buffer + (offset - capacity)) return false;
    SkAllocHeader *header = sk_header_from_ptr(data);
    if (!header || header->owner_region != region || header->size != capacity) return false;
    header->size = grown;
    chunk->offset = offset + extra;
    return true;
}

/* Streaming read: scratch growth is bounded by the destination profile/allocator.
   Failure leaves target intact; consumed input and bump allocations are not rolled back. */
static bool sk_unicode_read_all(FILE *file, SkUnicodeTextBinding *target, size_t limit,
                                SkUnicodeTextError *error) {
    if (!file) return sk_unicode_text_error(error, SK_UNICODE_TEXT_IO_ERROR, 0);
    if (sk_mem_failed(target->region)) return sk_unicode_text_error(error, SK_UNICODE_TEXT_NO_MEMORY, 0);
    limit = sk_unicode_profile_limit(limit);
    unsigned char *data = NULL; size_t length = 0, capacity = 0;
    unsigned char chunk[4096]; bool success = false;
    while (true) {
        errno = 0;
        /* Reuse scratch space when available. At capacity, probe into the stack
           chunk before growing so EOF/exact-limit reads need no extra allocation. */
        unsigned char *input = capacity - length >= sizeof(chunk) ? data + length : chunk;
        size_t count = fread(input, 1, sizeof(chunk), file);
        if (ferror(file)) { sk_unicode_io_error(error, errno); break; }
        if (count > limit - length) { sk_unicode_text_error(error, SK_UNICODE_TEXT_LENGTH_LIMIT, 0); break; }
        /* A complete first block can be validated and copied straight into Text. */
        if (!capacity && feof(file))
            return sk_unicode_binding_assign_utf8(target, chunk, count, limit, error);
        if (count > capacity - length) {
            size_t wanted = length + count, grown = capacity ? capacity : (limit < sizeof(chunk) ? limit : sizeof(chunk));
            while (grown < wanted) {
                if (grown > limit / 2) { grown = wanted; break; }
                grown *= 2;
            }
            if (!sk_unicode_extend_read_scratch(target->region, data, capacity, grown)) {
                unsigned char *fresh = sk_unicode_memory_allocate(target->region, grown);
                if (!fresh) { sk_unicode_text_error(error, SK_UNICODE_TEXT_NO_MEMORY, 0); break; }
                if (length) memcpy(fresh, data, length);
                sk_unicode_memory_release(target->region, data);
                data = fresh;
            }
            capacity = grown;
        }
        if (count && input == chunk) memcpy(data + length, chunk, count);
        length += count;
        if (feof(file)) {
            success = sk_unicode_binding_assign_utf8(target, data, length, limit, error);
            break;
        }
        if (!count) { sk_unicode_text_error(error, SK_UNICODE_TEXT_IO_ERROR, 0); break; }
    }
    sk_unicode_memory_release(target->region, data);
    return success;
}
