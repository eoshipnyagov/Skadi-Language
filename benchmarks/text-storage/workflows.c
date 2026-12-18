/* Standalone research workflows. Rust substitutes model.c into this include. */
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#ifdef WORKFLOW_ALLOC_STATS
typedef union { max_align_t align; size_t bytes; } AllocationHeader;
static size_t requested_live, requested_peak, allocation_calls;
static size_t memcpy_bytes;
static int workflow_fail_after = -1;
static void *tracked_memcpy(void *destination, const void *source, size_t bytes) {
    memcpy_bytes += bytes; return memcpy(destination, source, bytes);
}
static void *tracked_malloc(size_t bytes) {
    if (workflow_fail_after == 0) { workflow_fail_after = -1; return NULL; }
    if (workflow_fail_after > 0) --workflow_fail_after;
    if (bytes > SIZE_MAX - sizeof(AllocationHeader)) return NULL;
    AllocationHeader *h = malloc(sizeof(*h) + bytes);
    if (!h) return NULL;
    h->bytes = bytes;
    requested_live += bytes; ++allocation_calls;
    if (requested_live > requested_peak) requested_peak = requested_live;
    return h + 1;
}
static void tracked_free(void *p) {
    if (!p) return;
    AllocationHeader *h = (AllocationHeader*)p - 1;
    requested_live -= h->bytes; free(h);
}
#define malloc tracked_malloc
#define free tracked_free
#undef memcpy
#define memcpy tracked_memcpy
#endif

#define main storage_model_main
#include "model.c"
#undef main

typedef struct { unsigned char *data; size_t len, capacity; } Bytes;
typedef struct { size_t begin, count, start, end; } Span;
typedef struct { Span *data; size_t len, capacity; } Spans;
typedef struct { uint32_t cp[8]; size_t prefix[8], len; unsigned char utf8[32]; size_t bytes; } Separator;
typedef struct { const Model *model; size_t i, at; } Cursor;

