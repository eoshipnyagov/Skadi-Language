/* Two-Way byte matching over immutable, length-bearing UTF-8 views.
   Critical factorization keeps worst-case search linear with constant scratch space. */
static int sk_unicode_search_order(unsigned char left, unsigned char right) {
    return (left > right) - (left < right);
}
typedef struct { size_t cut, period, remembered; } SkUnicodeSearchPattern;

/* Store the cut position directly, avoiding a signed -1 suffix sentinel. */
static size_t sk_unicode_search_cut(SkUtf8View needle, bool reverse, size_t *period) {
    size_t cut = 0, candidate = 0, offset = 1;
    *period = 1;
    while (offset < needle.info.bytes - candidate) {
        int order = sk_unicode_search_order(needle.data[candidate + offset],
                                            needle.data[cut + offset - 1]);
        if (reverse) order = -order;
        if (order < 0) {
            candidate += offset;
            offset = 1;
            *period = candidate - cut + 1;
        } else if (!order) {
            if (offset == *period) {
                candidate += *period;
                offset = 1;
            } else ++offset;
        } else {
            cut = ++candidate;
            offset = *period = 1;
        }
    }
    return cut;
}
static SkUnicodeSearchPattern sk_unicode_search_prepare(SkUtf8View needle) {
    size_t forward_period, reverse_period;
    size_t forward = sk_unicode_search_cut(needle, false, &forward_period);
    size_t reverse = sk_unicode_search_cut(needle, true, &reverse_period);
    size_t cut = forward > reverse ? forward : reverse;
    size_t period = forward > reverse ? forward_period : reverse_period;
    bool periodic = cut <= needle.info.bytes - period;
    for (size_t i = 0; periodic && i < cut; ++i)
        periodic = !sk_unicode_search_order(needle.data[i], needle.data[i + period]);
    if (periodic) return (SkUnicodeSearchPattern){cut, period, needle.info.bytes - period};
    size_t right = needle.info.bytes - cut;
    return (SkUnicodeSearchPattern){cut, (cut > right ? cut : right) + 1, 0};
}
static size_t sk_unicode_search_prepared(SkUtf8View text, SkUtf8View needle,
                                         SkUnicodeSearchPattern pattern) {
    size_t length = needle.info.bytes;
    if (!length) return 0;
    if (length > text.info.bytes) return SIZE_MAX;
    if (length == 1) {
        const unsigned char *match = memchr(text.data, needle.data[0], text.info.bytes);
        return match ? (size_t)(match - text.data) : SIZE_MAX;
    }
    size_t position = 0, memory = 0, last = text.info.bytes - length;
    while (true) {
        size_t at = pattern.cut > memory ? pattern.cut : memory;
        while (at < length && !sk_unicode_search_order(needle.data[at], text.data[position + at])) ++at;
        size_t shift;
        if (at < length) {
            shift = at - pattern.cut + 1;
            memory = 0;
        } else {
            at = pattern.cut;
            while (at > memory && !sk_unicode_search_order(needle.data[at - 1], text.data[position + at - 1])) --at;
            if (at <= memory) return position;
            shift = pattern.period;
            memory = pattern.remembered;
        }
        if (shift > last - position) return SIZE_MAX;
        position += shift;
    }
}
static size_t sk_unicode_search_bytes(SkUtf8View text, SkUtf8View needle) {
    SkUnicodeSearchPattern pattern = {0};
    if (needle.info.bytes > 1 && needle.info.bytes <= text.info.bytes)
        pattern = sk_unicode_search_prepare(needle);
    return sk_unicode_search_prepared(text, needle, pattern);
}
/* Valid UTF-8 needles start/end on scalar boundaries. Seek the nearest stored
   checkpoint once; no decoding or full-prefix rescan is needed per candidate. */
static size_t sk_unicode_search_scalar_position(SkUtf8View text, size_t byte_position) {
    if (!byte_position || text.info.ascii) return byte_position;
    size_t low = 0, high = text.info.checkpoints;
    while (low < high) {
        size_t middle = low + (high - low) / 2;
        if (text.offsets[middle] <= byte_position) low = middle + 1;
        else high = middle;
    }
    size_t at = low ? text.offsets[low - 1] : 0;
    size_t scalar = low * SK_UTF8_STRIDE;
    while (at < byte_position) {
        if ((text.data[at] & 0xc0) != 0x80) ++scalar;
        ++at;
    }
    return scalar;
}
static SkInt sk_unicode_find(SkUnicodeTextArgument text, SkUnicodeTextArgument needle) {
    size_t position = sk_unicode_search_bytes(text.view, needle.view);
    return position == SIZE_MAX ? (SkInt)-1 : (SkInt)sk_unicode_search_scalar_position(text.view, position);
}
static bool sk_unicode_contains(SkUnicodeTextArgument text, SkUnicodeTextArgument needle) {
    return sk_unicode_search_bytes(text.view, needle.view) != SIZE_MAX;
}
