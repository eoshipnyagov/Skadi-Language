/* Research prototypes, not Skadi runtime implementations. */
#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L
#endif
#include <stdint.h>
#include <stddef.h>
#include <stdlib.h>
#include <stdio.h>
#include <string.h>
#include <inttypes.h>
#if defined(_WIN32)
#include <windows.h>
#else
#include <time.h>
#endif

#if defined(__GNUC__) || defined(__clang__)
#define NOINLINE __attribute__((noinline))
#define BARRIER() __asm__ __volatile__("" ::: "memory")
#else
#error This research harness requires GCC or Clang
#endif

typedef enum { UTF8, UTF32, FULL_INDEX, SPARSE64, COMPACT } Mode;
typedef struct {
    unsigned char *data;
    uint32_t *index;
    size_t count, bytes, data_capacity, index_count;
    unsigned width;
    Mode mode;
    int ascii;
} Model;
static const char *names[] = {"utf8", "utf32", "utf8_index", "utf8_sparse64", "compact"};
static volatile uint64_t sink;

#ifdef MODEL_TEST_ALLOCATOR
static size_t live, allocations;
static int fail_after = -1;
static void *model_alloc(size_t n) {
    if (fail_after == 0) { fail_after = -1; return NULL; }
    if (fail_after > 0) --fail_after;
    void *p = malloc(n);
    if (p) { ++live; ++allocations; }
    return p;
}
static void model_free(void *p) { if (p) --live; free(p); }
#else
#define model_alloc malloc
#define model_free free
#endif

static void destroy(Model *m) {
    model_free(m->index); model_free(m->data);
    memset(m, 0, sizeof(*m));
}

static int decode(const unsigned char *s, size_t n, size_t *at, uint32_t *out) {
    if (*at >= n) return 0;
    unsigned a = s[(*at)++], extra;
    uint32_t value, minimum;
    if (a < 128) { *out = a; return 1; }
    if (a >= 0xc2 && a <= 0xdf) { value = a & 31; extra = 1; minimum = 128; }
    else if (a >= 0xe0 && a <= 0xef) { value = a & 15; extra = 2; minimum = 2048; }
    else if (a >= 0xf0 && a <= 0xf4) { value = a & 7; extra = 3; minimum = 65536; }
    else return 0;
    if (extra > n - *at) return 0;
    for (unsigned i = 0; i < extra; ++i) {
        unsigned b = s[(*at)++];
        if ((b & 0xc0) != 0x80) return 0;
        value = (value << 6) | (b & 63);
    }
    if (value < minimum || value > 0x10ffff || (value >= 0xd800 && value <= 0xdfff)) return 0;
    *out = value;
    return 1;
}

/* Validated input permits a smaller decoder in query loops. */
static uint32_t next(const unsigned char *s, size_t *at) {
    unsigned a = s[(*at)++];
    if (a < 128) return a;
    uint32_t value;
    unsigned extra;
    if (a < 0xe0) { value = a & 31; extra = 1; }
    else if (a < 0xf0) { value = a & 15; extra = 2; }
    else { value = a & 7; extra = 3; }
    while (extra--) value = (value << 6) | (s[(*at)++] & 63);
    return value;
}

static void store(unsigned char *data, size_t i, unsigned width, uint32_t value) {
    if (width == 1) data[i] = (unsigned char)value;
    else if (width == 2) ((uint16_t*)data)[i] = (uint16_t)value;
    else ((uint32_t*)data)[i] = value;
}
static uint32_t get_fixed(const Model *m, size_t i) {
    if (m->width == 1) return m->data[i];
    if (m->width == 2) return ((const uint16_t*)m->data)[i];
    return ((const uint32_t*)m->data)[i];
}

