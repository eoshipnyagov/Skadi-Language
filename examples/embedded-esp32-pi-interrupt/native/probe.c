#include <stdint.h>
#include <stdatomic.h>

#include "freertos/FreeRTOS.h"
#include "freertos/task.h"

static _Atomic uint32_t active;
static _Atomic uint32_t maximum;
static _Atomic uint32_t core_mask;
static _Atomic uint32_t overlap_ticks;

void probe_touch(void) {
    atomic_fetch_or(&core_mask, 1u << xPortGetCoreID());
}

int32_t probe_core(void) { return xPortGetCoreID(); }

void probe_enter(int32_t worker) {
    (void)worker;
    uint32_t count = atomic_fetch_add(&active, 1) + 1;
    uint32_t seen = atomic_load(&maximum);
    while (count > seen && !atomic_compare_exchange_weak(&maximum, &seen, count)) {}
    probe_touch();
}

void probe_leave(int32_t worker) {
    (void)worker;
    atomic_fetch_sub(&active, 1);
}

void probe_observe_tick(void) {
    if (atomic_load(&active)) atomic_fetch_add(&overlap_ticks, 1);
}

uint32_t probe_maximum(void) { return atomic_load(&maximum); }
uint32_t probe_cores(void) { return atomic_load(&core_mask); }
uint32_t probe_overlap(void) { return atomic_load(&overlap_ticks); }
