#pragma once
#include <stdlib.h>
#include <stdint.h>
#include <stdbool.h>
#include "esp_err.h"
#include "hw_timer.h"
typedef struct SkGptimer *gptimer_handle_t;
typedef struct { int unused; } gptimer_alarm_event_data_t;
typedef struct { int clk_src; int direction; int resolution_hz; } gptimer_config_t;
typedef struct { bool (*on_alarm)(gptimer_handle_t, const gptimer_alarm_event_data_t*, void*); } gptimer_event_callbacks_t;
typedef struct { uint64_t alarm_count; uint64_t reload_count; struct { bool auto_reload_on_alarm; } flags; } gptimer_alarm_config_t;
#define GPTIMER_CLK_SRC_DEFAULT 0
#define GPTIMER_COUNT_UP 0
struct SkGptimer { gptimer_event_callbacks_t callbacks; void *context; uint32_t period_us; };
static gptimer_handle_t skadi_timer = NULL;
static void IRAM_ATTR skadi_timer_isr(void) {
    skadi_inside_isr = 1;
    if (skadi_timer && skadi_timer->callbacks.on_alarm) {
        gptimer_alarm_event_data_t event = {0};
        skadi_timer->callbacks.on_alarm(skadi_timer, &event, skadi_timer->context);
    }
    skadi_inside_isr = 0;
}
static inline esp_err_t gptimer_new_timer(const gptimer_config_t *config, gptimer_handle_t *out) {
    (void)config; *out = calloc(1, sizeof(**out)); return *out ? ESP_OK : ESP_FAIL;
}
static inline esp_err_t gptimer_register_event_callbacks(gptimer_handle_t timer, const gptimer_event_callbacks_t *callbacks, void *context) {
    timer->callbacks = *callbacks; timer->context = context; return ESP_OK;
}
static inline esp_err_t gptimer_set_alarm_action(gptimer_handle_t timer, const gptimer_alarm_config_t *alarm) {
    if (alarm->alarm_count < 50 || alarm->alarm_count > 0x7fffff || !alarm->flags.auto_reload_on_alarm) return ESP_FAIL;
    timer->period_us = (uint32_t)alarm->alarm_count; return ESP_OK;
}
static inline esp_err_t gptimer_enable(gptimer_handle_t timer) { (void)timer; hw_timer_init(); return ESP_OK; }
static inline esp_err_t gptimer_start(gptimer_handle_t timer) { skadi_timer = timer; hw_timer_set_func(skadi_timer_isr); hw_timer_arm(timer->period_us, true); return ESP_OK; }
static inline esp_err_t gptimer_stop(gptimer_handle_t timer) { (void)timer; hw_timer_disarm(); skadi_timer = NULL; return ESP_OK; }
static inline esp_err_t gptimer_disable(gptimer_handle_t timer) { (void)timer; return ESP_OK; }
static inline esp_err_t gptimer_del_timer(gptimer_handle_t timer) { free(timer); return ESP_OK; }