static NOINLINE int build(Model *m, const unsigned char *s, size_t bytes, Mode mode) {
    memset(m, 0, sizeof(*m));
    size_t at = 0, count = 0;
    uint32_t maximum = 0, cp;
    while (at < bytes) {
        if (!decode(s, bytes, &at, &cp)) return 0;
        if (cp > maximum) maximum = cp;
        ++count;
    }
    m->count = count; m->bytes = bytes; m->mode = mode; m->ascii = maximum < 128;
    m->width = mode == UTF32 ? 4 : mode == COMPACT ? (maximum <= 255 ? 1 : maximum <= 65535 ? 2 : 4) : 0;
    if (m->width) {
        if (count > SIZE_MAX / m->width - 1) return 0;
        m->data_capacity = (count + 1) * m->width;
    } else {
        if (bytes == SIZE_MAX) return 0;
        m->data_capacity = bytes + 1;
    }
    m->data = model_alloc(m->data_capacity);
    if (!m->data) return 0;
    if (!m->width || (m->ascii && m->width == 1)) { memcpy(m->data, s, bytes); m->data[bytes] = 0; }
    if (m->width && !(m->ascii && m->width == 1)) {
        at = 0;
        for (size_t i = 0; i < count; ++i) store(m->data, i, m->width, next(s, &at));
        store(m->data, count, m->width, 0);
    }
    if (!m->ascii && (mode == FULL_INDEX || mode == SPARSE64)) {
        if (bytes > UINT32_MAX) { destroy(m); return 0; }
        m->index_count = mode == FULL_INDEX ? count + 1 : count / 64 + 1;
        if (m->index_count > SIZE_MAX / sizeof(uint32_t)) { destroy(m); return 0; }
        m->index = model_alloc(m->index_count * sizeof(uint32_t));
        if (!m->index) { destroy(m); return 0; }
        at = 0;
        for (size_t i = 0; i <= count; ++i) {
            if (mode == FULL_INDEX) m->index[i] = (uint32_t)at;
            else if (i % 64 == 0) m->index[i / 64] = (uint32_t)at;
            if (i < count) (void)next(s, &at);
        }
    }
    return 1;
}

static NOINLINE uint32_t symbol_at(const Model *m, size_t i) {
    if (i >= m->count) return 0;
    if (m->width) return get_fixed(m, i);
    if (m->ascii) return m->data[i];
    size_t at = 0, skip = i;
    if (m->mode == FULL_INDEX) { at = m->index[i]; skip = 0; }
    else if (m->mode == SPARSE64) { at = m->index[i / 64]; skip = i % 64; }
    while (skip--) (void)next(m->data, &at);
    return next(m->data, &at);
}

static NOINLINE uint64_t scan(const Model *m) {
    uint64_t sum = 0;
    if (m->width == 1 || (!m->width && m->ascii)) for (size_t i = 0; i < m->count; ++i) sum += m->data[i];
    else if (m->width == 2) for (size_t i = 0; i < m->count; ++i) sum += ((uint16_t*)m->data)[i];
    else if (m->width == 4) for (size_t i = 0; i < m->count; ++i) sum += ((uint32_t*)m->data)[i];
    else { size_t at = 0; while (at < m->bytes) sum += next(m->data, &at); }
    return sum;
}
static NOINLINE uint64_t indexed_scan(const Model *m) {
    uint64_t sum = 0;
    for (size_t i = 0; i < m->count; ++i) sum += symbol_at(m, i);
    return sum;
}
static NOINLINE uint64_t random_scan(const Model *m, const size_t *queries, size_t n) {
    uint64_t sum = 0;
    for (size_t i = 0; i < n; ++i) sum += symbol_at(m, queries[i]);
    return sum;
}

static size_t encode(unsigned char *out, uint32_t cp) {
    if (cp < 128) { out[0] = (unsigned char)cp; return 1; }
    if (cp < 2048) { out[0] = (unsigned char)(0xc0 | (cp >> 6)); out[1] = (unsigned char)(0x80 | (cp & 63)); return 2; }
    if (cp < 65536) {
        out[0] = (unsigned char)(0xe0 | (cp >> 12)); out[1] = (unsigned char)(0x80 | ((cp >> 6) & 63)); out[2] = (unsigned char)(0x80 | (cp & 63)); return 3;
    }
    out[0] = (unsigned char)(0xf0 | (cp >> 18)); out[1] = (unsigned char)(0x80 | ((cp >> 12) & 63));
    out[2] = (unsigned char)(0x80 | ((cp >> 6) & 63)); out[3] = (unsigned char)(0x80 | (cp & 63)); return 4;
}
static NOINLINE unsigned char *export_copy(const Model *m) {
    unsigned char *out = model_alloc(m->bytes + 1);
    if (!out) return NULL;
    if (!m->width || (m->ascii && m->width == 1)) memcpy(out, m->data, m->bytes);
    else {
        size_t at = 0;
        for (size_t i = 0; i < m->count; ++i) at += encode(out + at, get_fixed(m, i));
        if (at != m->bytes) abort();
    }
    out[m->bytes] = 0;
    return out;
}

