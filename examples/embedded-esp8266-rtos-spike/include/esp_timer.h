#pragma once
#include <stdint.h>
extern uint32_t system_get_time(void);
static inline int64_t esp_timer_get_time(void) { return (int64_t)system_get_time(); }
