/* Memory-backed carrier plumbing. Public Text lowering is migrated separately.
   Region identity belongs to bindings/containers, including empty values. */
typedef struct {
    SkUnicodeText value;
    SkMemoryRegion *region;
    bool borrowed;
} SkUnicodeTextBinding;

typedef struct {
    SkUtf8View view;
    const SkUnicodeTextBlock *block;
} SkUnicodeTextArgument;

static void *sk_unicode_memory_allocate(void *context, size_t bytes) {
    SkMemoryRegion *region = context;
    /* The region grow path also needs alignment headroom, beyond its header. */
    if (bytes > SIZE_MAX - sizeof(SkAllocHeader) - sizeof(SkMemoryAlignment)) {
        if (region) region->failed = true;
        return NULL;
    }
    void *allocation = sk_alloc_bytes_in(region, bytes);
    if (!allocation && region) region->failed = true;
    return allocation;
}
static void sk_unicode_memory_release(void *context, void *allocation) {
    /* Never inspect a region block during cleanup: clear may have reclaimed it. */
    if (!context) sk_free_text(allocation);
}
static SkUnicodeAllocator sk_unicode_memory_allocator(SkMemoryRegion *region) {
    return (SkUnicodeAllocator){region, sk_unicode_memory_allocate, sk_unicode_memory_release};
}
static size_t sk_unicode_profile_limit(size_t requested) {
    uint64_t maximum = sizeof(SkInt) == 8 ? INT64_MAX : sizeof(SkInt) == 4 ? INT32_MAX :
        sizeof(SkInt) == 2 ? INT16_MAX : INT8_MAX;
    return (uint64_t)requested > maximum ? (size_t)maximum : requested;
}
static SkUnicodeTextBinding sk_unicode_binding_empty(SkMemoryRegion *region) {
    return (SkUnicodeTextBinding){{NULL}, region, false};
}
static void sk_unicode_value_release(SkUnicodeText *value, SkMemoryRegion *region) {
    const SkUnicodeTextBlock *block = value->block;
    value->block = NULL;
    if (block && !region) block->allocator.release(block->allocator.context, (void*)block);
}
static void sk_unicode_binding_drop(SkUnicodeTextBinding *binding) {
    if (!binding->borrowed) sk_unicode_value_release(&binding->value, binding->region);
    binding->value.block = NULL;
    binding->borrowed = false;
}
static void sk_unicode_binding_commit(SkUnicodeTextBinding *target, SkUnicodeText fresh) {
    sk_unicode_binding_drop(target);
    target->value = fresh;
}
static SkUnicodeTextArgument sk_unicode_argument(SkUnicodeText value) {
    return (SkUnicodeTextArgument){sk_unicode_text_view(value), value.block};
}
static SkUnicodeTextArgument sk_unicode_argument_guard(SkUnicodeTextArgument value) {
    SkUnicodeTextSlot *slot = sk_unicode_slot_owner((SkUnicodeText){value.block});
    if (slot && sk_temp_current && sk_unicode_slot_retain(slot))
        sk_temp_add(slot, NULL, sk_unicode_slot_reader_drop);
    else if (value.block) sk_temp_read_text((const char*)value.block);
    return value;
}
/* A value parameter borrows the caller's immutable guarded snapshot until rebound.
   Rebinding owns its replacement; returning a borrowed parameter must clone. */