static uint64_t clock_ns(void) {
#if defined(_WIN32)
    LARGE_INTEGER now, frequency;
    QueryPerformanceCounter(&now); QueryPerformanceFrequency(&frequency);
    return (uint64_t)((double)now.QuadPart * 1e9 / (double)frequency.QuadPart);
#else
    struct timespec now; clock_gettime(CLOCK_MONOTONIC, &now);
    return (uint64_t)now.tv_sec * UINT64_C(1000000000) + (uint64_t)now.tv_nsec;
#endif
}

static int self_test(void) {
    const unsigned char valid[] = {0x41, 0xd0, 0xaf, 0xe4, 0xb8, 0xad, 0xf0, 0x9f, 0x98, 0x80, 0xcc, 0x81, 0};
    const uint32_t expected[] = {0x41, 0x42f, 0x4e2d, 0x1f600, 0x301, 0};
    const unsigned char invalid[][4] = {{0x80}, {0xc0,0x80}, {0xe0,0x80,0x80}, {0xed,0xa0,0x80}, {0xf4,0x90,0x80,0x80}, {0xf5,0x80,0x80,0x80}, {0xe2,0x82}, {0xc2,0x41}};
    const size_t lengths[] = {1,2,3,3,4,4,2,2};
    for (int mode = 0; mode < 5; ++mode) {
        Model m;
        if (!build(&m, valid, sizeof(valid), (Mode)mode) || m.count != 6) return 1;
        for (size_t i = 0; i < 6; ++i) if (symbol_at(&m, i) != expected[i]) return 2;
        if (scan(&m) != indexed_scan(&m) || symbol_at(&m, 99) != 0) return 3;
        unsigned char *copy = export_copy(&m);
        if (!copy || memcmp(copy, valid, sizeof(valid)) != 0) return 4;
        model_free(copy); destroy(&m);
        if (!build(&m, valid, 0, (Mode)mode) || scan(&m) != 0) return 5;
        destroy(&m);
        for (size_t i = 0; i < 8; ++i) if (build(&m, invalid[i], lengths[i], (Mode)mode)) return 6;
#ifdef MODEL_TEST_ALLOCATOR
        fail_after = 0;
        if (build(&m, valid, sizeof(valid), (Mode)mode) || live) return 7;
        if (mode == FULL_INDEX || mode == SPARSE64) {
            fail_after = 1;
            if (build(&m, valid, sizeof(valid), (Mode)mode) || live) return 8;
        }
        if (!build(&m, valid, sizeof(valid), (Mode)mode)) return 13;
        size_t before = live;
        fail_after = 0;
        if (export_copy(&m) || live != before || symbol_at(&m, 3) != expected[3]) return 14;
        destroy(&m);
#endif
    }
    /* Cover checkpoint boundaries and every representation width. */
    for (unsigned kind = 0; kind < 4; ++kind) {
        unsigned char input[600]; uint32_t cp = kind == 0 ? 65 : kind == 1 ? 233 : kind == 2 ? 0x4e2d : 0x10348;
        size_t bytes = 0;
        for (size_t i = 0; i < 130; ++i) bytes += encode(input + bytes, cp);
        for (int mode = 0; mode < 5; ++mode) {
            Model m; if (!build(&m, input, bytes, (Mode)mode)) return 9;
            for (size_t i = 0; i < 130; ++i) if (symbol_at(&m, i) != cp) return 10;
            unsigned char *copy = export_copy(&m);
            if (!copy || memcmp(copy, input, bytes) != 0) return 12;
            model_free(copy);
            destroy(&m);
        }
    }
    /* Scalar boundary values and deterministic mixed-width oracle. */
    const uint32_t boundaries[] = {0, 0x7f, 0x80, 0x7ff, 0x800, 0xd7ff, 0xe000, 0xffff, 0x10000, 0x10ffff};
    uint32_t oracle[257], seed = 0x12345678;
    unsigned char input[sizeof(oracle)];
    size_t bytes = 0;
    for (size_t i = 0; i < 257; ++i) {
        seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5;
        uint32_t cp = i < 10 ? boundaries[i] : seed % 0x110000;
        if (cp >= 0xd800 && cp <= 0xdfff) cp = 0x20;
        oracle[i] = cp; bytes += encode(input + bytes, cp);
    }
    for (int mode = 0; mode < 5; ++mode) {
        Model m;
        if (!build(&m, input, bytes, (Mode)mode) || m.count != 257) return 15;
        for (size_t i = 0; i < 257; ++i) if (symbol_at(&m, i) != oracle[i]) return 16;
        unsigned char *copy = export_copy(&m);
        if (!copy || memcmp(copy, input, bytes) != 0 || scan(&m) != indexed_scan(&m)) return 17;
        model_free(copy); destroy(&m);
    }
#ifdef MODEL_TEST_ALLOCATOR
    if (live) return 11;
#endif
    puts("ok"); return 0;
}

