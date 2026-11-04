/* Only immutable heap List payloads are shared. Ordinary Text clone still copies.
   A slot and each scoped reader hold one reference; regions need no refcounts. */
#if SK_UNICODE_SHARED_THREADS
#include <stdatomic.h>
typedef _Atomic size_t SkUnicodeReferences;
#else
typedef size_t SkUnicodeReferences;
#endif

typedef struct {
    SkUnicodeReferences references;
    SkUnicodeTextBlock block;
} SkUnicodeTextSlot;

static void *sk_unicode_memory_allocate(void *context, size_t bytes);
static void sk_unicode_memory_release(void *context, void *allocation);

static void sk_unicode_slot_init(SkUnicodeTextSlot *slot) {
#if SK_UNICODE_SHARED_THREADS
    atomic_init(&slot->references, 1);
#else
    slot->references = 1;
#endif
}
static bool sk_unicode_slot_retain(SkUnicodeTextSlot *slot) {
#if SK_UNICODE_SHARED_THREADS
    size_t count = atomic_load_explicit(&slot->references, memory_order_relaxed);
    while (count && count != SIZE_MAX) {
        if (atomic_compare_exchange_weak_explicit(&slot->references, &count, count + 1,
                                                 memory_order_relaxed, memory_order_relaxed)) return true;
    }
    return false;
#else
    if (!slot->references || slot->references == SIZE_MAX) return false;
    ++slot->references;
    return true;
#endif
}
static void sk_unicode_slot_release(void *context, void *allocation) {
    (void)allocation;
    SkUnicodeTextSlot *slot = context;
#if SK_UNICODE_SHARED_THREADS
    bool last = atomic_fetch_sub_explicit(&slot->references, 1, memory_order_acq_rel) == 1;
#else
    bool last = --slot->references == 0;
#endif
    if (last) sk_unicode_memory_release(NULL, slot);
}
static SkUnicodeTextSlot *sk_unicode_slot_owner(SkUnicodeText value) {
    if (!value.block || value.block->allocator.release != sk_unicode_slot_release) return NULL;
    return value.block->allocator.context;
}
static void sk_unicode_slot_reader_drop(SkTempEntry *entry) {
    SkUnicodeTextSlot *slot = entry->value;
    entry->drop = NULL;
    sk_unicode_slot_release(slot, &slot->block);
}
static SkUnicodeTextSlot *sk_unicode_slot_allocate(size_t block_size, SkUnicodeTextError *error) {
    if (block_size > SIZE_MAX - offsetof(SkUnicodeTextSlot, block)) {
        sk_unicode_text_error(error, SK_UNICODE_TEXT_SIZE_OVERFLOW, 0);
        return NULL;
    }
    SkUnicodeTextSlot *slot = sk_unicode_memory_allocate(NULL, offsetof(SkUnicodeTextSlot, block) + block_size);
    if (!slot) {
        sk_unicode_text_error(error, SK_UNICODE_TEXT_NO_MEMORY, 0);
        return NULL;
    }
    sk_unicode_slot_init(slot);
    slot->block.allocator = (SkUnicodeAllocator){slot, NULL, sk_unicode_slot_release};
    return slot;
}
static bool sk_unicode_list_store(SkMemoryRegion *region, SkUnicodeText source,
                                  SkUnicodeText *out, SkUnicodeTextError *error) {
    if (sk_mem_failed(region)) return sk_unicode_text_error(error, SK_UNICODE_TEXT_NO_MEMORY, 0);
    if (!source.block) {
        *out = (SkUnicodeText){0};
        if (error) *error = (SkUnicodeTextError){0};
        return true;
    }
    SkUnicodeAllocator owner = source.block->allocator;
    if (region && owner.context == region && owner.allocate == sk_unicode_memory_allocate &&
        owner.release == sk_unicode_memory_release) {
        *out = source;
        if (error) *error = (SkUnicodeTextError){0};
        return true;
    }
    if (!region) {
        SkUnicodeTextSlot *shared = sk_unicode_slot_owner(source);
        /* A zero-ref block may still be held by a legacy raw read guard. Clone it
           instead of reviving a block whose deferred free is already scheduled. */
        if (shared && sk_unicode_slot_retain(shared)) {
            *out = source;
            if (error) *error = (SkUnicodeTextError){0};
            return true;
        }
    }
    size_t size;
    if (!sk_unicode_text_size(source.block->info, &size, error)) return false;
    if (region) {
        SkUnicodeText fresh = {0};
        SkUnicodeAllocator allocator = {region, sk_unicode_memory_allocate, sk_unicode_memory_release};
        if (!sk_unicode_text_clone(&fresh, &source, allocator, error)) return false;
        *out = fresh;
        return true;
    }
    SkUnicodeTextSlot *slot = sk_unicode_slot_allocate(size, error);
    if (!slot) return false;
    slot->block.info = source.block->info;
    memcpy(&slot->block + 1, source.block + 1, size - sizeof(SkUnicodeTextBlock));
    *out = (SkUnicodeText){&slot->block};
    if (error) *error = (SkUnicodeTextError){0};
    return true;
}