static SkUnicodeTextBinding sk_unicode_binding_parameter(SkUnicodeTextArgument argument,
                                                        SkMemoryRegion *region) {
    return (SkUnicodeTextBinding){{argument.block}, region, true};
}
static bool sk_unicode_binding_assign_utf8(SkUnicodeTextBinding *target,
                                           const unsigned char *data, size_t length,
                                           size_t limit, SkUnicodeTextError *error) {
    if (sk_mem_failed(target->region))
        return sk_unicode_text_error(error, SK_UNICODE_TEXT_NO_MEMORY, 0);
    SkUnicodeText fresh = {0};
    if (!sk_unicode_text_assign_utf8(&fresh, data, length, sk_unicode_profile_limit(limit),
                                   sk_unicode_memory_allocator(target->region), error)) return false;
    sk_unicode_binding_commit(target, fresh);
    return true;
}
static bool sk_unicode_binding_copy(SkUnicodeTextBinding *target, SkUnicodeText source,
                                    SkUnicodeTextError *error) {
    if (sk_mem_failed(target->region))
        return sk_unicode_text_error(error, SK_UNICODE_TEXT_NO_MEMORY, 0);
    if (!target->borrowed && target->value.block == source.block) {
        if (error) *error = (SkUnicodeTextError){0};
        return true;
    }
    SkUnicodeText fresh = {0};
    if (!sk_unicode_text_clone(&fresh, &source, sk_unicode_memory_allocator(target->region), error)) return false;
    sk_unicode_binding_commit(target, fresh);
    return true;
}
/* Adoption is allowed only between equal allocator bindings, even when empty.
   Cross-region transfer clones first and consumes the source only after success. */
static bool sk_unicode_binding_take(SkUnicodeTextBinding *target, SkUnicodeTextBinding *source,
                                    SkUnicodeTextError *error) {
    if (sk_mem_failed(target->region))
        return sk_unicode_text_error(error, SK_UNICODE_TEXT_NO_MEMORY, 0);
    if (target == source) { if (error) *error = (SkUnicodeTextError){0}; return true; }
    if (!source->borrowed && target->region == source->region) {
        SkUnicodeText fresh = source->value;
        source->value.block = NULL;
        sk_unicode_binding_commit(target, fresh);
        if (error) *error = (SkUnicodeTextError){0};
        return true;
    }
    if (!sk_unicode_binding_copy(target, source->value, error)) return false;
    sk_unicode_binding_drop(source);
    return true;
}

typedef struct {
    SkUnicodeText *data;
    size_t length, capacity;
    SkMemoryRegion *region;
} SkUnicodeTextList;