static uint32_t cursor_next(Cursor *c) {
    uint32_t cp = c->model->width ? get_fixed(c->model, c->i) : next(c->model->data, &c->at);
    ++c->i;
    if (c->model->width) c->at = c->i * c->model->width;
    return cp;
}
static size_t utf8_width(uint32_t cp) { return cp < 128 ? 1 : cp < 2048 ? 2 : cp < 65536 ? 3 : 4; }
static void bytes_free(Bytes *b) { model_free(b->data); memset(b, 0, sizeof(*b)); }
static int reserve(Bytes *b, size_t needed) {
    if (needed <= b->capacity) return 1;
    size_t capacity = b->capacity ? b->capacity : 32;
    while (capacity < needed) { if (capacity > SIZE_MAX / 2) { capacity = needed; break; } capacity *= 2; }
    unsigned char *data = model_alloc(capacity);
    if (!data) return 0;
    if (b->len) memcpy(data, b->data, b->len);
    model_free(b->data); b->data = data; b->capacity = capacity;
    return 1;
}
static int append(Bytes *b, const unsigned char *s, size_t n) {
    if (n > SIZE_MAX - b->len - 1 || !reserve(b, b->len + n + 1)) return 0;
    if (n) memcpy(b->data + b->len, s, n);
    b->len += n; b->data[b->len] = 0;
    return 1;
}
static int append_cp(Bytes *b, uint32_t cp) {
    unsigned char s[4]; size_t n = encode(s, cp);
    return append(b, s, n);
}
static int push_span(Spans *s, Span value) {
    if (s->len == s->capacity) {
        size_t capacity = s->capacity ? s->capacity * 2 : 8;
        if (capacity < s->capacity || capacity > SIZE_MAX / sizeof(Span)) return 0;
        Span *data = model_alloc(capacity * sizeof(Span));
        if (!data) return 0;
        if (s->len) memcpy(data, s->data, s->len * sizeof(Span));
        model_free(s->data); s->data = data; s->capacity = capacity;
    }
    s->data[s->len++] = value; return 1;
}
static int separator_init(Separator *sep, const unsigned char *s, size_t bytes) {
    memset(sep, 0, sizeof(*sep));
    if (!bytes || bytes > sizeof(sep->utf8)) return 0;
    size_t at = 0;
    while (at < bytes) {
        if (sep->len == 8 || !decode(s, bytes, &at, &sep->cp[sep->len])) return 0;
        ++sep->len;
    }
    memcpy(sep->utf8, s, bytes); sep->bytes = bytes;
    for (size_t i = 1, matched = 0; i < sep->len; ++i) {
        while (matched && sep->cp[i] != sep->cp[matched]) matched = sep->prefix[matched - 1];
        if (sep->cp[i] == sep->cp[matched]) ++matched;
        sep->prefix[i] = matched;
    }
    return 1;
}
/* KMP with non-overlapping matches; spans borrow the immutable source. */
static int split_spans(const Model *m, const Separator *sep, Spans *result) {
    Cursor c = {m, 0, 0}; size_t starts[8] = {0}, matched = 0, begin = 0, start = 0;
    while (c.i < m->count) {
        starts[c.i % 8] = c.at;
        uint32_t cp = cursor_next(&c);
        while (matched && cp != sep->cp[matched]) matched = sep->prefix[matched - 1];
        if (cp == sep->cp[matched]) ++matched;
        if (matched == sep->len) {
            size_t match_begin = c.i - sep->len;
            if (!push_span(result, (Span){begin, match_begin - begin, start, starts[match_begin % 8]})) return 0;
            begin = c.i; start = c.at; matched = 0;
        }
    }
    return push_span(result, (Span){begin, m->count - begin, start, c.at});
}
static size_t offset_at(const Model *m, size_t i) {
    if (m->width) return i * m->width;
    if (m->ascii) return i;
    size_t at = 0, skip = i;
    if (m->mode == FULL_INDEX) return m->index[i];
    if (m->mode == SPARSE64) { at = m->index[i / 64]; skip = i % 64; }
    while (skip--) (void)next(m->data, &at);
    return at;
}
static Span range_span(const Model *m, size_t begin, size_t count) {
    size_t start = offset_at(m, begin), end = start;
    if (m->width) end += count * m->width;
    else for (size_t i = 0; i < count; ++i) (void)next(m->data, &end);
    return (Span){begin, count, start, end};
}
static int clone_span(const Model *m, Span span, Model *out) {
    if (!m->width) return build(out, m->data + span.start, span.end - span.start, m->mode);
    memset(out, 0, sizeof(*out)); uint32_t maximum = 0;
    for (size_t i = 0; i < span.count; ++i) {
        uint32_t cp = get_fixed(m, span.begin + i);
        out->bytes += utf8_width(cp); if (cp > maximum) maximum = cp;
    }
    out->count = span.count; out->mode = m->mode; out->ascii = maximum < 128;
    out->width = m->mode == UTF32 ? 4 : maximum <= 255 ? 1 : maximum <= 65535 ? 2 : 4;
    if (span.count > SIZE_MAX / out->width - 1) return 0;
    out->data_capacity = (span.count + 1) * out->width;
    out->data = model_alloc(out->data_capacity); if (!out->data) return 0;
    if (out->width == m->width) memcpy(out->data, m->data + span.start, span.count * out->width);
    else for (size_t i = 0; i < span.count; ++i) store(out->data, i, out->width, get_fixed(m, span.begin + i));
    store(out->data, span.count, out->width, 0); return 1;
}
static size_t span_utf8_bytes(const Model *m, Span s) {
    if (!m->width) return s.end - s.start;
    size_t bytes = 0;
    for (size_t i = 0; i < s.count; ++i) bytes += utf8_width(get_fixed(m, s.begin + i));
    return bytes;
}
static int append_span(Bytes *out, const Model *m, Span s) {
    if (!m->width) return append(out, m->data + s.start, s.end - s.start);
    for (size_t i = 0; i < s.count; ++i) if (!append_cp(out, get_fixed(m, s.begin + i))) return 0;
    return 1;
}
static int join_spans(const Model *m, const Spans *spans, const Separator *sep, unsigned strategy, Bytes *out) {
    if (strategy == 0) {
        size_t needed = 1;
        for (size_t i = 0; i < spans->len; ++i) {
            size_t bytes = span_utf8_bytes(m, spans->data[i]);
            if (i) { if (sep->bytes > SIZE_MAX - needed) return 0; needed += sep->bytes; }
            if (bytes > SIZE_MAX - needed) return 0;
            needed += bytes;
        }
        out->data = model_alloc(needed); if (!out->data) return 0;
        out->capacity = needed;
    }
    for (size_t i = 0; i < spans->len; ++i) {
        if (strategy == 2) {
            size_t bytes = span_utf8_bytes(m, spans->data[i]), separator = i ? sep->bytes : 0;
            if (bytes > SIZE_MAX - separator - 1 || out->len > SIZE_MAX - bytes - separator - 1) return 0;
            Bytes fresh = {0}; fresh.capacity = out->len + bytes + separator + 1;
            fresh.data = model_alloc(fresh.capacity); if (!fresh.data) return 0;
            if (!append(&fresh, out->data, out->len) || (i && !append(&fresh, sep->utf8, sep->bytes)) || !append_span(&fresh, m, spans->data[i])) { bytes_free(&fresh); return 0; }
            bytes_free(out); *out = fresh;
        } else if ((i && !append(out, sep->utf8, sep->bytes)) || !append_span(out, m, spans->data[i])) return 0;
    }
    return append(out, sep->utf8, 0);
}
static int owned_split_join(const Model *m, const Spans *spans, const Separator *sep, int small_index, Bytes *out) {
    if (spans->len > SIZE_MAX / sizeof(Model)) return 0;
    Model *pieces = model_alloc(spans->len * sizeof(Model)); if (!pieces) return 0;
    memset(pieces, 0, spans->len * sizeof(Model)); int ok = 0; size_t needed = 1;
    for (size_t i = 0; i < spans->len; ++i) {
        Span span = spans->data[i];
        int built = small_index && !m->width && m->mode == SPARSE64 && span.count <= 64
            ? build(&pieces[i], m->data + span.start, span.end - span.start, UTF8)
            : clone_span(m, span, &pieces[i]);
        if (!built) goto cleanup;
        if (i) { if (sep->bytes > SIZE_MAX - needed) goto cleanup; needed += sep->bytes; }
        if (pieces[i].bytes > SIZE_MAX - needed) goto cleanup;
        needed += pieces[i].bytes;
    }
    out->data = model_alloc(needed); if (!out->data) goto cleanup;
    out->capacity = needed;
    for (size_t i = 0; i < spans->len; ++i) {
        Span all = {0, pieces[i].count, 0, pieces[i].width ? pieces[i].count * pieces[i].width : pieces[i].bytes};
        if ((i && !append(out, sep->utf8, sep->bytes)) || !append_span(out, &pieces[i], all)) goto cleanup;
    }
    ok = append(out, sep->utf8, 0);
cleanup:
    for (size_t i = 0; i < spans->len; ++i) destroy(&pieces[i]);
    model_free(pieces); return ok;
}
static uint32_t random_step(uint32_t *seed) { *seed ^= *seed << 13; *seed ^= *seed >> 17; *seed ^= *seed << 5; return *seed; }
static int slice_batch(const Model *m, Bytes *out) {
    size_t count = m->count < 16 ? m->count : 16; uint32_t seed = 0x9e3779b9;
    for (size_t i = 0; i < 32; ++i) {
        size_t begin = random_step(&seed) % (m->count - count + 1);
        Model piece = {0};
        if (!clone_span(m, range_span(m, begin, count), &piece)) { destroy(&piece); return 0; }
        Span all = {0, count, 0, piece.width ? count * piece.width : piece.bytes};
        int ok = append_span(out, &piece, all); destroy(&piece);
        if (!ok) return 0;
    }
    return append(out, m->data, 0);
}
static int finish_model(Bytes *encoded, Mode mode, Bytes *out) {
    Model result = {0};
    if (!append(encoded, (const unsigned char*)"", 0)) return 0;
    if (!build(&result, encoded->data, encoded->len, mode)) { destroy(&result); return 0; }
    out->data = export_copy(&result); out->len = result.bytes; out->capacity = result.bytes + 1;
    destroy(&result); return out->data != NULL;
}
static int replace_stream(const Model *m, Bytes *out) {
    Cursor c = {m, 0, 0}; Bytes encoded = {0}; int ok = 0;
    while (c.i < m->count) {
        uint32_t cp = cursor_next(&c);
        if (!append_cp(&encoded, cp == 0x61 ? 0x1f680 : cp)) goto cleanup;
    }
    ok = finish_model(&encoded, m->mode, out);
cleanup:
    bytes_free(&encoded); return ok;
}
static uint32_t edit_value(size_t i) { const uint32_t values[] = {0x1f680, 0xe9, 0x41, 0}; return values[i % 4]; }
static int edit_symbols(const Model *m, size_t edits, Bytes *out) {
    if (m->count > SIZE_MAX / sizeof(uint32_t)) return 0;
    uint32_t *symbols = model_alloc((m->count ? m->count : 1) * sizeof(uint32_t));
    if (!symbols) return 0;
    Cursor c = {m, 0, 0};
    for (size_t i = 0; i < m->count; ++i) symbols[i] = cursor_next(&c);
    uint32_t seed = 0x9e3779b9;
    for (size_t i = 0; i < edits && m->count; ++i) symbols[random_step(&seed) % m->count] = edit_value(i);
    Bytes encoded = {0}; int ok = 0;
    for (size_t i = 0; i < m->count; ++i) if (!append_cp(&encoded, symbols[i])) goto cleanup;
    ok = finish_model(&encoded, m->mode, out);
cleanup:
    model_free(symbols); bytes_free(&encoded); return ok;
}
/* Explicit copy/rebuild baseline, not an optimized unique-owner Text editor. */
static int edit_rebuild(const Model *m, size_t edits, Bytes *out) {
    const Model *current = m; Model owned = {0}; uint32_t seed = 0x9e3779b9;
    int ok = 0;
    for (size_t i = 0; i < edits && m->count; ++i) {
        size_t position = random_step(&seed) % m->count;
        Cursor c = {current, 0, 0}; Bytes encoded = {0}; Model fresh = {0};
        while (c.i < current->count) {
            size_t index = c.i; uint32_t cp = cursor_next(&c);
            if (!append_cp(&encoded, index == position ? edit_value(i) : cp)) { bytes_free(&encoded); goto cleanup; }
        }
        int built = build(&fresh, encoded.data, encoded.len, m->mode); bytes_free(&encoded);
        if (!built) { destroy(&fresh); goto cleanup; }
        destroy(&owned); owned = fresh; current = &owned;
    }
    out->data = export_copy(current); out->len = current->bytes; out->capacity = current->bytes + 1;
    ok = out->data != NULL;
cleanup:
    destroy(&owned); return ok;
}

