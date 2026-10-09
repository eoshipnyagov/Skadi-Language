// Only known allocation results enter the managed-pointer path. Literals and
// borrowed payloads must never be inspected for an allocation header.
pub(super) const RUNTIME: &str = r#"
static const char *sk_text_dup_heap(const char *value) {
    const char *source = value ? value : "";
    size_t length = strlen(source);
    char *copy = (char*)sk_alloc_bytes_in(NULL, length + 1);
    if (!copy) sk_mem_panic("task argument snapshot allocation failed");
    memcpy(copy, source, length + 1);
    return copy;
}
typedef struct {
    const char *allocation;
    SkMemoryRegion *region;
    bool heap;
    size_t length;
} SkTextOwner;

typedef struct { const char *data; size_t length; } SkTextArgument;
static SkTextArgument sk_text_argument_sized(const char *value, size_t length) {
    return (SkTextArgument){value, value ? length : 0};
}
static SkTextArgument sk_text_argument_raw(const char *value) {
    return sk_text_argument_sized(value, value ? strlen(value) : 0);
}
static SkTextArgument sk_text_argument_binding(const char *const *binding, const SkTextOwner *owner) {
    return sk_text_argument_sized(*binding, owner->length);
}
static SkTextArgument sk_text_argument_guard(SkTextArgument value) {
    sk_temp_read_text(value.data);
    return value;
}
static char sk_text_argument_at(SkTextArgument value, int64_t index) {
    if (!value.data || index < 0 || (uint64_t)index >= value.length) return '\0';
    return value.data[(size_t)index];
}

static SkTextOwner sk_text_owner_sized(const char *value, bool managed, size_t length) {
    SkAllocHeader *header = managed ? sk_header_from_ptr(value) : NULL;
    SkTextOwner owner = { managed ? value : NULL,
        header ? header->owner_region : sk_mem_current(), header && !header->owner_region,
        length };
    return owner;
}

static SkTextOwner sk_text_owner(const char *value, bool managed) {
    return sk_text_owner_sized(value, managed, value ? strlen(value) : 0);
}

// Only exact-sized, NUL-free concat/join/slice results use capacity as length.
static SkTextOwner sk_text_owner_exact(const char *value) {
    if (!value) return sk_text_owner_sized(NULL, true, 0);
    SkAllocHeader *header = sk_header_from_ptr(value);
    return (SkTextOwner){value, header->owner_region, !header->owner_region, header->size - 1};
}

static void sk_text_drop(SkTextOwner *owner) {
    if (owner->heap) sk_free_text((void*)owner->allocation);
    owner->allocation = NULL;
    owner->heap = false;
}

static int sk_text_assign(const char **binding, SkTextOwner *owner,
                          const char *source, bool take, bool literal) {
    if (take) sk_temp_forget(source);
    SkTextOwner incoming = sk_text_owner(source, take);
    if (take && !source) return 1;
    if (sk_mem_failed(sk_mem_current())) {
        if (take) sk_text_drop(&incoming);
        return 1;
    }
    const char *replacement = source;
    size_t length = incoming.length;
    bool managed = !literal;
    if (managed && (!take || incoming.region != owner->region)) {
        const char *text = source ? source : "";
        char *copy = (char*)sk_alloc_bytes_in(owner->region, length + 1);
        if (copy) memcpy(copy, text, length + 1);
        replacement = copy;
        if (take) sk_text_drop(&incoming);
    }
    if (managed && !replacement) return 1;
    sk_text_drop(owner);
    *binding = replacement;
    owner->allocation = managed ? replacement : NULL;
    owner->heap = managed && !owner->region;
    owner->length = length;
    return 0;
}

static char *sk_text_copy_sized(const char *value, size_t length) {
    if (!value) length = 0;
    char *copy = sk_text_alloc(length);
    if (!copy) return NULL;
    if (length) memcpy(copy, value, length);
    copy[length] = '\0';
    return copy;
}
static const char *sk_text_return(const char *value, SkTextOwner *owner) {
    if (owner->allocation == value && value) return value;
    return sk_text_copy_sized(value, owner->length);
}
static char *sk_text_copy_binding(const char *const *binding, const SkTextOwner *owner) {
    return sk_text_copy_sized(*binding, owner->length);
}

static void sk_text_detach(SkTextOwner *owner) {
    owner->allocation = NULL;
    owner->heap = false;
}

static void sk_temp_text_drop(SkTempEntry *entry) { sk_free_text(entry->value); }
static const char *sk_temp_text(const char *value) {
    if (!value && !sk_mem_current()) sk_mem_panic("text allocation failed");
    SkAllocHeader *header = sk_header_from_ptr(value);
    if (header && !header->owner_region) sk_temp_add((void*)value, NULL, sk_temp_text_drop);
    return value;
}
static const char *sk_temp_keep_text(const char *value) { sk_temp_forget(value); return value; }
static int64_t sk_text_length(const char *value) { return value ? (int64_t)strlen(value) : 0; }
static bool sk_text_contains(const char *value, const char *needle) { return value && needle && strstr(value, needle) != NULL; }
static char sk_text_binding_at(const char *const *binding, const SkTextOwner *owner, int64_t index) {
    if (!*binding || index < 0 || (uint64_t)index >= owner->length) return '\0';
    return (*binding)[(size_t)index];
}

"#;

pub(super) fn owner_key(name: &str) -> String {
    format!("\0skadi:textowner:{name}")
}
