//! Shared channel runtime with explicit legacy/Unicode desktop lease policy.
use super::{CTarget, CodegenOptions};

pub(super) fn emit_channel_runtime(out: &mut String, options: CodegenOptions) {
    if options.target == CTarget::EspIdf {
        emit_esp_idf_channel_runtime(out, false);
    } else {
        emit_desktop_channel_runtime(out, false);
    }
}

pub(super) fn emit_unicode_channel_runtime(out: &mut String) {
    emit_desktop_channel_runtime(out, true);
}

pub(super) fn emit_unicode_channel_runtime_with_options(out: &mut String, options: CodegenOptions) {
    if options.target != CTarget::EspIdf {
        emit_unicode_channel_runtime(out);
        return;
    }
    emit_esp_idf_channel_runtime(out, true);
}

fn emit_esp_idf_channel_runtime(out: &mut String, leased: bool) {
    out.push_str(
        r#"typedef enum {
    SK_CHANNEL_OK = 0,
    SK_CHANNEL_CLOSED = 1,
    SK_CHANNEL_CANCELLED = 2,
    SK_CHANNEL_TIMED_OUT = 3,
    SK_CHANNEL_NO_MEMORY = 4
} SkChannelStatus;

typedef struct SkChannel {
    void (*drop_value)(void*);
    QueueHandle_t queue;
    size_t capacity;
    size_t element_size;
    volatile bool closed;
    size_t active_senders;
    portMUX_TYPE lock;
    bool owns_storage;
"#,
    );
    if leased {
        out.push_str("    size_t references;\n    SkUnicodeStaticSlot *slot;\n");
    }
    out.push_str(r#"} SkChannel;

static void sk_channel_panic(const char *code, const char *message) {
    fprintf(stderr, "Runtime error: [%s] %s\n", code, message);
    abort();
}

static TickType_t sk_channel_timeout_ticks(int64_t timeout_ns) {
    if (timeout_ns < 0) return portMAX_DELAY;
    if (timeout_ns == 0) return 0;
    uint64_t millis = ((uint64_t)timeout_ns + 999999ULL) / 1000000ULL;
    TickType_t ticks = pdMS_TO_TICKS(millis);
    return ticks == 0 ? 1 : ticks;
}

#ifndef SKADI_CHANNEL_POLL_TICKS
#define SKADI_CHANNEL_POLL_TICKS 1
#endif

static TickType_t sk_channel_wait_slice(TickType_t remaining) {
    TickType_t slice = SKADI_CHANNEL_POLL_TICKS == 0 ? 1 : SKADI_CHANNEL_POLL_TICKS;
    return remaining == portMAX_DELAY || remaining > slice ? slice : remaining;
}

static SkChannel* sk_channel_create(int64_t capacity_value, size_t element_size) {
    if (capacity_value <= 0 || element_size == 0 || (uint64_t)capacity_value > SIZE_MAX / element_size)
        sk_channel_panic("SC-RT-312", "channel capacity must be positive and fit addressable memory");
    SkChannel *channel = (SkChannel*)calloc(1, sizeof(SkChannel));
    if (!channel) sk_channel_panic("SC-RT-311", "channel allocation failed");
    channel->capacity = (size_t)capacity_value;
    channel->element_size = element_size;
    channel->lock = (portMUX_TYPE)portMUX_INITIALIZER_UNLOCKED;
    channel->owns_storage = true;"#);
    if leased {
        out.push_str("\n    channel->references = 1;");
    }
    out.push_str(r#"
    channel->queue = xQueueCreate((UBaseType_t)channel->capacity, (UBaseType_t)element_size);
    if (!channel->queue) { free(channel); sk_channel_panic("SC-RT-311", "channel queue allocation failed"); }
    return channel;
}

static SkChannel* sk_channel_create_static(
    SkChannel *channel,
    StaticQueue_t *queue_storage,
    uint8_t *item_storage,
    int64_t capacity_value,
    size_t element_size
) {
    if (!channel || !queue_storage || !item_storage || capacity_value <= 0 || element_size == 0
        || (uint64_t)capacity_value > SIZE_MAX / element_size)
        sk_channel_panic("SC-RT-312", "static channel capacity must be positive and fit addressable memory");
    memset(channel, 0, sizeof(*channel));
    channel->capacity = (size_t)capacity_value;
    channel->element_size = element_size;
    channel->lock = (portMUX_TYPE)portMUX_INITIALIZER_UNLOCKED;
    channel->owns_storage = false;"#);
    if leased {
        out.push_str("\n    channel->references = 1;");
    }
    out.push_str(r#"
    channel->queue = xQueueCreateStatic(
        (UBaseType_t)channel->capacity,
        (UBaseType_t)element_size,
        item_storage,
        queue_storage
    );
    if (!channel->queue) sk_channel_panic("SC-RT-311", "static channel creation failed");
    return channel;
}

static void sk_channel_wake_waiters(void *context) {
    (void)context;
}

static bool sk_channel_begin_send(SkChannel *channel) {
    taskENTER_CRITICAL(&channel->lock);
    bool allowed = !channel->closed;
    if (allowed) channel->active_senders += 1;
    taskEXIT_CRITICAL(&channel->lock);
    return allowed;
}

static void sk_channel_finish_send(SkChannel *channel) {
    taskENTER_CRITICAL(&channel->lock);
    channel->active_senders -= 1;
    taskEXIT_CRITICAL(&channel->lock);
}

static bool SK_INTERRUPT_ATTR sk_channel_begin_send_from_isr(SkChannel *channel) {
    taskENTER_CRITICAL_ISR(&channel->lock);
    bool allowed = !channel->closed;
    if (allowed) channel->active_senders += 1;
    taskEXIT_CRITICAL_ISR(&channel->lock);
    return allowed;
}

static void SK_INTERRUPT_ATTR sk_channel_finish_send_from_isr(SkChannel *channel) {
    taskENTER_CRITICAL_ISR(&channel->lock);
    channel->active_senders -= 1;
    taskEXIT_CRITICAL_ISR(&channel->lock);
}

static bool sk_channel_is_closed(SkChannel *channel) {
    taskENTER_CRITICAL(&channel->lock);
    bool closed = channel->closed;
    taskEXIT_CRITICAL(&channel->lock);
    return closed;
}

static bool sk_channel_payload_can_try_send(SkChannel *channel) {
    if (!channel || xPortInIsrContext()) return false;
    // Queue capacity is rechecked by xQueueSend; no new RTOS queue API here.
    return !sk_channel_is_closed(channel);
}

static SkChannelStatus sk_channel_send_raw(SkChannel *channel, const void *value, int64_t timeout_ns) {
    if (!channel || !value) sk_channel_panic("SC-RT-313", "invalid channel send state");
    TickType_t timeout = sk_channel_timeout_ticks(timeout_ns);
    TickType_t started = xTaskGetTickCount();
    for (;;) {
        if (!sk_channel_begin_send(channel)) return SK_CHANNEL_CLOSED;
        BaseType_t sent = xQueueSend(channel->queue, value, 0);
        sk_channel_finish_send(channel);
        if (sent == pdTRUE) return SK_CHANNEL_OK;
        if (timeout == 0) return SK_CHANNEL_TIMED_OUT;
        TickType_t elapsed = xTaskGetTickCount() - started;
        if (timeout != portMAX_DELAY && elapsed >= timeout) return SK_CHANNEL_TIMED_OUT;
        TickType_t remaining = timeout == portMAX_DELAY ? portMAX_DELAY : timeout - elapsed;
        if (!sk_task_register_wait(channel, sk_channel_wake_waiters)) return SK_CHANNEL_CANCELLED;
        vTaskDelay(sk_channel_wait_slice(remaining));
        if (!sk_task_finish_wait(channel)) return SK_CHANNEL_CANCELLED;
    }
}

static SkChannelStatus sk_channel_receive_raw(SkChannel *channel, void *out_value, int64_t timeout_ns) {
    if (!channel || !out_value) sk_channel_panic("SC-RT-313", "invalid channel receive state");
    TickType_t timeout = sk_channel_timeout_ticks(timeout_ns);
    TickType_t started = xTaskGetTickCount();
    for (;;) {
        BaseType_t received = xQueueReceive(channel->queue, out_value, 0);
        if (received == pdTRUE) return SK_CHANNEL_OK;
        if (sk_channel_is_closed(channel)) return SK_CHANNEL_CLOSED;
        if (timeout == 0) return SK_CHANNEL_TIMED_OUT;
        TickType_t elapsed = xTaskGetTickCount() - started;
        if (timeout != portMAX_DELAY && elapsed >= timeout) return SK_CHANNEL_TIMED_OUT;
        TickType_t remaining = timeout == portMAX_DELAY ? portMAX_DELAY : timeout - elapsed;
        if (!sk_task_register_wait(channel, sk_channel_wake_waiters)) return SK_CHANNEL_CANCELLED;
        vTaskDelay(sk_channel_wait_slice(remaining));
        if (!sk_task_finish_wait(channel)) return SK_CHANNEL_CANCELLED;
    }
}

static bool SK_INTERRUPT_ATTR sk_channel_try_send_raw(SkChannel *channel, const void *value) {
    if (!channel || !value) return false;
    if (xPortInIsrContext()) {
        if (!sk_channel_begin_send_from_isr(channel)) return false;
        BaseType_t higher_priority_woken = pdFALSE;
        BaseType_t sent = xQueueSendFromISR(channel->queue, value, &higher_priority_woken);
        sk_channel_finish_send_from_isr(channel);
        if (higher_priority_woken == pdTRUE) portYIELD_FROM_ISR();
        return sent == pdTRUE;
    }
    if (!sk_channel_begin_send(channel)) return false;
    BaseType_t sent = xQueueSend(channel->queue, value, 0);
    sk_channel_finish_send(channel);
    return sent == pdTRUE;
}

static bool sk_channel_close(SkChannel *channel) {
    if (!channel) return false;
    taskENTER_CRITICAL(&channel->lock);
    bool changed = !channel->closed;
    channel->closed = true;
    taskEXIT_CRITICAL(&channel->lock);
    while (changed) {
        taskENTER_CRITICAL(&channel->lock);
        bool senders_finished = channel->active_senders == 0;
        taskEXIT_CRITICAL(&channel->lock);
        if (senders_finished) break;
        taskYIELD();
    }
    return changed;
}

static void sk_channel_destroy(SkChannel *channel) {
    if (!channel) return;"#);
    if leased {
        out.push_str("\n    taskENTER_CRITICAL(&channel->lock);\n    bool last = --channel->references == 0;\n    taskEXIT_CRITICAL(&channel->lock);\n    if (!last) return;");
    }
    out.push_str(
        r#"
    if (channel->drop_value) {
        _Alignas(max_align_t) unsigned char value[channel->element_size];
        while (xQueueReceive(channel->queue, value, 0) == pdTRUE) channel->drop_value(value);
    }
    vQueueDelete(channel->queue);
    if (channel->owns_storage) free(channel);"#,
    );
    if leased {
        out.push_str(
            "\n    else if (channel->slot) sk_unicode_static_slot_release(channel->slot);",
        );
    }
    out.push_str(
        r#"
}

static SkChannel* sk_channel_move(SkChannel **source) {
    if (!source) return NULL;
    SkChannel *result = *source;
    *source = NULL;
    return result;
}

"#,
    );
    if leased {
        out.push_str("static bool sk_channel_retain(SkChannel *channel) {\n    if (!channel) return false;\n    taskENTER_CRITICAL(&channel->lock);\n    bool allowed = channel->references && channel->references != SIZE_MAX;\n    if (allowed) ++channel->references;\n    taskEXIT_CRITICAL(&channel->lock);\n    return allowed;\n}\n");
    }
}

fn emit_desktop_channel_runtime(out: &mut String, leased: bool) {
    out.push_str("typedef enum {\n");
    out.push_str("    SK_CHANNEL_OK = 0,\n");
    out.push_str("    SK_CHANNEL_CLOSED = 1,\n");
    out.push_str("    SK_CHANNEL_CANCELLED = 2,\n");
    out.push_str("    SK_CHANNEL_TIMED_OUT = 3,\n    SK_CHANNEL_NO_MEMORY = 4\n");
    out.push_str("} SkChannelStatus;\n\n");
    out.push_str("typedef struct SkChannel {\n");
    if leased {
        out.push_str("    size_t references;\n");
    }
    out.push_str("    void (*drop_value)(void*);\n");
    out.push_str("    unsigned char *buffer;\n");
    out.push_str("    size_t capacity;\n");
    out.push_str("    size_t element_size;\n");
    out.push_str("    size_t head;\n");
    out.push_str("    size_t tail;\n");
    out.push_str("    size_t count;\n");
    // Count a condition wait from before unlock until the waiter reacquires the same lock.
    out.push_str("    size_t waiting_receivers, waiting_senders;\n");
    out.push_str("    bool closed;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    CRITICAL_SECTION lock;\n");
    out.push_str("    CONDITION_VARIABLE not_empty;\n");
    out.push_str("    CONDITION_VARIABLE not_full;\n");
    out.push_str("#else\n");
    out.push_str("    pthread_mutex_t lock;\n");
    out.push_str("    pthread_cond_t not_empty;\n");
    out.push_str("    pthread_cond_t not_full;\n");
    out.push_str("#endif\n");
    out.push_str("} SkChannel;\n\n");
    out.push_str("static void sk_channel_panic(const char *code, const char *message) {\n");
    out.push_str("    fprintf(stderr, \"Runtime error: [%s] %s\\n\", code, message);\n");
    out.push_str("    exit(1);\n");
    out.push_str("}\n\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("static DWORD sk_channel_remaining_millis(ULONGLONG deadline) {\n");
    out.push_str("    ULONGLONG now = GetTickCount64();\n");
    out.push_str("    if (now >= deadline) return 0;\n");
    out.push_str("    ULONGLONG remaining = deadline - now;\n");
    out.push_str(
        "    return remaining >= (ULONGLONG)(INFINITE - 1) ? INFINITE - 1 : (DWORD)remaining;\n",
    );
    out.push_str("}\n");
    out.push_str("#else\n");
    out.push_str("static struct timespec sk_channel_deadline(int64_t timeout_ns) {\n");
    out.push_str("    struct timespec deadline;\n");
    out.push_str("    if (clock_gettime(CLOCK_REALTIME, &deadline) != 0) sk_channel_panic(\"SC-RT-313\", \"channel clock read failed\");\n");
    out.push_str("    deadline.tv_sec += (time_t)(timeout_ns / 1000000000LL);\n");
    out.push_str("    deadline.tv_nsec += (long)(timeout_ns % 1000000000LL);\n");
    out.push_str("    if (deadline.tv_nsec >= 1000000000L) { deadline.tv_sec += 1; deadline.tv_nsec -= 1000000000L; }\n");
    out.push_str("    return deadline;\n");
    out.push_str("}\n");
    out.push_str("#endif\n\n");
    out.push_str(
        "static SkChannel* sk_channel_create(int64_t capacity_value, size_t element_size) {\n",
    );
    out.push_str("    if (capacity_value <= 0 || element_size == 0 || (uint64_t)capacity_value > SIZE_MAX / element_size) sk_channel_panic(\"SC-RT-312\", \"channel capacity must be positive and fit addressable memory\");\n");
    out.push_str("    SkChannel *channel = (SkChannel*)calloc(1, sizeof(SkChannel));\n");
    out.push_str(
        "    if (!channel) sk_channel_panic(\"SC-RT-311\", \"channel allocation failed\");\n",
    );
    out.push_str("    channel->capacity = (size_t)capacity_value;\n");
    out.push_str("    channel->element_size = element_size;\n");
    if leased {
        out.push_str("    channel->references = 1;\n");
    }
    out.push_str(
        "    channel->buffer = (unsigned char*)calloc(channel->capacity, element_size);\n",
    );
    out.push_str("    if (!channel->buffer) { free(channel); sk_channel_panic(\"SC-RT-311\", \"channel buffer allocation failed\"); }\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    InitializeCriticalSection(&channel->lock);\n");
    out.push_str("    InitializeConditionVariable(&channel->not_empty);\n");
    out.push_str("    InitializeConditionVariable(&channel->not_full);\n");
    out.push_str("#else\n");
    out.push_str("    if (pthread_mutex_init(&channel->lock, NULL) != 0) { free(channel->buffer); free(channel); sk_channel_panic(\"SC-RT-313\", \"channel mutex initialization failed\"); }\n");
    out.push_str("    if (pthread_cond_init(&channel->not_empty, NULL) != 0) { pthread_mutex_destroy(&channel->lock); free(channel->buffer); free(channel); sk_channel_panic(\"SC-RT-313\", \"channel condition initialization failed\"); }\n");
    out.push_str("    if (pthread_cond_init(&channel->not_full, NULL) != 0) { pthread_cond_destroy(&channel->not_empty); pthread_mutex_destroy(&channel->lock); free(channel->buffer); free(channel); sk_channel_panic(\"SC-RT-313\", \"channel condition initialization failed\"); }\n");
    out.push_str("#endif\n");
    out.push_str("    return channel;\n");
    out.push_str("}\n\n");
    out.push_str("static void sk_channel_wake_waiters(void *context) {\n");
    out.push_str("    SkChannel *channel = (SkChannel*)context;\n");
    out.push_str("    if (!channel) return;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    EnterCriticalSection(&channel->lock);\n");
    out.push_str("    WakeAllConditionVariable(&channel->not_empty);\n");
    out.push_str("    WakeAllConditionVariable(&channel->not_full);\n");
    out.push_str("    LeaveCriticalSection(&channel->lock);\n");
    out.push_str("#else\n");
    out.push_str("    if (pthread_mutex_lock(&channel->lock) != 0) sk_channel_panic(\"SC-RT-313\", \"channel cancellation lock failed\");\n");
    out.push_str("    pthread_cond_broadcast(&channel->not_empty);\n");
    out.push_str("    pthread_cond_broadcast(&channel->not_full);\n");
    out.push_str("    if (pthread_mutex_unlock(&channel->lock) != 0) sk_channel_panic(\"SC-RT-313\", \"channel cancellation unlock failed\");\n");
    out.push_str("#endif\n");
    out.push_str("}\n\n");
    out.push_str(
        "static SkChannelStatus sk_channel_send_raw(SkChannel *channel, const void *value, int64_t timeout_ns) {\n",
    );
    out.push_str("    if (!channel || !value) sk_channel_panic(\"SC-RT-313\", \"invalid channel send state\");\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    ULONGLONG deadline = 0;\n");
    out.push_str("    if (timeout_ns > 0) { ULONGLONG millis = (ULONGLONG)(timeout_ns / 1000000LL) + (timeout_ns % 1000000LL != 0); deadline = GetTickCount64() + millis; }\n");
    out.push_str("    EnterCriticalSection(&channel->lock);\n");
    out.push_str("    while (channel->count == channel->capacity && !channel->closed) {\n");
    out.push_str("        if (timeout_ns == 0) { LeaveCriticalSection(&channel->lock); return SK_CHANNEL_TIMED_OUT; }\n");
    out.push_str("        if (!sk_task_register_wait(channel, sk_channel_wake_waiters)) { LeaveCriticalSection(&channel->lock); return SK_CHANNEL_CANCELLED; }\n");
    out.push_str("        DWORD wait_ms = timeout_ns < 0 ? INFINITE : sk_channel_remaining_millis(deadline);\n");
    out.push_str("        ++channel->waiting_senders;\n");
    out.push_str("        BOOL woke = SleepConditionVariableCS(&channel->not_full, &channel->lock, wait_ms);\n");
    out.push_str("        DWORD wait_error = woke ? ERROR_SUCCESS : GetLastError();\n");
    out.push_str("        --channel->waiting_senders;\n");
    out.push_str("        if (!sk_task_finish_wait(channel)) { LeaveCriticalSection(&channel->lock); return SK_CHANNEL_CANCELLED; }\n");
    out.push_str("        if (!woke && wait_error != ERROR_TIMEOUT) sk_channel_panic(\"SC-RT-313\", \"channel send wait failed\");\n");
    out.push_str("        if (!woke && wait_error == ERROR_TIMEOUT && sk_channel_remaining_millis(deadline) == 0 && channel->count == channel->capacity && !channel->closed) { LeaveCriticalSection(&channel->lock); return SK_CHANNEL_TIMED_OUT; }\n");
    out.push_str("    }\n");
    out.push_str("#else\n");
    out.push_str("    struct timespec deadline = {0};\n");
    out.push_str("    if (timeout_ns > 0) deadline = sk_channel_deadline(timeout_ns);\n");
    out.push_str("    if (pthread_mutex_lock(&channel->lock) != 0) sk_channel_panic(\"SC-RT-313\", \"channel send lock failed\");\n");
    out.push_str("    while (channel->count == channel->capacity && !channel->closed) {\n");
    out.push_str("        if (timeout_ns == 0) { pthread_mutex_unlock(&channel->lock); return SK_CHANNEL_TIMED_OUT; }\n");
    out.push_str("        if (!sk_task_register_wait(channel, sk_channel_wake_waiters)) { pthread_mutex_unlock(&channel->lock); return SK_CHANNEL_CANCELLED; }\n");
    out.push_str("        ++channel->waiting_senders;\n");
    out.push_str("        int wait_result = timeout_ns < 0 ? pthread_cond_wait(&channel->not_full, &channel->lock) : pthread_cond_timedwait(&channel->not_full, &channel->lock, &deadline);\n");
    out.push_str("        --channel->waiting_senders;\n");
    out.push_str("        if (!sk_task_finish_wait(channel)) { pthread_mutex_unlock(&channel->lock); return SK_CHANNEL_CANCELLED; }\n");
    out.push_str("        if (wait_result == ETIMEDOUT && channel->count == channel->capacity && !channel->closed) { pthread_mutex_unlock(&channel->lock); return SK_CHANNEL_TIMED_OUT; }\n");
    out.push_str("        if (wait_result != 0 && wait_result != ETIMEDOUT) sk_channel_panic(\"SC-RT-313\", \"channel send wait failed\");\n");
    out.push_str("    }\n");
    out.push_str("#endif\n");
    out.push_str("    if (channel->closed) {\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("        LeaveCriticalSection(&channel->lock);\n");
    out.push_str("#else\n");
    out.push_str("        pthread_mutex_unlock(&channel->lock);\n");
    out.push_str("#endif\n");
    out.push_str("        return SK_CHANNEL_CLOSED;\n");
    out.push_str("    }\n");
    out.push_str("    memcpy(channel->buffer + (channel->tail * channel->element_size), value, channel->element_size);\n");
    out.push_str("    channel->tail = (channel->tail + 1) % channel->capacity;\n");
    out.push_str("    channel->count += 1;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str(
        "    if (channel->waiting_receivers) WakeConditionVariable(&channel->not_empty);\n",
    );
    out.push_str("    LeaveCriticalSection(&channel->lock);\n");
    out.push_str("#else\n");
    out.push_str("    if ((channel->waiting_receivers && pthread_cond_signal(&channel->not_empty) != 0) || pthread_mutex_unlock(&channel->lock) != 0) sk_channel_panic(\"SC-RT-313\", \"channel send notification failed\");\n");
    out.push_str("#endif\n");
    out.push_str("    return SK_CHANNEL_OK;\n");
    out.push_str("}\n\n");
    out.push_str(
        "static SkChannelStatus sk_channel_receive_raw(SkChannel *channel, void *out_value, int64_t timeout_ns) {\n",
    );
    out.push_str("    if (!channel || !out_value) sk_channel_panic(\"SC-RT-313\", \"invalid channel receive state\");\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    ULONGLONG deadline = 0;\n");
    out.push_str("    if (timeout_ns > 0) { ULONGLONG millis = (ULONGLONG)(timeout_ns / 1000000LL) + (timeout_ns % 1000000LL != 0); deadline = GetTickCount64() + millis; }\n");
    out.push_str("    EnterCriticalSection(&channel->lock);\n");
    out.push_str("    while (channel->count == 0 && !channel->closed) {\n");
    out.push_str("        if (timeout_ns == 0) { LeaveCriticalSection(&channel->lock); return SK_CHANNEL_TIMED_OUT; }\n");
    out.push_str("        if (!sk_task_register_wait(channel, sk_channel_wake_waiters)) { LeaveCriticalSection(&channel->lock); return SK_CHANNEL_CANCELLED; }\n");
    out.push_str("        DWORD wait_ms = timeout_ns < 0 ? INFINITE : sk_channel_remaining_millis(deadline);\n");
    out.push_str("        ++channel->waiting_receivers;\n");
    out.push_str("        BOOL woke = SleepConditionVariableCS(&channel->not_empty, &channel->lock, wait_ms);\n");
    out.push_str("        DWORD wait_error = woke ? ERROR_SUCCESS : GetLastError();\n");
    out.push_str("        --channel->waiting_receivers;\n");
    out.push_str("        if (!sk_task_finish_wait(channel)) { LeaveCriticalSection(&channel->lock); return SK_CHANNEL_CANCELLED; }\n");
    out.push_str("        if (!woke && wait_error != ERROR_TIMEOUT) sk_channel_panic(\"SC-RT-313\", \"channel receive wait failed\");\n");
    out.push_str("        if (!woke && wait_error == ERROR_TIMEOUT && sk_channel_remaining_millis(deadline) == 0 && channel->count == 0 && !channel->closed) { LeaveCriticalSection(&channel->lock); return SK_CHANNEL_TIMED_OUT; }\n");
    out.push_str("    }\n");
    out.push_str("#else\n");
    out.push_str("    struct timespec deadline = {0};\n");
    out.push_str("    if (timeout_ns > 0) deadline = sk_channel_deadline(timeout_ns);\n");
    out.push_str("    if (pthread_mutex_lock(&channel->lock) != 0) sk_channel_panic(\"SC-RT-313\", \"channel receive lock failed\");\n");
    out.push_str("    while (channel->count == 0 && !channel->closed) {\n");
    out.push_str("        if (timeout_ns == 0) { pthread_mutex_unlock(&channel->lock); return SK_CHANNEL_TIMED_OUT; }\n");
    out.push_str("        if (!sk_task_register_wait(channel, sk_channel_wake_waiters)) { pthread_mutex_unlock(&channel->lock); return SK_CHANNEL_CANCELLED; }\n");
    out.push_str("        ++channel->waiting_receivers;\n");
    out.push_str("        int wait_result = timeout_ns < 0 ? pthread_cond_wait(&channel->not_empty, &channel->lock) : pthread_cond_timedwait(&channel->not_empty, &channel->lock, &deadline);\n");
    out.push_str("        --channel->waiting_receivers;\n");
    out.push_str("        if (!sk_task_finish_wait(channel)) { pthread_mutex_unlock(&channel->lock); return SK_CHANNEL_CANCELLED; }\n");
    out.push_str("        if (wait_result == ETIMEDOUT && channel->count == 0 && !channel->closed) { pthread_mutex_unlock(&channel->lock); return SK_CHANNEL_TIMED_OUT; }\n");
    out.push_str("        if (wait_result != 0 && wait_result != ETIMEDOUT) sk_channel_panic(\"SC-RT-313\", \"channel receive wait failed\");\n");
    out.push_str("    }\n");
    out.push_str("#endif\n");
    out.push_str("    if (channel->count == 0 && channel->closed) {\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("        LeaveCriticalSection(&channel->lock);\n");
    out.push_str("#else\n");
    out.push_str("        pthread_mutex_unlock(&channel->lock);\n");
    out.push_str("#endif\n");
    out.push_str("        return SK_CHANNEL_CLOSED;\n");
    out.push_str("    }\n");
    out.push_str("    memcpy(out_value, channel->buffer + (channel->head * channel->element_size), channel->element_size);\n");
    out.push_str("    channel->head = (channel->head + 1) % channel->capacity;\n");
    out.push_str("    channel->count -= 1;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    if (channel->waiting_senders) WakeConditionVariable(&channel->not_full);\n");
    out.push_str("    LeaveCriticalSection(&channel->lock);\n");
    out.push_str("#else\n");
    out.push_str("    if ((channel->waiting_senders && pthread_cond_signal(&channel->not_full) != 0) || pthread_mutex_unlock(&channel->lock) != 0) sk_channel_panic(\"SC-RT-313\", \"channel receive notification failed\");\n");
    out.push_str("#endif\n");
    out.push_str("    return SK_CHANNEL_OK;\n");
    out.push_str("}\n\n");
    out.push_str(
        r#"
static bool sk_channel_payload_can_try_send(SkChannel *channel) {
    if (!channel) return false;
#if defined(_WIN32)
    if (!TryEnterCriticalSection(&channel->lock)) return false;
#else
    if (pthread_mutex_trylock(&channel->lock) != 0) return false;
#endif
    bool allowed = !channel->closed && channel->count < channel->capacity;
#if defined(_WIN32)
    LeaveCriticalSection(&channel->lock);
#else
    pthread_mutex_unlock(&channel->lock);
#endif
    return allowed;
}

"#,
    );
    out.push_str("static bool sk_channel_try_send_raw(SkChannel *channel, const void *value) {\n");
    out.push_str("    if (!channel || !value) return false;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    if (!TryEnterCriticalSection(&channel->lock)) return false;\n");
    out.push_str("#else\n");
    out.push_str("    if (pthread_mutex_trylock(&channel->lock) != 0) return false;\n");
    out.push_str("#endif\n");
    out.push_str("    if (channel->closed || channel->count == channel->capacity) {\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("        LeaveCriticalSection(&channel->lock);\n");
    out.push_str("#else\n");
    out.push_str("        pthread_mutex_unlock(&channel->lock);\n");
    out.push_str("#endif\n");
    out.push_str("        return false;\n");
    out.push_str("    }\n");
    out.push_str("    memcpy(channel->buffer + (channel->tail * channel->element_size), value, channel->element_size);\n");
    out.push_str("    channel->tail = (channel->tail + 1) % channel->capacity;\n");
    out.push_str("    channel->count += 1;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str(
        "    if (channel->waiting_receivers) WakeConditionVariable(&channel->not_empty);\n",
    );
    out.push_str("    LeaveCriticalSection(&channel->lock);\n");
    out.push_str("#else\n");
    out.push_str("    if (channel->waiting_receivers) pthread_cond_signal(&channel->not_empty);\n");
    out.push_str("    pthread_mutex_unlock(&channel->lock);\n");
    out.push_str("#endif\n");
    out.push_str("    return true;\n");
    out.push_str("}\n\n");
    out.push_str("static bool sk_channel_close(SkChannel *channel) {\n");
    out.push_str("    if (!channel) return false;\n");
    out.push_str("    bool changed = false;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    EnterCriticalSection(&channel->lock);\n");
    out.push_str("    changed = !channel->closed;\n");
    out.push_str("    if (changed) {\n");
    out.push_str("        channel->closed = true;\n");
    out.push_str("        WakeAllConditionVariable(&channel->not_empty);\n");
    out.push_str("        WakeAllConditionVariable(&channel->not_full);\n");
    out.push_str("    }\n");
    out.push_str("    LeaveCriticalSection(&channel->lock);\n");
    out.push_str("#else\n");
    out.push_str("    if (pthread_mutex_lock(&channel->lock) != 0) sk_channel_panic(\"SC-RT-313\", \"channel close lock failed\");\n");
    out.push_str("    changed = !channel->closed;\n");
    out.push_str("    if (changed) {\n");
    out.push_str("        channel->closed = true;\n");
    out.push_str("        pthread_cond_broadcast(&channel->not_empty);\n");
    out.push_str("        pthread_cond_broadcast(&channel->not_full);\n");
    out.push_str("    }\n");
    out.push_str("    if (pthread_mutex_unlock(&channel->lock) != 0) sk_channel_panic(\"SC-RT-313\", \"channel close unlock failed\");\n");
    out.push_str("#endif\n");
    out.push_str("    return changed;\n");
    out.push_str("}\n\n");
    out.push_str("static void sk_channel_destroy(SkChannel *channel) {\n");
    out.push_str("    if (!channel) return;\n");
    if leased {
        out.push_str("#ifdef _WIN32\n    EnterCriticalSection(&channel->lock);\n#else\n    if (pthread_mutex_lock(&channel->lock)) sk_channel_panic(\"SC-RT-313\",\"channel lease lock failed\");\n#endif\n    bool last = --channel->references == 0;\n#ifdef _WIN32\n    LeaveCriticalSection(&channel->lock);\n#else\n    if (pthread_mutex_unlock(&channel->lock)) sk_channel_panic(\"SC-RT-313\",\"channel lease unlock failed\");\n#endif\n    if (!last) return;\n");
    }
    out.push_str("    if (channel->drop_value) {\n        while (channel->count) {\n            channel->drop_value(channel->buffer + channel->head * channel->element_size);\n            channel->head = (channel->head + 1) % channel->capacity;\n            --channel->count;\n        }\n    }\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    DeleteCriticalSection(&channel->lock);\n");
    out.push_str("#else\n");
    out.push_str("    if (pthread_cond_destroy(&channel->not_empty) != 0 || pthread_cond_destroy(&channel->not_full) != 0 || pthread_mutex_destroy(&channel->lock) != 0) sk_channel_panic(\"SC-RT-313\", \"channel synchronization teardown failed\");\n");
    out.push_str("#endif\n");
    out.push_str("    free(channel->buffer);\n");
    out.push_str("    free(channel);\n");
    out.push_str("}\n\n");
    out.push_str("static SkChannel* sk_channel_move(SkChannel **source) {\n");
    out.push_str("    if (!source) return NULL;\n");
    out.push_str("    SkChannel *result = *source;\n");
    out.push_str("    *source = NULL;\n");
    out.push_str("    return result;\n");
    out.push_str("}\n\n");
    if leased {
        out.push_str("static bool sk_channel_retain(SkChannel *channel) {\n    if (!channel) return false;\n#ifdef _WIN32\n    EnterCriticalSection(&channel->lock);\n#else\n    if (pthread_mutex_lock(&channel->lock)) sk_channel_panic(\"SC-RT-313\",\"channel lease lock failed\");\n#endif\n    bool ok = channel->references && channel->references != SIZE_MAX;\n    if (ok) ++channel->references;\n#ifdef _WIN32\n    LeaveCriticalSection(&channel->lock);\n#else\n    if (pthread_mutex_unlock(&channel->lock)) sk_channel_panic(\"SC-RT-313\",\"channel lease unlock failed\");\n#endif\n    return ok;\n}\n");
    }
}
