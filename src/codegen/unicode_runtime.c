/* Staged, allocator-independent UTF-8 helpers; not emitted by codegen yet. */
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <limits.h>

#define SK_UTF8_STRIDE 64u
typedef enum {
    SK_UTF8_OK, SK_UTF8_INVALID, SK_UTF8_LENGTH_LIMIT,
    SK_UTF8_INDEX_STORAGE, SK_UTF8_BOUNDS, SK_UTF8_INVALID_SCALAR
} SkUtf8ErrorKind;
typedef struct {
    SkUtf8ErrorKind kind;
    size_t byte_offset;
    uint64_t index;
    int64_t signed_index;
    bool negative;
} SkUtf8Error;
typedef struct {
    size_t bytes, scalars, checkpoints;
    bool ascii;
} SkUtf8Info;
typedef struct {
    const unsigned char *data;
    SkUtf8Info info;
    const size_t *offsets;
} SkUtf8View;

static bool sk_utf8_error(SkUtf8Error *error, SkUtf8ErrorKind kind, size_t at) {
    if (error) *error = (SkUtf8Error){kind, at, 0, 0, false};
    return false;
}
static bool sk_unicode_scalar(uint32_t code) {
    return code <= 0x10ffff && !(code >= 0xd800 && code <= 0xdfff);
}
/* Outputs and cursor are committed only after successful decoding. */
static bool sk_utf8_decode(const unsigned char *data, size_t length, size_t *cursor,
                           uint32_t *scalar, SkUtf8Error *error) {
    size_t start = *cursor, at = start;
    if (!data || at >= length) return sk_utf8_error(error, SK_UTF8_INVALID, start);
    unsigned first = data[at++], extra; uint32_t value, minimum;
    if (first < 128) { value = first; extra = 0; minimum = 0; }
    else if (first >= 0xc2 && first <= 0xdf) { value = first & 31; extra = 1; minimum = 128; }
    else if (first >= 0xe0 && first <= 0xef) { value = first & 15; extra = 2; minimum = 2048; }
    else if (first >= 0xf0 && first <= 0xf4) { value = first & 7; extra = 3; minimum = 65536; }
    else return sk_utf8_error(error, SK_UTF8_INVALID, start);
    if (extra > length - at) return sk_utf8_error(error, SK_UTF8_INVALID, start);
    for (unsigned i = 0; i < extra; ++i) {
        unsigned byte = data[at++];
        if ((byte & 0xc0) != 0x80) return sk_utf8_error(error, SK_UTF8_INVALID, start);
        value = (value << 6) | (byte & 63);
    }
    if (value < minimum || !sk_unicode_scalar(value)) return sk_utf8_error(error, SK_UTF8_INVALID, start);
    *cursor = at; *scalar = value;
    if (error) *error = (SkUtf8Error){0};
    return true;
}
static bool sk_utf8_encode(uint32_t scalar, unsigned char out[4], size_t *length, SkUtf8Error *error) {
    if (!sk_unicode_scalar(scalar)) return sk_utf8_error(error, SK_UTF8_INVALID_SCALAR, 0);
    if (scalar < 128) { out[0] = (unsigned char)scalar; *length = 1; }
    else if (scalar < 2048) {
        out[0] = (unsigned char)(0xc0 | (scalar >> 6)); out[1] = (unsigned char)(0x80 | (scalar & 63)); *length = 2;
    } else if (scalar < 65536) {
        out[0] = (unsigned char)(0xe0 | (scalar >> 12)); out[1] = (unsigned char)(0x80 | ((scalar >> 6) & 63));
        out[2] = (unsigned char)(0x80 | (scalar & 63)); *length = 3;
    } else {
        out[0] = (unsigned char)(0xf0 | (scalar >> 18)); out[1] = (unsigned char)(0x80 | ((scalar >> 12) & 63));
        out[2] = (unsigned char)(0x80 | ((scalar >> 6) & 63)); out[3] = (unsigned char)(0x80 | (scalar & 63)); *length = 4;
    }
    if (error) *error = (SkUtf8Error){0};
    return true;
}
static bool sk_utf8_measure(const unsigned char *data, size_t length, size_t max_bytes,
                            SkUtf8Info *out, SkUtf8Error *error) {
    if (length > max_bytes) return sk_utf8_error(error, SK_UTF8_LENGTH_LIMIT, 0);
    size_t at = 0, count = 0; bool ascii = true;
    while (at < length) {
        uint32_t scalar;
        if (!sk_utf8_decode(data, length, &at, &scalar, error)) return false;
        if (scalar >= 128) ascii = false;
        ++count;
    }
    size_t checkpoints = ascii || count <= SK_UTF8_STRIDE ? 0 : (count - 1) / SK_UTF8_STRIDE;
    *out = (SkUtf8Info){length, count, checkpoints, ascii};
    if (error) *error = (SkUtf8Error){0};
    return true;
}
/* The same measured bytes must remain immutable while offsets are built/used.
   Ownership of data and index storage stays with the caller. Zero is implicit. */