static const char *workflow_names[] = {"slice_copy32", "split_join_exact", "split_join_grow", "split_owned_join", "split_join_naive", "replace_stream", "edit_text1", "edit_symbols1", "edit_text32", "edit_symbols32", "split_owned_join_short"};
static int workflow(const Model *m, const Separator *sep, unsigned operation, Bytes *out) {
    memset(out, 0, sizeof(*out)); int ok;
    if (operation == 0) ok = slice_batch(m, out);
    else if (operation <= 4 || operation == 10) {
        Spans spans = {0}; ok = split_spans(m, sep, &spans);
        if (ok) ok = operation == 3 || operation == 10 ? owned_split_join(m, &spans, sep, operation == 10, out) : join_spans(m, &spans, sep, operation == 1 ? 0 : operation == 2 ? 1 : 2, out);
        model_free(spans.data);
    } else if (operation == 5) ok = replace_stream(m, out);
    else if (operation == 6 || operation == 8) ok = edit_rebuild(m, operation == 6 ? 1 : 32, out);
    else ok = edit_symbols(m, operation == 7 ? 1 : 32, out);
    if (!ok) bytes_free(out);
    return ok;
}
static uint64_t checksum(const Bytes *b) {
    uint64_t hash = UINT64_C(0xcbf29ce484222325);
    for (size_t i = 0; i < b->len; ++i) hash = (hash ^ b->data[i]) * UINT64_C(0x100000001b3);
    return hash;
}
static int verify_one(const Model *m, const Separator *sep, unsigned op, const unsigned char *expected, size_t bytes) {
    Bytes out = {0}; int ok = workflow(m, sep, op, &out);
    ok = ok && out.len == bytes && (!bytes || memcmp(out.data, expected, bytes) == 0);
    bytes_free(&out); return ok;
}
static int workflow_self_test(void) {
    const unsigned char source[] = {'|','|','a',0xd0,0xaf,0,0xf0,0x9f,0x9a,0x80,'|','|','|','|','x','|','|'};
    Separator sep; if (!separator_init(&sep, (const unsigned char*)"||", 2)) return 40;
    if (separator_init(&sep, source, 0)) return 41;
    if (!separator_init(&sep, (const unsigned char*)"||", 2)) return 42;
    for (int mode = 0; mode < 5; ++mode) {
        Model m = {0}; if (!build(&m, source, sizeof(source), (Mode)mode)) return 43;
        Spans pieces = {0}; if (!split_spans(&m, &sep, &pieces) || pieces.len != 5) return 44;
        const size_t lengths[] = {0,4,0,1,0};
        for (size_t i = 0; i < 5; ++i) if (pieces.data[i].count != lengths[i]) return 45;
        model_free(pieces.data);
        for (unsigned op = 1; op <= 4; ++op) if (!verify_one(&m, &sep, op, source, sizeof(source))) return 46;
        if (!verify_one(&m, &sep, 10, source, sizeof(source))) return 81;
        Bytes expected = {0}; Cursor c = {&m, 0, 0};
        while (c.i < m.count) { uint32_t cp = cursor_next(&c); if (!append_cp(&expected, cp == 'a' ? 0x1f680 : cp)) return 47; }
        if (!verify_one(&m, &sep, 5, expected.data, expected.len)) return 48;
        bytes_free(&expected);
        for (unsigned edits = 1; edits <= 32; edits *= 32) {
            uint32_t oracle[32]; c = (Cursor){&m,0,0};
            for (size_t i = 0; i < m.count; ++i) oracle[i] = cursor_next(&c);
            uint32_t seed = 0x9e3779b9;
            for (unsigned i = 0; i < edits; ++i) oracle[random_step(&seed) % m.count] = edit_value(i);
            for (size_t i = 0; i < m.count; ++i) if (!append_cp(&expected, oracle[i])) return 49;
            if (!verify_one(&m, &sep, edits == 1 ? 6 : 8, expected.data, expected.len) || !verify_one(&m, &sep, edits == 1 ? 7 : 9, expected.data, expected.len)) return 50;
            bytes_free(&expected);
        }
        if (!workflow(&m, &sep, 0, &expected) || expected.len != sizeof(source) * 32) return 51;
        for (size_t i = 0; i < 32; ++i) if (memcmp(expected.data + i * sizeof(source), source, sizeof(source)) != 0) return 52;
        bytes_free(&expected);
#ifdef WORKFLOW_ALLOC_STATS
        size_t baseline = requested_live;
        for (unsigned op = 0; op < 11; ++op) {
            int succeeded = 0;
            for (int fail = 0; fail < 512; ++fail) {
                workflow_fail_after = fail; Bytes out = {0};
                int ok = workflow(&m, &sep, op, &out); bytes_free(&out); workflow_fail_after = -1;
                if (requested_live != baseline) return 53;
                if (ok) { succeeded = 1; break; }
            }
            if (!succeeded) return 54;
        }
#endif
        destroy(&m);
        if (!build(&m, source, 0, (Mode)mode)) return 55;
        for (unsigned op = 0; op < 11; ++op) if (!verify_one(&m, &sep, op, source, 0)) return 56;
        destroy(&m);
    }
    const unsigned char unicode_source[] = {0xe7,0x95,0x8c,':','x',0xe7,0x95,0x8c,':'};
    const unsigned char unicode_sep[] = {0xe7,0x95,0x8c,':'};
    for (int mode = 0; mode < 5; ++mode) {
        Model m = {0}; Spans pieces = {0};
        if (!separator_init(&sep, unicode_sep, sizeof(unicode_sep)) || !build(&m, unicode_source, sizeof(unicode_source), (Mode)mode)) return 58;
        if (!split_spans(&m, &sep, &pieces) || pieces.len != 3 || pieces.data[0].count || pieces.data[1].count != 1 || pieces.data[2].count) return 59;
        model_free(pieces.data);
        for (unsigned op = 1; op <= 4; ++op) if (!verify_one(&m, &sep, op, unicode_source, sizeof(unicode_source))) return 77;
        if (!verify_one(&m, &sep, 10, unicode_source, sizeof(unicode_source))) return 82;
        destroy(&m);
        pieces = (Spans){0};
        if (!separator_init(&sep, (const unsigned char*)"aa", 2) || !build(&m, (const unsigned char*)"aaaaa", 5, (Mode)mode)) return 78;
        if (!split_spans(&m, &sep, &pieces) || pieces.len != 3 || pieces.data[0].count || pieces.data[1].count || pieces.data[2].count != 1) return 79;
        model_free(pieces.data); destroy(&m);
        pieces = (Spans){0};
        const unsigned char pattern8[] = "ababababXabababab";
        if (!separator_init(&sep, pattern8, 8) || !build(&m, pattern8, sizeof(pattern8) - 1, (Mode)mode)) return 86;
        if (!split_spans(&m, &sep, &pieces) || pieces.len != 3 || pieces.data[0].count || pieces.data[1].count != 1 || pieces.data[2].count) return 87;
        model_free(pieces.data);
        for (unsigned op = 1; op <= 4; ++op) if (!verify_one(&m, &sep, op, pattern8, sizeof(pattern8) - 1)) return 88;
        destroy(&m);
    }
#ifdef WORKFLOW_ALLOC_STATS
    if (requested_live) return 57;
#endif
    puts("ok"); return 0;
}
static int run_workflows(const unsigned char *input, size_t bytes, Mode mode, int verify, int selected) {
    Model m = {0}; Separator sep;
    if (!build(&m, input, bytes, mode) || !separator_init(&sep, (const unsigned char*)"||", 2)) return 60;
    Spans check = {0};
    if (!split_spans(&m, &sep, &check)) return 80;
    printf("source,%zu,%zu,%zu,%u\n", m.count, check.len, m.data_capacity + m.index_count * sizeof(uint32_t) + sizeof(m), m.width);
    model_free(check.data);
    for (unsigned op = 0; op < 11; ++op) {
        if (selected >= 0 && op != (unsigned)selected) continue;
        Bytes expected = {0}; if (!workflow(&m, &sep, op, &expected)) return 61;
        uint64_t hash = checksum(&expected); size_t output_bytes = expected.len;
        if (((op >= 1 && op <= 4) || op == 10) && (expected.len != bytes || memcmp(expected.data, input, bytes) != 0)) return 62;
        bytes_free(&expected);
        if (verify) { printf("verify,%s,%zu,%016" PRIx64 "\n", workflow_names[op], output_bytes, hash); continue; }
#ifdef WORKFLOW_ALLOC_STATS
        size_t baseline = requested_live; requested_peak = baseline; allocation_calls = 0; memcpy_bytes = 0;
        Bytes out = {0}; if (!workflow(&m, &sep, op, &out)) return 63;
        size_t allocations_used = allocation_calls, extra_peak = requested_peak - baseline;
        if (out.len != output_bytes || checksum(&out) != hash) return 64;
        bytes_free(&out); if (requested_live != baseline) return 65;
        printf("stats,%s,%zu,%zu,%zu,%016" PRIx64 ",%zu\n", workflow_names[op], allocations_used, extra_peak, output_bytes, hash, memcpy_bytes);
#else
        size_t repetitions = m.count <= 512 ? 32 : 4; uint64_t samples[5];
        for (unsigned sample = 0; sample < 6; ++sample) {
            uint64_t start = clock_ns();
            for (size_t repeat = 0; repeat < repetitions; ++repeat) {
                BARRIER(); Bytes out = {0}; if (!workflow(&m, &sep, op, &out)) return 66;
                if (out.len != output_bytes) return 67;
                /* Consume a byte without adding a second full scan to the timing. */
                sink ^= out.len ? out.data[out.len / 2] : 0; bytes_free(&out);
            }
            if (sample) samples[sample - 1] = clock_ns() - start;
        }
        qsort(samples, 5, sizeof(*samples), compare_u64);
        printf("time,%s,%" PRIu64 ",%" PRIu64 ",%" PRIu64 ",%zu,%zu,%016" PRIx64 "\n", workflow_names[op], samples[2], samples[0], samples[4], repetitions, output_bytes, hash);
#endif
    }
    destroy(&m);
#ifdef WORKFLOW_ALLOC_STATS
    if (requested_live) return 68;
#endif
    return 0;
}
int main(int argc, char **argv) {
    if (argc == 2 && strcmp(argv[1], "--self-test") == 0) return workflow_self_test();
    if (argc != 3 && argc != 4 && argc != 5) return 70;
    int selected = -1;
    if (argc == 4 && strcmp(argv[3], "--verify") != 0) return 83;
    if (argc == 5) {
        if (strcmp(argv[3], "--operation") != 0) return 84;
        for (int i = 0; i < 11; ++i) if (strcmp(argv[4], workflow_names[i]) == 0) selected = i;
        if (selected < 0) return 85;
    }
    int mode = -1;
    for (int i = 0; i < 5; ++i) if (strcmp(argv[2], names[i]) == 0) mode = i;
    if (mode < 0) return 71;
    FILE *file = fopen(argv[1], "rb"); if (!file) return 72;
    if (fseek(file, 0, SEEK_END) != 0) return 73;
    long length = ftell(file); if (length < 0 || fseek(file, 0, SEEK_SET) != 0) return 74;
    unsigned char *input = malloc((size_t)length + 1); if (!input) return 75;
    if (fread(input, 1, (size_t)length, file) != (size_t)length) return 76;
    fclose(file); input[length] = 0;
#ifdef WORKFLOW_ALLOC_STATS
    /* Fixture memory is excluded from operation scratch accounting. */
    size_t input_live = requested_live; requested_live = 0;
#endif
    int result = run_workflows(input, (size_t)length, (Mode)mode, argc == 4, selected);
#ifdef WORKFLOW_ALLOC_STATS
    requested_live += input_live;
#endif
    free(input); return result;
}
