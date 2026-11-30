#include <stdint.h>
#include "esp_heap_caps.h"

uint32_t probe_free_heap(void) {
    return heap_caps_get_free_size(MALLOC_CAP_8BIT);
}

uint32_t probe_largest_block(void) {
    return heap_caps_get_largest_free_block(MALLOC_CAP_8BIT);
}

int32_t probe_heap_valid(void) {
    return heap_caps_check_integrity_all(false) ? 1 : 0;
}
