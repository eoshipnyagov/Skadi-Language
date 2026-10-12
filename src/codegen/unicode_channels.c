/* Source handles use the existing synchronization runtime, not a second queue. */
static SkChannel *sk_unicode_channel_empty(SkMemoryRegion *unused) { (void)unused; return NULL; }
static void sk_unicode_channel_drop(SkChannel **channel) {
    SkChannel *owned = *channel; *channel = NULL;
    if (owned) sk_channel_close(owned);
    sk_channel_destroy(owned);
}
static bool sk_unicode_channel_take(SkChannel **target, SkChannel **source, SkUnicodeTextError *error) {
    (void)error;
    if (target == source) return true;
    sk_unicode_channel_drop(target); *target = *source; *source = NULL; return true;
}
/* Construction remains fatal at the source level, but the lowerer can unwind
   existing owners before reporting a native allocation/setup failure. */
static SkChannel *sk_unicode_channel_create_typed(int64_t capacity, size_t element_size, void (*drop_value)(void*), int *code) {
    *code = 312;
    if (capacity <= 0 || !element_size || (uint64_t)capacity > SIZE_MAX/element_size) return NULL;
    *code = 311;
    SkChannel *channel = calloc(1,sizeof(*channel));
    if (!channel) return NULL;
    channel->buffer = calloc((size_t)capacity,element_size);
    if (!channel->buffer) { free(channel); return NULL; }
    channel->capacity = (size_t)capacity; channel->element_size = element_size;
    channel->references = 1;
    channel->drop_value = drop_value;
    *code = 313;
#ifdef _WIN32
    if (!InitializeCriticalSectionAndSpinCount(&channel->lock,0)) { free(channel->buffer); free(channel); return NULL; }
    InitializeConditionVariable(&channel->not_empty); InitializeConditionVariable(&channel->not_full);
#else
    if (pthread_mutex_init(&channel->lock,NULL)) { free(channel->buffer); free(channel); return NULL; }
    if (pthread_cond_init(&channel->not_empty,NULL)) { pthread_mutex_destroy(&channel->lock); free(channel->buffer); free(channel); return NULL; }
    if (pthread_cond_init(&channel->not_full,NULL)) { pthread_cond_destroy(&channel->not_empty); pthread_mutex_destroy(&channel->lock); free(channel->buffer); free(channel); return NULL; }
#endif
    *code = 0; return channel;
}
static SkChannel *sk_unicode_channel_create(int64_t capacity, int *code) {
    return sk_unicode_channel_create_typed(capacity,sizeof(SkUnicodeText),sk_unicode_payload_drop,code);
}
