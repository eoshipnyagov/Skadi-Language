static SkChannel *sk_unicode_channel_empty(SkMemoryRegion *unused) { (void)unused; return NULL; }
static void sk_unicode_channel_drop(SkChannel **channel) {
    SkChannel *owned=*channel; *channel=NULL;
    if(owned) { sk_channel_close(owned); sk_channel_destroy(owned); }
}
static bool sk_unicode_channel_take(SkChannel **target,SkChannel **source,SkUnicodeTextError *error) {
    (void)error; if(target==source) return true;
    sk_unicode_channel_drop(target); *target=*source; *source=NULL; return true;
}
static SkChannel *sk_unicode_channel_create_typed(int64_t capacity,size_t element_size,void (*drop_value)(void*),int *code) {
    *code=312;
    if(capacity<=0 || !element_size || (uint64_t)capacity>SIZE_MAX/element_size) return NULL;
    *code=311;
    SkChannel *channel=calloc(1,sizeof(*channel));
    if(!channel) return NULL;
    channel->capacity=(size_t)capacity; channel->element_size=element_size;
    channel->lock=(portMUX_TYPE)portMUX_INITIALIZER_UNLOCKED;
    channel->owns_storage=true; channel->references=1; channel->drop_value=drop_value;
    channel->queue=xQueueCreate((UBaseType_t)capacity,(UBaseType_t)element_size);
    if(!channel->queue) {free(channel); return NULL;}
    *code=0; return channel;
}
static SkChannel *sk_unicode_channel_create(int64_t capacity,int *code) {
    return sk_unicode_channel_create_typed(capacity,sizeof(SkUnicodeText),sk_unicode_payload_drop,code);
}
static SkChannel *sk_unicode_channel_create_static_typed(SkUnicodeStaticSlot *slot,SkChannel *channel,StaticQueue_t *queue_storage,uint8_t *items,int64_t capacity,size_t element_size,void(*drop_value)(void*),int *code) {
    *code=312;
    if(!channel || !queue_storage || !items || capacity<=0 || !element_size || (uint64_t)capacity>SIZE_MAX/element_size) return NULL;
    *code=311;
    if(!sk_unicode_static_slot_acquire(slot)) return NULL;
    memset(channel,0,sizeof(*channel)); channel->capacity=(size_t)capacity; channel->element_size=element_size;
    channel->lock=(portMUX_TYPE)portMUX_INITIALIZER_UNLOCKED;
    channel->references=1; channel->drop_value=drop_value; channel->slot=slot;
    channel->queue=xQueueCreateStatic((UBaseType_t)capacity,(UBaseType_t)element_size,items,queue_storage);
    if(!channel->queue) {sk_unicode_static_slot_release(slot); return NULL;}
    *code=0; return channel;
}
