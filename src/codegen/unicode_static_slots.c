/* One static allocation site cannot overwrite an outstanding owner or lease. */
typedef struct {
    portMUX_TYPE lock;
    bool in_use;
} SkUnicodeStaticSlot;
#define SK_UNICODE_STATIC_SLOT_INITIALIZER {portMUX_INITIALIZER_UNLOCKED, false}

static bool sk_unicode_static_slot_acquire(SkUnicodeStaticSlot *slot) {
    taskENTER_CRITICAL(&slot->lock);
    bool available = !slot->in_use;
    if (available) slot->in_use = true;
    taskEXIT_CRITICAL(&slot->lock);
    return available;
}
static void sk_unicode_static_slot_release(SkUnicodeStaticSlot *slot) {
    taskENTER_CRITICAL(&slot->lock);
    slot->in_use = false;
    taskEXIT_CRITICAL(&slot->lock);
}
