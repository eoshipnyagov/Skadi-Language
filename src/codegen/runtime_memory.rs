//! Shared allocation, placement and read-guard runtime.

pub(super) fn emit_thread_local_support(out: &mut String) {
    out.push_str("#if defined(_MSC_VER)\n");
    out.push_str("#define SK_THREAD_LOCAL __declspec(thread)\n");
    out.push_str("#else\n");
    out.push_str("#define SK_THREAD_LOCAL _Thread_local\n");
    out.push_str("#endif\n\n");
}

pub(super) fn emit_memory_runtime(out: &mut String) {
    emit_memory_runtime_impl(out, true);
}

pub(super) fn emit_unicode_memory_runtime(out: &mut String) {
    emit_memory_runtime_impl(out, false);
}

fn emit_memory_runtime_impl(out: &mut String, byte_text: bool) {
    out.push_str(
        r#"typedef union {
    long double long_double_value;
    void *pointer_value;
    int64_t integer_value;
} SkMemoryAlignment;

typedef struct SkMemoryChunk {
    unsigned char *buffer;
    size_t capacity;
    size_t offset;
    bool owns_buffer;
    struct SkMemoryChunk *next;
} SkMemoryChunk;

typedef struct SkMemoryRegion {
    SkMemoryChunk first;
    SkMemoryChunk *current;
    bool failed;
    bool allow_grow;
    bool allow_drop;
} SkMemoryRegion;

typedef struct SkAllocHeader {
    uint32_t magic;
    SkMemoryRegion *owner_region;
    size_t size;
    SkMemoryAlignment alignment;
} SkAllocHeader;

#define SK_ALLOC_MAGIC 0x534B4144u

static SK_THREAD_LOCAL SkMemoryRegion *sk_active_region = NULL;

static size_t sk_mem_align_up(size_t value, size_t alignment) {
    size_t rem = value % alignment;
    return rem == 0 ? value : (value + (alignment - rem));
}

static SkAllocHeader* sk_header_from_ptr(const void *ptr) {
    if (!ptr) return NULL;
    SkAllocHeader *header = ((SkAllocHeader*)ptr) - 1;
    if (header->magic != SK_ALLOC_MAGIC) return NULL;
    return header;
}

static SkMemoryRegion* sk_mem_set_active(SkMemoryRegion *region) {
    SkMemoryRegion *previous = sk_active_region;
    sk_active_region = region;
    return previous;
}

static SkMemoryRegion* sk_mem_current(void) {
    return sk_active_region;
}

static void sk_mem_clear_failure(SkMemoryRegion *region) {
    if (region) region->failed = false;
}

static bool sk_mem_failed(SkMemoryRegion *region) {
    return region && region->failed;
}

static void sk_mem_panic(const char *message) {
    fprintf(stderr, "Skadi memory runtime error: %s\n", message ? message : "unknown");
    exit(1);
}

static bool sk_mem_region_init_external(
    SkMemoryRegion *region,
    unsigned char *buffer,
    size_t capacity,
    bool owns_buffer,
    bool allow_grow,
    bool allow_drop
) {
    if (!region || !buffer || capacity == 0) return false;
    memset(region, 0, sizeof(*region));
    region->first.buffer = buffer;
    region->first.capacity = capacity;
    region->first.owns_buffer = owns_buffer;
    region->current = &region->first;
    region->allow_grow = allow_grow;
    region->allow_drop = allow_drop;
    return true;
}

static bool sk_mem_region_init(
    SkMemoryRegion *region,
    size_t capacity,
    bool allow_grow,
    bool allow_drop
) {
    if (!region || capacity == 0) return false;
    unsigned char *buffer = (unsigned char*)malloc(capacity);
    if (!buffer) return false;
    return sk_mem_region_init_external(
        region, buffer, capacity, true, allow_grow, allow_drop
    );
}

static void sk_mem_region_release_growth(SkMemoryRegion *region) {
    if (!region) return;
    SkMemoryChunk *chunk = region->first.next;
    while (chunk) {
        SkMemoryChunk *next = chunk->next;
        if (chunk->owns_buffer) free(chunk->buffer);
        free(chunk);
        chunk = next;
    }
    region->first.next = NULL;
    region->current = &region->first;
}

static void sk_mem_region_clear(SkMemoryRegion *region) {
    if (!region) return;
    sk_mem_region_release_growth(region);
    region->first.offset = 0;
    region->failed = false;
}

static void sk_mem_region_destroy(SkMemoryRegion *region) {
    if (!region) return;
    if (sk_active_region == region) sk_active_region = NULL;
    sk_mem_region_release_growth(region);
    if (region->first.owns_buffer) free(region->first.buffer);
    memset(region, 0, sizeof(*region));
}

static SkMemoryChunk* sk_mem_grow(SkMemoryRegion *region, size_t minimum) {
    if (!region || !region->allow_grow) return NULL;
    size_t capacity = region->first.capacity;
    if (capacity < minimum) capacity = minimum;
    while (capacity < minimum || capacity < region->current->capacity * 2) {
        if (capacity > SIZE_MAX / 2) {
            capacity = minimum;
            break;
        }
        capacity *= 2;
    }
    SkMemoryChunk *chunk = (SkMemoryChunk*)calloc(1, sizeof(*chunk));
    if (!chunk) return NULL;
    chunk->buffer = (unsigned char*)malloc(capacity);
    if (!chunk->buffer) {
        free(chunk);
        return NULL;
    }
    chunk->capacity = capacity;
    chunk->owns_buffer = true;
    region->current->next = chunk;
    region->current = chunk;
    return chunk;
}

static void* sk_alloc_bytes_in(SkMemoryRegion *region, size_t size) {
    if (size > SIZE_MAX - sizeof(SkAllocHeader)) return NULL;
    size_t total = sizeof(SkAllocHeader) + size;
    if (region) {
        SkMemoryChunk *chunk = region->current;
        size_t start = sk_mem_align_up(chunk->offset, sizeof(SkMemoryAlignment));
        if (!chunk->buffer || start > chunk->capacity || total > chunk->capacity - start) {
            chunk = sk_mem_grow(region, total + sizeof(SkMemoryAlignment));
            if (!chunk) {
                region->failed = true;
                return NULL;
            }
            start = 0;
        }
        SkAllocHeader *header = (SkAllocHeader*)(chunk->buffer + start);
        header->magic = SK_ALLOC_MAGIC;
        header->owner_region = region;
        header->size = size;
        chunk->offset = start + total;
        return (void*)(header + 1);
    }
    SkAllocHeader *header = (SkAllocHeader*)malloc(total);
    if (!header) return NULL;
    header->magic = SK_ALLOC_MAGIC;
    header->owner_region = NULL;
    header->size = size;
    return (void*)(header + 1);
}

static bool sk_mem_region_init_child(
    SkMemoryRegion *child,
    SkMemoryRegion *parent,
    size_t capacity,
    bool allow_drop
) {
    if (!child || !parent || capacity == 0) return false;
    unsigned char *buffer = (unsigned char*)sk_alloc_bytes_in(parent, capacity);
    if (!buffer) return false;
    return sk_mem_region_init_external(
        child, buffer, capacity, false, false, allow_drop
    );
}

static void* sk_alloc_bytes(size_t size) {
    return sk_alloc_bytes_in(sk_mem_current(), size);
}

"#,
    );
    if byte_text {
        out.push_str(
            r#"static char* sk_text_alloc(size_t size) {
    return (char*)sk_alloc_bytes(size + 1);
}

static char* sk_text_dup(const char *s) {
    const char *src = s ? s : "";
    size_t n = strlen(src);
    char *out = sk_text_alloc(n);
    if (!out) return NULL;
    memcpy(out, src, n);
    out[n] = '\0';
    return out;
}

"#,
        );
    }
    out.push_str(
        r#"static void sk_free_text(void *ptr) {
    sk_temp_forget(ptr);
    SkAllocHeader *header = sk_header_from_ptr(ptr);
    if (!header) return;
    if (!header->owner_region && sk_temp_defer_text(ptr, header->size)) return;
    if (header->owner_region) return;
    free(header);
}

"#,
    );
    if byte_text {
        out.push_str(
            r#"static bool sk_text_equal(const char *left, const char *right) {
    if (left == right) return true;
    if (!left || !right) return false;
    return strcmp(left, right) == 0;
}

"#,
        );
        out.push_str(super::texts::RUNTIME);
    }
}
