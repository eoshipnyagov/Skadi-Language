#pragma once
#include <stdint.h>
#include <stdbool.h>
#include "esp_err.h"
typedef int gpio_num_t;
typedef int gpio_int_type_t;
enum { GPIO_INTR_DISABLE, GPIO_INTR_POSEDGE, GPIO_INTR_NEGEDGE, GPIO_INTR_ANYEDGE, GPIO_INTR_LOW_LEVEL, GPIO_INTR_HIGH_LEVEL };
enum { GPIO_MODE_INPUT, GPIO_PULLUP_DISABLE, GPIO_PULLUP_ENABLE, GPIO_PULLDOWN_DISABLE, GPIO_PULLDOWN_ENABLE };
#define GPIO_NUM_MAX 16
typedef struct { uint64_t pin_bit_mask; int mode; int pull_up_en; int pull_down_en; gpio_int_type_t intr_type; } gpio_config_t;
static inline esp_err_t gpio_config(const gpio_config_t *config) { (void)config; return ESP_FAIL; }
static inline esp_err_t gpio_install_isr_service(int flags) { (void)flags; return ESP_FAIL; }
static inline esp_err_t gpio_isr_handler_add(gpio_num_t pin, void (*handler)(void*), void *arg) { (void)pin; (void)handler; (void)arg; return ESP_FAIL; }
static inline esp_err_t gpio_isr_handler_remove(gpio_num_t pin) { (void)pin; return ESP_FAIL; }
