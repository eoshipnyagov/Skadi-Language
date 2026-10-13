//! Shared desktop and ESP-IDF interrupt runtime.
use super::CTarget;

pub(super) fn emit_interrupt_runtime(out: &mut String, target: CTarget) {
    if target == CTarget::EspIdf {
        emit_esp_idf_interrupt_runtime(out);
    } else {
        emit_desktop_interrupt_runtime(out);
    }
}

fn emit_esp_idf_interrupt_runtime(out: &mut String) {
    out.push_str(
        r#"typedef void (*SkInterruptHandler)(void *context);

typedef enum {
    InterruptEdge_Rising = 0,
    InterruptEdge_Falling = 1,
    InterruptEdge_Change = 2,
    InterruptEdge_Low = 3,
    InterruptEdge_High = 4
} SkInterruptEdge;

typedef enum {
    GpioPull_None = 0,
    GpioPull_Up = 1,
    GpioPull_Down = 2
} SkGpioPull;

typedef enum {
    SK_INTERRUPT_TIMER,
    SK_INTERRUPT_GPIO
} SkInterruptKind;

typedef struct {
    SkInterruptKind kind;
    int64_t period_ns;
    int gpio_pin;
    SkInterruptHandler handler;
    void *context;
    void (*release_context)(void*);
    bool started;
    gptimer_handle_t timer;
} SkInterrupt;

static void sk_interrupt_panic(const char *message) {
    fprintf(stderr, "Runtime error: [SC-RT-320] %s\n", message);
    abort();
}

static bool IRAM_ATTR sk_interrupt_alarm_callback(
    gptimer_handle_t timer,
    const gptimer_alarm_event_data_t *event_data,
    void *opaque
) {
    (void)timer;
    (void)event_data;
    SkInterrupt *interrupt = (SkInterrupt*)opaque;
    if (interrupt && interrupt->handler) interrupt->handler(interrupt->context);
    return false;
}

static void IRAM_ATTR sk_interrupt_gpio_callback(void *opaque) {
    SkInterrupt *interrupt = (SkInterrupt*)opaque;
    if (interrupt && interrupt->handler) interrupt->handler(interrupt->context);
}

static gpio_int_type_t sk_interrupt_gpio_edge(SkInterruptEdge edge) {
    switch (edge) {
        case InterruptEdge_Rising: return GPIO_INTR_POSEDGE;
        case InterruptEdge_Falling: return GPIO_INTR_NEGEDGE;
        case InterruptEdge_Change: return GPIO_INTR_ANYEDGE;
        case InterruptEdge_Low: return GPIO_INTR_LOW_LEVEL;
        case InterruptEdge_High: return GPIO_INTR_HIGH_LEVEL;
        default: sk_interrupt_panic("unsupported GPIO interrupt edge"); return GPIO_INTR_DISABLE;
    }
}

static SkInterrupt* sk_interrupt_periodic(int64_t period_ns) {
    if (period_ns <= 0) sk_interrupt_panic("periodic interrupt duration must be positive");
    SkInterrupt *interrupt = (SkInterrupt*)calloc(1, sizeof(SkInterrupt));
    if (!interrupt) sk_interrupt_panic("interrupt allocation failed");
    interrupt->kind = SK_INTERRUPT_TIMER;
    interrupt->period_ns = period_ns;
    gptimer_config_t timer_config = {
        .clk_src = GPTIMER_CLK_SRC_DEFAULT,
        .direction = GPTIMER_COUNT_UP,
        .resolution_hz = 1000000,
    };
    if (gptimer_new_timer(&timer_config, &interrupt->timer) != ESP_OK) {
        free(interrupt);
        sk_interrupt_panic("hardware timer creation failed");
    }
    return interrupt;
}

static SkInterrupt* sk_interrupt_gpio(int64_t pin, SkInterruptEdge edge, SkGpioPull pull) {
    if (pin < 0 || pin >= GPIO_NUM_MAX) sk_interrupt_panic("GPIO interrupt pin is out of range");
    SkInterrupt *interrupt = (SkInterrupt*)calloc(1, sizeof(SkInterrupt));
    if (!interrupt) sk_interrupt_panic("interrupt allocation failed");
    interrupt->kind = SK_INTERRUPT_GPIO;
    interrupt->gpio_pin = (int)pin;
    gpio_config_t config = {
        .pin_bit_mask = 1ULL << (uint64_t)pin,
        .mode = GPIO_MODE_INPUT,
        .pull_up_en = pull == GpioPull_Up ? GPIO_PULLUP_ENABLE : GPIO_PULLUP_DISABLE,
        .pull_down_en = pull == GpioPull_Down ? GPIO_PULLDOWN_ENABLE : GPIO_PULLDOWN_DISABLE,
        .intr_type = sk_interrupt_gpio_edge(edge),
    };
    if (gpio_config(&config) != ESP_OK) {
        free(interrupt);
        sk_interrupt_panic("GPIO interrupt configuration failed");
    }
    return interrupt;
}

static void sk_interrupt_bind(SkInterrupt *interrupt, SkInterruptHandler handler, void *context) {
    if (!interrupt || !handler || interrupt->started) sk_interrupt_panic("invalid or duplicate interrupt binding");
    interrupt->handler = handler;
    interrupt->context = context;
    if (interrupt->kind == SK_INTERRUPT_GPIO) {
        esp_err_t service = gpio_install_isr_service(ESP_INTR_FLAG_IRAM);
        if (service != ESP_OK && service != ESP_ERR_INVALID_STATE)
            sk_interrupt_panic("GPIO ISR service installation failed");
        if (gpio_isr_handler_add(
                (gpio_num_t)interrupt->gpio_pin,
                sk_interrupt_gpio_callback,
                interrupt
            ) != ESP_OK)
            sk_interrupt_panic("GPIO ISR handler registration failed");
        interrupt->started = true;
        return;
    }
    gptimer_event_callbacks_t callbacks = {
        .on_alarm = sk_interrupt_alarm_callback,
    };
    if (gptimer_register_event_callbacks(interrupt->timer, &callbacks, interrupt) != ESP_OK)
        sk_interrupt_panic("hardware timer callback registration failed");
    uint64_t period_us = ((uint64_t)interrupt->period_ns + 999ULL) / 1000ULL;
    if (period_us == 0) period_us = 1;
    gptimer_alarm_config_t alarm = {
        .alarm_count = period_us,
        .reload_count = 0,
        .flags.auto_reload_on_alarm = true,
    };
    if (gptimer_set_alarm_action(interrupt->timer, &alarm) != ESP_OK)
        sk_interrupt_panic("hardware timer alarm configuration failed");
    if (gptimer_enable(interrupt->timer) != ESP_OK || gptimer_start(interrupt->timer) != ESP_OK)
        sk_interrupt_panic("hardware timer start failed");
    interrupt->started = true;
}

static void sk_interrupt_destroy(SkInterrupt *interrupt) {
    if (!interrupt) return;
    if (interrupt->kind == SK_INTERRUPT_GPIO) {
        if (interrupt->started
            && gpio_isr_handler_remove((gpio_num_t)interrupt->gpio_pin) != ESP_OK)
            sk_interrupt_panic("GPIO ISR handler removal failed");
        if (interrupt->release_context) interrupt->release_context(interrupt->context);
        else free(interrupt->context);
        free(interrupt);
        return;
    }
    if (interrupt->started) {
        if (gptimer_stop(interrupt->timer) != ESP_OK)
            sk_interrupt_panic("hardware timer stop failed");
        if (gptimer_disable(interrupt->timer) != ESP_OK)
            sk_interrupt_panic("hardware timer disable failed");
    }
    if (gptimer_del_timer(interrupt->timer) != ESP_OK)
        sk_interrupt_panic("hardware timer destroy failed");
    if (interrupt->release_context) interrupt->release_context(interrupt->context);
    else free(interrupt->context);
    free(interrupt);
}

static SkInterrupt* sk_interrupt_move(SkInterrupt **source) {
    if (!source) return NULL;
    SkInterrupt *result = *source;
    *source = NULL;
    return result;
}

"#,
    );
}