static int compare_u64(const void *a, const void *b) {
    uint64_t x = *(const uint64_t*)a, y = *(const uint64_t*)b;
    return (x > y) - (x < y);
}

static int run_benchmark(const unsigned char *input, size_t bytes, size_t count, Mode mode) {
    Model m;
    if (!build(&m, input, bytes, mode) || m.count != count) return 20;
    uint64_t expected = scan(&m);
    if (indexed_scan(&m) != expected) return 21;
    unsigned char *copy = export_copy(&m);
    if (!copy || memcmp(copy, input, bytes) != 0) return 22;
    model_free(copy);
    size_t queries[512]; uint32_t seed = 0x9e3779b9;
    for (size_t i = 0; i < 512; ++i) { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; queries[i] = seed % count; }
    uint64_t expected_random = random_scan(&m, queries, 512);
    size_t index_bytes = m.index_count * sizeof(uint32_t);
    printf("memory,%zu,%zu,%zu,%zu,%zu,%u,%u\n", m.data_capacity, index_bytes, sizeof(m), m.data_capacity + index_bytes + sizeof(m), m.data_capacity + index_bytes + sizeof(m) + bytes + 1, m.index ? 2u : 1u, m.width);
    const char *operations[] = {"create", "scan", "indexed_scan", "random", "utf8_copy", "io_pipeline", "random_pipeline"};
    for (unsigned operation = 0; operation < 7; ++operation) {
        /* Batch tiny operations to reduce timer-resolution noise. */
        size_t repetitions = operation == 1 ? 1048576 / count : operation == 2 ? 16384 / count : operation == 3 ? 32 : operation >= 5 ? 16 : count <= 512 ? 128 : 32;
        if (!repetitions) repetitions = 1;
        uint64_t samples[5];
        for (unsigned sample = 0; sample < 6; ++sample) {
            uint64_t start = clock_ns();
            for (size_t repeat = 0; repeat < repetitions; ++repeat) {
                BARRIER();
                uint64_t result = 0;
                if (operation == 0) {
                    Model created; if (!build(&created, input, bytes, mode)) return 23;
                    result = created.count; destroy(&created);
                } else if (operation == 1) result = scan(&m);
                else if (operation == 2) result = indexed_scan(&m);
                else if (operation == 3) result = random_scan(&m, queries, 512);
                else if (operation == 4) {
                    unsigned char *encoded = export_copy(&m); if (!encoded) return 24;
                    result = encoded[bytes / 2]; model_free(encoded);
                } else {
                    Model created; if (!build(&created, input, bytes, mode)) return 25;
                    result = operation == 5 ? scan(&created) : random_scan(&created, queries, 64);
                    unsigned char *encoded = export_copy(&created); if (!encoded) return 26;
                    result += encoded[bytes / 2]; model_free(encoded); destroy(&created);
                }
                if ((operation == 1 || operation == 2) && result != expected) return 27;
                if (operation == 3 && result != expected_random) return 28;
                sink ^= result;
            }
            uint64_t elapsed = clock_ns() - start;
            if (sample) samples[sample - 1] = elapsed;
        }
        qsort(samples, 5, sizeof(*samples), compare_u64);
        printf("%s,%" PRIu64 ",%" PRIu64 ",%" PRIu64 ",%zu\n", operations[operation], samples[2], samples[0], samples[4], repetitions);
    }
    destroy(&m);
    return 0;
}

int main(int argc, char **argv) {
    if (argc == 2 && strcmp(argv[1], "--self-test") == 0) return self_test();
    if (argc != 4) return 30;
    FILE *file = fopen(argv[1], "rb"); if (!file) return 31;
    if (fseek(file, 0, SEEK_END) != 0) return 32;
    long length = ftell(file); if (length < 0 || fseek(file, 0, SEEK_SET) != 0) return 33;
    unsigned char *input = malloc((size_t)length + 1); if (!input) return 34;
    if (fread(input, 1, (size_t)length, file) != (size_t)length) return 35;
    fclose(file); input[length] = 0;
    int selected = -1;
    for (int i = 0; i < 5; ++i) if (strcmp(argv[3], names[i]) == 0) selected = i;
    size_t count = (size_t)strtoull(argv[2], NULL, 10);
    if (selected < 0 || !count) return 36;
    int result = run_benchmark(input, (size_t)length, count, (Mode)selected);
    free(input); return result;
}