static bool sk_utf8_bind_validated(const unsigned char *data, SkUtf8Info info,
                                   size_t *storage, size_t capacity,
                                   SkUtf8View *out, SkUtf8Error *error) {
    if (info.checkpoints > capacity || (info.checkpoints && !storage))
        return sk_utf8_error(error, SK_UTF8_INDEX_STORAGE, 0);
    if (info.checkpoints) {
        size_t at = 0;
        for (size_t i = 0; i < info.scalars; ++i) {
            if (i && i % SK_UTF8_STRIDE == 0) storage[i / SK_UTF8_STRIDE - 1] = at;
            uint32_t scalar;
            if (!sk_utf8_decode(data, info.bytes, &at, &scalar, error)) return false;
        }
    }
    *out = (SkUtf8View){data, info, info.checkpoints ? storage : NULL};
    if (error) *error = (SkUtf8Error){0};
    return true;
}
static bool sk_utf8_at(const SkUtf8View *view, uint64_t index, uint32_t *out,
                       size_t *decoded, SkUtf8Error *error) {
    if (index > SIZE_MAX || (size_t)index >= view->info.scalars) {
        sk_utf8_error(error, SK_UTF8_BOUNDS, 0);
        if (error) error->index = index;
        return false;
    }
    if (view->info.ascii) {
        *out = view->data[(size_t)index]; if (decoded) *decoded = 0;
        if (error) *error = (SkUtf8Error){0};
        return true;
    }
    size_t block = (size_t)index / SK_UTF8_STRIDE;
    size_t at = block ? view->offsets[block - 1] : 0;
    size_t skip = (size_t)index % SK_UTF8_STRIDE;
    uint32_t scalar = 0;
    for (size_t i = 0; i <= skip; ++i) if (!sk_utf8_decode(view->data, view->info.bytes, &at, &scalar, error)) return false;
    *out = scalar; if (decoded) *decoded = skip + 1;
    return true;
}
static bool sk_utf8_at_signed(const SkUtf8View *view, int64_t index, uint32_t *out,
                              size_t *decoded, SkUtf8Error *error) {
    if (index < 0) {
        sk_utf8_error(error, SK_UTF8_BOUNDS, 0);
        if (error) { error->negative = true; error->signed_index = index; }
        return false;
    }
    return sk_utf8_at(view, (uint64_t)index, out, decoded, error);
}
typedef struct { uint64_t value; bool negative; } SkUtf8Bound;
static SkUtf8Bound sk_utf8_bound_signed(int64_t value) {
    return (SkUtf8Bound){value < 0 ? 0 : (uint64_t)value, value < 0};
}
static SkUtf8Bound sk_utf8_bound_unsigned(uint64_t value) {
    return (SkUtf8Bound){value, false};
}
static size_t sk_utf8_clamp(SkUtf8Bound value, size_t length) {
    if (value.negative) return 0;
    if (value.value > SIZE_MAX || (size_t)value.value > length) return length;
    return (size_t)value.value;
}
static bool sk_utf8_slice_bounds(const SkUtf8View *view, SkUtf8Bound start, SkUtf8Bound end,
                                 size_t *byte_start, size_t *byte_end, SkUtf8Error *error) {
    size_t a = sk_utf8_clamp(start, view->info.scalars), b = sk_utf8_clamp(end, view->info.scalars);
    if (b < a) b = a;
    size_t at;
    if (view->info.ascii) { *byte_start = a; *byte_end = b; if (error) *error = (SkUtf8Error){0}; return true; }
    if (a == view->info.scalars) at = view->info.bytes;
    else {
        size_t block = a / SK_UTF8_STRIDE; at = block ? view->offsets[block - 1] : 0;
        uint32_t scalar;
        for (size_t i = 0; i < a % SK_UTF8_STRIDE; ++i) if (!sk_utf8_decode(view->data, view->info.bytes, &at, &scalar, error)) return false;
    }
    size_t beginning = at; uint32_t scalar;
    for (size_t i = a; i < b; ++i) if (!sk_utf8_decode(view->data, view->info.bytes, &at, &scalar, error)) return false;
    *byte_start = beginning; *byte_end = at;
    if (error) *error = (SkUtf8Error){0};
    return true;
}
static bool sk_utf8_slice_span(const SkUtf8View *view, int64_t start, int64_t end,
                               size_t *byte_start, size_t *byte_end, SkUtf8Error *error) {
    return sk_utf8_slice_bounds(view, sk_utf8_bound_signed(start), sk_utf8_bound_signed(end), byte_start, byte_end, error);
}
