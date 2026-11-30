#pragma once
#include <stdint.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "freertos/queue.h"
#include "freertos/semphr.h"
typedef xTaskHandle TaskHandle_t;
typedef xQueueHandle QueueHandle_t;
typedef xSemaphoreHandle SemaphoreHandle_t;
typedef portBASE_TYPE BaseType_t;
typedef unsigned long UBaseType_t;
typedef portTickType TickType_t;
typedef int portMUX_TYPE;
#define portMUX_INITIALIZER_UNLOCKED 0
#define tskNO_AFFINITY 0
#define pdMS_TO_TICKS(ms) (((ms) + portTICK_RATE_MS - 1) / portTICK_RATE_MS)
#define xSemaphoreCreateBinary() xQueueCreate(1, 0)
#define xTaskCreatePinnedToCore(fn,name,stack,arg,pri,handle,core) xTaskCreate(fn,name,stack,arg,pri,handle)
#define xTaskAbortDelay(thread) ((void)(thread))
static volatile int skadi_inside_isr = 0;
#define xPortInIsrContext() (skadi_inside_isr)
#define portYIELD_FROM_ISR() ((void)0)
#undef taskENTER_CRITICAL
#undef taskEXIT_CRITICAL
#define taskENTER_CRITICAL(lock) portENTER_CRITICAL()
#define taskEXIT_CRITICAL(lock) portEXIT_CRITICAL()
#define taskENTER_CRITICAL_ISR(lock) ((void)0)
#define taskEXIT_CRITICAL_ISR(lock) ((void)0)
typedef int StaticQueue_t;
static inline xQueueHandle xQueueCreateStatic(unsigned long length, unsigned long width, unsigned char *storage, StaticQueue_t *control) { (void)length; (void)width; (void)storage; (void)control; return 0; }

