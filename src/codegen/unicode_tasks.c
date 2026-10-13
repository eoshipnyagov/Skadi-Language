/* Stable heap address: native task launch retains a pointer to this header. */
typedef struct SkUnicodeTask {
    SkTask native;
    void (*release)(struct SkUnicodeTask *);
    void *result;
    bool success;
    bool owns_storage;
#if SKADI_STATIC_RUNTIME
    SkUnicodeStaticSlot *slot;
#endif
    SkUnicodeFailure failure;
} SkUnicodeTask;
static SkUnicodeTask *sk_unicode_task_empty(SkMemoryRegion *unused) { (void)unused; return NULL; }
static SkUnicodeTask *sk_unicode_task_allocate(size_t bytes, void (*release)(SkUnicodeTask*)) {
    SkUnicodeTask *task = calloc(1,bytes);
    if (task) task->release = release;
    if (task) task->owns_storage = true;
    return task;
}
#if SKADI_STATIC_RUNTIME
static SkUnicodeTask *sk_unicode_task_allocate_static(SkUnicodeStaticSlot *slot, void *storage, size_t bytes, void (*release)(SkUnicodeTask*)) {
    if (!sk_unicode_static_slot_acquire(slot)) return NULL;
    memset(storage, 0, bytes);
    SkUnicodeTask *task = storage;
    task->release = release;
    task->slot = slot;
    return task;
}
#endif
static void sk_unicode_task_release_storage(SkUnicodeTask *task) {
    if (task->owns_storage) free(task);
#if SKADI_STATIC_RUNTIME
    else sk_unicode_static_slot_release(task->slot);
#endif
}
static void sk_unicode_task_drop(SkUnicodeTask **owner) {
    SkUnicodeTask *task = *owner; *owner = NULL;
    if (!task) return;
    if (task->native.started && !task->native.joined) {
        sk_task_request_stop(&task->native);
        sk_task_join(&task->native);
    }
    task->release(task);
}
static bool sk_unicode_task_take(SkUnicodeTask **target, SkUnicodeTask **source, SkUnicodeTextError *error) {
    (void)error;
    if (target == source) return true;
    sk_unicode_task_drop(target); *target = *source; *source = NULL; return true;
}
static bool sk_unicode_task_join(SkUnicodeTask *task, int64_t timeout, bool timed) {
    if (!task || !task->native.started || task->native.joined)
        sk_task_panic("SC-RT-303","invalid task state at wait");
    if (timed) return sk_task_join_for(&task->native,timeout);
    sk_task_join(&task->native); return true;
}
