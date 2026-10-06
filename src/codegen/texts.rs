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

static SkTextOwner sk_text_owner(const char *value, bool managed) {
    SkAllocHeader *header = managed ? sk_header_from_ptr(value) : NULL;
    SkTextOwner owner = { managed ? value : NULL,
        header ? header->owner_region : sk_mem_current(), header && !header->owner_region,
        value ? strlen(value) : 0 };
    return owner;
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
    bool managed = !literal;
    if (managed && (!take || incoming.region != owner->region)) {
        const char *text = source ? source : "";
        size_t length = strlen(text);
        char *copy = (char*)sk_alloc_bytes_in(owner->region, length + 1);
        if (copy) memcpy(copy, text, length + 1);
        replacement = copy;
        if (take) sk_text_drop(&incoming);
    }
    if (managed && !replacement) return 1;
    size_t length = replacement ? strlen(replacement) : 0;
    sk_text_drop(owner);
    *binding = replacement;
    owner->allocation = managed ? replacement : NULL;
    owner->heap = managed && !owner->region;
    owner->length = length;
    return 0;
}

static const char *sk_text_return(const char *value, SkTextOwner *owner) {
    if (owner->allocation == value && value) {
        return value;
    }
    return sk_text_dup(value);
}

static void sk_text_detach(SkTextOwner *owner) {
    owner->allocation = NULL;
    owner->heap = false;
}

static void sk_temp_text_drop(SkTempEntry *entry) { sk_free_text(entry->value); }
static const char *sk_temp_text(const char *value) {
    if (!value && !sk_mem_current()) sk_mem_panic("text allocation failed");
    if (value && sk_text_owner(value, true).heap) sk_temp_add((void*)value, NULL, sk_temp_text_drop);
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