fn emit_desktop_interrupt_runtime(out: &mut String) {
    out.push_str("typedef void (*SkInterruptHandler)(void *context);\n\n");
    out.push_str("typedef struct {\n");
    out.push_str("    int64_t period_ns;\n");
    out.push_str("    SkInterruptHandler handler;\n");
    out.push_str("    void *context;\n");
    out.push_str("    void (*release_context)(void*);\n");
    out.push_str("    bool started;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    HANDLE thread;\n");
    out.push_str("    HANDLE stop_event;\n");
    out.push_str("    volatile LONG stopping;\n");
    out.push_str("#else\n");
    out.push_str("    pthread_t thread;\n");
    out.push_str("    pthread_mutex_t lock;\n");
    out.push_str("    pthread_cond_t stopped;\n");
    out.push_str("    bool stopping;\n");
    out.push_str("#endif\n");
    out.push_str("} SkInterrupt;\n\n");
    out.push_str("static void sk_interrupt_panic(const char *message) {\n");
    out.push_str("    fprintf(stderr, \"Runtime error: [SC-RT-320] %s\\n\", message);\n");
    out.push_str("    exit(1);\n");
    out.push_str("}\n\n");
    out.push_str("static bool sk_interrupt_is_stopping(SkInterrupt *interrupt) {\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    return InterlockedCompareExchange(&interrupt->stopping, 0, 0) != 0;\n");
    out.push_str("#else\n");
    out.push_str("    bool stopping;\n");
    out.push_str("    if (pthread_mutex_lock(&interrupt->lock) != 0) sk_interrupt_panic(\"interrupt lock failed\");\n");
    out.push_str("    stopping = interrupt->stopping;\n");
    out.push_str("    if (pthread_mutex_unlock(&interrupt->lock) != 0) sk_interrupt_panic(\"interrupt unlock failed\");\n");
    out.push_str("    return stopping;\n");
    out.push_str("#endif\n");
    out.push_str("}\n\n");
    out.push_str("static void sk_interrupt_sleep(SkInterrupt *interrupt) {\n");
    out.push_str("    int64_t remaining = interrupt->period_ns;\n    while (remaining > 0 && !sk_interrupt_is_stopping(interrupt)) {\n    int64_t duration_ns = remaining > INT64_C(86400000000000) ? INT64_C(86400000000000) : remaining;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    DWORD millis = (DWORD)(((uint64_t)duration_ns + 999999ULL) / 1000000ULL);\n");
    out.push_str("    DWORD status = WaitForSingleObject(interrupt->stop_event, millis);\n    if (status == WAIT_OBJECT_0) return;\n    if (status != WAIT_TIMEOUT) sk_interrupt_panic(\"interrupt sleep failed\");\n");
    out.push_str("#else\n");
    out.push_str("    struct timespec deadline;\n    if (clock_gettime(CLOCK_REALTIME, &deadline)) sk_interrupt_panic(\"interrupt clock failed\");\n    deadline.tv_sec += (time_t)(duration_ns / INT64_C(1000000000));\n    deadline.tv_nsec += (long)(duration_ns % INT64_C(1000000000));\n    if (deadline.tv_nsec >= 1000000000L) { ++deadline.tv_sec; deadline.tv_nsec -= 1000000000L; }\n    if (pthread_mutex_lock(&interrupt->lock)) sk_interrupt_panic(\"interrupt sleep lock failed\");\n    while (!interrupt->stopping) {\n        int status = pthread_cond_timedwait(&interrupt->stopped, &interrupt->lock, &deadline);\n        if (status == ETIMEDOUT) break;\n        if (status) sk_interrupt_panic(\"interrupt wait failed\");\n    }\n    if (pthread_mutex_unlock(&interrupt->lock)) sk_interrupt_panic(\"interrupt sleep unlock failed\");\n");
    out.push_str("#endif\n");
    out.push_str("    remaining -= duration_ns;\n    }\n");
    out.push_str("}\n\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("static DWORD WINAPI sk_interrupt_thread_main(LPVOID opaque) {\n");
    out.push_str("#else\n");
    out.push_str("static void* sk_interrupt_thread_main(void *opaque) {\n");
    out.push_str("#endif\n");
    out.push_str("    SkInterrupt *interrupt = (SkInterrupt*)opaque;\n");
    out.push_str("    while (!sk_interrupt_is_stopping(interrupt)) {\n");
    out.push_str("        sk_interrupt_sleep(interrupt);\n");
    out.push_str("        if (!sk_interrupt_is_stopping(interrupt)) interrupt->handler(interrupt->context);\n");
    out.push_str("    }\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    return 0;\n");
    out.push_str("#else\n");
    out.push_str("    return NULL;\n");
    out.push_str("#endif\n");
    out.push_str("}\n\n");
    out.push_str("static SkInterrupt* sk_interrupt_periodic(int64_t period_ns) {\n");
    out.push_str("    if (period_ns <= 0) sk_interrupt_panic(\"periodic interrupt duration must be positive\");\n");
    out.push_str("    SkInterrupt *interrupt = (SkInterrupt*)calloc(1, sizeof(SkInterrupt));\n");
    out.push_str("    if (!interrupt) sk_interrupt_panic(\"interrupt allocation failed\");\n");
    out.push_str("    interrupt->period_ns = period_ns;\n");
    out.push_str("#if defined(_WIN32)\n    interrupt->stop_event = CreateEventW(NULL, TRUE, FALSE, NULL);\n    if (!interrupt->stop_event) { free(interrupt); sk_interrupt_panic(\"interrupt stop event failed\"); }\n#else\n");
    out.push_str("    if (pthread_mutex_init(&interrupt->lock, NULL) != 0) { free(interrupt); sk_interrupt_panic(\"interrupt mutex initialization failed\"); }\n");
    out.push_str("    if (pthread_cond_init(&interrupt->stopped, NULL)) { pthread_mutex_destroy(&interrupt->lock); free(interrupt); sk_interrupt_panic(\"interrupt condition initialization failed\"); }\n");
    out.push_str("#endif\n");
    out.push_str("    return interrupt;\n");
    out.push_str("}\n\n");
    out.push_str("static void sk_interrupt_bind(SkInterrupt *interrupt, SkInterruptHandler handler, void *context) {\n");
    out.push_str("    if (!interrupt || !handler || interrupt->started) sk_interrupt_panic(\"invalid or duplicate interrupt binding\");\n");
    out.push_str("    interrupt->handler = handler;\n");
    out.push_str("    interrupt->context = context;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    interrupt->thread = CreateThread(NULL, 0, sk_interrupt_thread_main, interrupt, 0, NULL);\n");
    out.push_str(
        "    if (!interrupt->thread) sk_interrupt_panic(\"interrupt thread creation failed\");\n",
    );
    out.push_str("#else\n");
    out.push_str("    if (pthread_create(&interrupt->thread, NULL, sk_interrupt_thread_main, interrupt) != 0) sk_interrupt_panic(\"interrupt thread creation failed\");\n");
    out.push_str("#endif\n");
    out.push_str("    interrupt->started = true;\n");
    out.push_str("}\n\n");
    out.push_str("static void sk_interrupt_destroy(SkInterrupt *interrupt) {\n");
    out.push_str("    if (!interrupt) return;\n");
    out.push_str("    if (interrupt->started) {\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("        InterlockedExchange(&interrupt->stopping, 1);\n");
    out.push_str("        SetEvent(interrupt->stop_event);\n");
    out.push_str("        WaitForSingleObject(interrupt->thread, INFINITE);\n");
    out.push_str("        CloseHandle(interrupt->thread);\n");
    out.push_str("#else\n");
    out.push_str("        if (pthread_mutex_lock(&interrupt->lock) != 0) sk_interrupt_panic(\"interrupt stop lock failed\");\n");
    out.push_str("        interrupt->stopping = true;\n");
    out.push_str("        pthread_cond_broadcast(&interrupt->stopped);\n");
    out.push_str("        if (pthread_mutex_unlock(&interrupt->lock) != 0) sk_interrupt_panic(\"interrupt stop unlock failed\");\n");
    out.push_str("        if (pthread_join(interrupt->thread, NULL) != 0) sk_interrupt_panic(\"interrupt join failed\");\n");
    out.push_str("#endif\n");
    out.push_str("    }\n");
    out.push_str("#if defined(_WIN32)\n    CloseHandle(interrupt->stop_event);\n#else\n    pthread_cond_destroy(&interrupt->stopped);\n");
    out.push_str("    pthread_mutex_destroy(&interrupt->lock);\n");
    out.push_str("#endif\n");
    out.push_str("    if (interrupt->release_context) interrupt->release_context(interrupt->context);\n    else free(interrupt->context);\n");
    out.push_str("    free(interrupt);\n");
    out.push_str("}\n\n");
    out.push_str("static SkInterrupt* sk_interrupt_move(SkInterrupt **source) {\n");
    out.push_str("    if (!source) return NULL;\n");
    out.push_str("    SkInterrupt *result = *source;\n");
    out.push_str("    *source = NULL;\n");
    out.push_str("    return result;\n");
    out.push_str("}\n\n");
}
