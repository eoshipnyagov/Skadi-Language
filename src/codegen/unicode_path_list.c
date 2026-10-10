/* Path List owns a compact independent slot array and opaque byte payloads. */
typedef struct { SkUnicodePathArgument *data; size_t length, capacity; SkMemoryRegion *region; } SkUnicodePathList;
static SkUnicodePathList sk_unicode_path_list_empty(SkMemoryRegion *region) {
    return (SkUnicodePathList){NULL,0,0,region};
}
static void sk_unicode_path_list_drop(SkUnicodePathList *list) {
    if (!list->region) {
        for (size_t i = 0; i < list->length; ++i) sk_unicode_memory_release(NULL,(void*)list->data[i].data);
        sk_unicode_memory_release(NULL,list->data);
    }
    list->data = NULL; list->length = 0; list->capacity = 0;
}
static bool sk_unicode_path_list_reserve(SkUnicodePathList *list, size_t wanted, SkUnicodeTextError *error) {
    if (sk_mem_failed(list->region)) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
    if (wanted <= list->capacity) return true;
    size_t maximum = SIZE_MAX/sizeof(*list->data);
    if (wanted > maximum) return sk_unicode_text_error(error,SK_UNICODE_TEXT_SIZE_OVERFLOW,0);
    size_t capacity = list->capacity ? list->capacity : 4;
    while (capacity < wanted) { if (capacity > maximum/2) { capacity = wanted; break; } capacity *= 2; }
    if (capacity > maximum) capacity = wanted;
    SkUnicodePathArgument *data = sk_unicode_memory_allocate(list->region,capacity*sizeof(*data));
    if (!data) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
    if (list->length) memcpy(data,list->data,list->length*sizeof(*data));
    sk_unicode_memory_release(list->region,list->data);
    list->data = data; list->capacity = capacity;
    return true;
}
static bool sk_unicode_path_list_store(SkMemoryRegion *region, const SkUnicodePathBinding *source,
                                      SkUnicodePathArgument *out, SkUnicodeTextError *error) {
    if (source->bytes > sk_unicode_profile_limit(SIZE_MAX)) return sk_unicode_text_error(error,SK_UNICODE_TEXT_LENGTH_LIMIT,0);
    SkUnicodePathBinding fresh = sk_unicode_path_empty(region);
    if (!sk_unicode_path_copy(&fresh,source,error)) return false;
    *out = (SkUnicodePathArgument){fresh.data,fresh.bytes};
    return true;
}
static bool sk_unicode_path_list_push(SkUnicodePathList *list, const SkUnicodePathBinding *source, SkUnicodeTextError *error) {
    if (list->length >= sk_unicode_profile_limit(SIZE_MAX)) return sk_unicode_text_error(error,SK_UNICODE_TEXT_LENGTH_LIMIT,0);
    SkUnicodePathArgument fresh;
    if (!sk_unicode_path_list_store(list->region,source,&fresh,error)) return false;
    if (!sk_unicode_path_list_reserve(list,list->length+1,error)) { sk_unicode_memory_release(list->region,(void*)fresh.data); return false; }
    list->data[list->length++] = fresh;
    return true;
}
static bool sk_unicode_path_list_set(SkUnicodePathList *list, size_t index, const SkUnicodePathBinding *source, SkUnicodeTextError *error) {
    if (index >= list->length) return sk_unicode_text_error(error,SK_UNICODE_TEXT_BOUNDS,0);
    SkUnicodePathArgument fresh;
    if (!sk_unicode_path_list_store(list->region,source,&fresh,error)) return false;
    sk_unicode_memory_release(list->region,(void*)list->data[index].data); list->data[index] = fresh;
    return true;
}
static bool sk_unicode_path_list_pop(SkUnicodePathList *list, SkUnicodePathBinding *out, SkUnicodeTextError *error) {
    if (!list->length) return sk_unicode_text_error(error,SK_UNICODE_TEXT_BOUNDS,0);
    SkUnicodePathArgument value = list->data[list->length-1];
    SkUnicodePathBinding slot = {value.data,value.bytes,list->region,false};
    if (!sk_unicode_path_take(out,&slot,error)) return false;
    list->data[--list->length] = (SkUnicodePathArgument){0};
    return true;
}
static bool sk_unicode_path_list_copy(SkUnicodePathList *target, const SkUnicodePathList *source, SkUnicodeTextError *error) {
    if (target == source) return true;
    SkUnicodePathList fresh = sk_unicode_path_list_empty(target->region);
    if (!sk_unicode_path_list_reserve(&fresh,source->length,error)) return false;
    for (size_t i = 0; i < source->length; ++i) {
        SkUnicodePathBinding value = {source->data[i].data,source->data[i].bytes,source->region,true};
        if (!sk_unicode_path_list_push(&fresh,&value,error)) { sk_unicode_path_list_drop(&fresh); return false; }
    }
    sk_unicode_path_list_drop(target); *target = fresh;
    return true;
}
static bool sk_unicode_path_list_take(SkUnicodePathList *target, SkUnicodePathList *source, SkUnicodeTextError *error) {
    if (sk_mem_failed(target->region)) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
    if (target == source) return true;
    if (target->region == source->region) {
        sk_unicode_path_list_drop(target); *target = *source; *source = sk_unicode_path_list_empty(source->region);
        return true;
    }
    if (!sk_unicode_path_list_copy(target,source,error)) return false;
    sk_unicode_path_list_drop(source);
    return true;
}
