// Only known allocation results enter the managed-pointer path. Literals and
// borrowed payloads must never be inspected for an allocation header.
pub(super) const RUNTIME: &str = r#"
typedef struct {
    const char *allocation;
    SkMemoryRegion *region;
    bool heap;
} SkTextOwner;

static SkTextOwner sk_text_owner(const char *value, bool managed) {
    SkAllocHeader *header = managed ? sk_header_from_ptr(value) : NULL;
    SkTextOwner owner = { managed ? value : NULL,
        header ? header->owner_region : sk_mem_current(), header && !header->owner_region };
    return owner;
}

static void sk_text_drop(SkTextOwner *owner) {
    if (owner->heap) sk_free_text((void*)owner->allocation);
    owner->allocation = NULL;
    owner->heap = false;
}

static int sk_text_assign(const char **binding, SkTextOwner *owner,
                          const char *source, bool take, bool literal) {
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
    sk_text_drop(owner);
    *binding = replacement;
    owner->allocation = managed ? replacement : NULL;
    owner->heap = managed && !owner->region;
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

"#;

pub(super) fn owner_key(name: &str) -> String {
    format!("\0skadi:textowner:{name}")
}