static SkUnicodeTextList sk_unicode_list_empty(SkMemoryRegion *region) {
    return (SkUnicodeTextList){NULL, 0, 0, region};
}
static void sk_unicode_list_drop(SkUnicodeTextList *list) {
    if (!list->region) {
        for (size_t i = 0; i < list->length; ++i) sk_unicode_value_release(&list->data[i], NULL);
        sk_unicode_memory_release(NULL, list->data);
    }
    /* This branch also works after clearing or destroying a region's backing. */
    list->data = NULL; list->length = 0; list->capacity = 0;
}
static bool sk_unicode_list_reserve(SkUnicodeTextList *list, size_t wanted, SkUnicodeTextError *error) {
    if (sk_mem_failed(list->region)) return sk_unicode_text_error(error, SK_UNICODE_TEXT_NO_MEMORY, 0);
    if (wanted <= list->capacity) return true;
    if (wanted > SIZE_MAX / sizeof(*list->data))
        return sk_unicode_text_error(error, SK_UNICODE_TEXT_SIZE_OVERFLOW, 0);
    size_t maximum = SIZE_MAX / sizeof(*list->data);
    size_t capacity = list->capacity ? list->capacity : 4;
    while (capacity < wanted) {
        if (capacity > maximum / 2) { capacity = wanted; break; }
        capacity *= 2;
    }
    if (capacity > maximum) capacity = wanted;
    SkUnicodeText *data = sk_unicode_memory_allocate(list->region, capacity * sizeof(*data));
    if (!data) return sk_unicode_text_error(error, SK_UNICODE_TEXT_NO_MEMORY, 0);
    if (list->length) memcpy(data, list->data, list->length * sizeof(*data));
    sk_unicode_memory_release(list->region, list->data);
    list->data = data; list->capacity = capacity;
    return true;
}
static bool sk_unicode_list_push(SkUnicodeTextList *list, SkUnicodeText value, SkUnicodeTextError *error) {
    if (list->length == SIZE_MAX) return sk_unicode_text_error(error, SK_UNICODE_TEXT_SIZE_OVERFLOW, 0);
    if (list->length >= sk_unicode_profile_limit(SIZE_MAX))
        return sk_unicode_text_error(error, SK_UNICODE_TEXT_LENGTH_LIMIT, 0);
    SkUnicodeText fresh = {0};
    if (!sk_unicode_list_store(list->region, value, &fresh, error)) return false;
    if (!sk_unicode_list_reserve(list, list->length + 1, error)) {
        sk_unicode_value_release(&fresh, list->region);
        return false;
    }
    list->data[list->length++] = fresh;
    if (error) *error = (SkUnicodeTextError){0};
    return true;
}
static bool sk_unicode_list_set(SkUnicodeTextList *list, size_t index,
                                SkUnicodeText source, SkUnicodeTextError *error) {
    if (sk_mem_failed(list->region)) return sk_unicode_text_error(error, SK_UNICODE_TEXT_NO_MEMORY, 0);
    if (index >= list->length) return sk_unicode_text_error(error, SK_UNICODE_TEXT_BOUNDS, 0);
    if (list->data[index].block == source.block) {
        if (error) *error = (SkUnicodeTextError){0};
        return true;
    }
    SkUnicodeText fresh = {0};
    if (!sk_unicode_list_store(list->region, source, &fresh, error)) return false;
    sk_unicode_value_release(&list->data[index], list->region);
    list->data[index] = fresh;
    return true;
}
static bool sk_unicode_list_pop(SkUnicodeTextList *list, SkUnicodeTextBinding *out,
                                SkUnicodeTextError *error) {
    if (!list->length) return sk_unicode_text_error(error, SK_UNICODE_TEXT_BOUNDS, 0);
    SkUnicodeTextBinding slot = {list->data[list->length - 1], list->region, false};
    if (!sk_unicode_binding_take(out, &slot, error)) return false;
    list->data[--list->length].block = NULL;
    return true;
}
static bool sk_unicode_list_copy(SkUnicodeTextList *target, const SkUnicodeTextList *source,
                                 SkUnicodeTextError *error) {
    if (sk_mem_failed(target->region)) return sk_unicode_text_error(error, SK_UNICODE_TEXT_NO_MEMORY, 0);
    if (target == source) { if (error) *error = (SkUnicodeTextError){0}; return true; }
    SkUnicodeTextList fresh = sk_unicode_list_empty(target->region);
    if (!sk_unicode_list_reserve(&fresh, source->length, error)) return false;
    for (size_t i = 0; i < source->length; ++i) {
        if (!sk_unicode_list_push(&fresh, source->data[i], error)) {
            sk_unicode_list_drop(&fresh);
            return false;
        }
    }
    sk_unicode_list_drop(target);
    *target = fresh;
    if (error) *error = (SkUnicodeTextError){0};
    return true;
}
/* Transfer storage in the same region; cross-region transfer copies transactionally. */
static bool sk_unicode_list_take(SkUnicodeTextList *target, SkUnicodeTextList *source,
                                 SkUnicodeTextError *error) {
    if (sk_mem_failed(target->region)) return sk_unicode_text_error(error, SK_UNICODE_TEXT_NO_MEMORY, 0);
    if (target == source) { if (error) *error = (SkUnicodeTextError){0}; return true; }
    if (target->region == source->region) {
        sk_unicode_list_drop(target);
        *target = *source;
        *source = sk_unicode_list_empty(source->region);
        if (error) *error = (SkUnicodeTextError){0};
        return true;
    }
    if (!sk_unicode_list_copy(target, source, error)) return false;
    sk_unicode_list_drop(source);
    return true;
}
/* Task captures/results and Channel messages own independent heap snapshots.
   Callers hold a read guard while taking the snapshot, before publishing it. */
static bool sk_unicode_payload_copy(SkUnicodeText source, SkUnicodeText *out, SkUnicodeTextError *error) {
    return sk_unicode_text_clone(out, &source, sk_unicode_memory_allocator(NULL), error);
}
static void sk_unicode_payload_drop(void *opaque) {
    sk_unicode_value_release((SkUnicodeText*)opaque, NULL);
}
