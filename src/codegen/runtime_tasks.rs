//! Shared platform task runtime; payload envelopes remain in the lowering layer.
use super::{CTarget, CodegenOptions};

pub(super) fn emit_task_runtime(out: &mut String, options: CodegenOptions) {
    if options.target == CTarget::EspIdf {
        emit_esp_idf_task_runtime(out, false);
    } else {
        emit_desktop_task_runtime(out);
    }
}

pub(super) fn emit_unicode_task_runtime(out: &mut String, options: CodegenOptions) {
    if options.target == CTarget::EspIdf {
        emit_esp_idf_task_runtime(out, true);
    } else {
        emit_desktop_task_runtime(out);
    }
}

fn emit_esp_idf_task_runtime(out: &mut String, safe_reclaim: bool) {
    out.push_str(
        r#"typedef TaskHandle_t SkPlatformThread;

typedef struct SkTask SkTask;
typedef void (*SkTaskEntry)(SkTask *task, void *context);
typedef void (*SkTaskWake)(void *context);

struct SkTask {
    SkPlatformThread thread;
    void *context;
    bool started;
    bool joined;
    volatile bool stop_requested;
    volatile bool completed;
    size_t active_controls;
    SemaphoreHandle_t completion;
    portMUX_TYPE lock;
    void *wait_context;
    SkTaskWake wake_wait;
#if SKADI_STATIC_RUNTIME
    StaticTask_t task_buffer;
    StaticSemaphore_t completion_buffer;
    StackType_t stack[SKADI_TASK_STACK_BYTES] __attribute__((aligned(portBYTE_ALIGNMENT)));
    SkTaskEntry entry;
#endif
};

static SK_THREAD_LOCAL SkTask *sk_current_task = NULL;
static SK_THREAD_LOCAL bool sk_operation_timed_out_state = false;

static bool sk_operation_timed_out(void) {
    return sk_operation_timed_out_state;
}

#if !SKADI_STATIC_RUNTIME
typedef struct {
    SkTask *task;
    SkTaskEntry entry;
} SkTaskLaunch;
#endif

static void sk_task_panic(const char *code, const char *message) {
    fprintf(stderr, "Runtime error: [%s] %s\n", code, message);
    abort();
}
"#,
    );
    if safe_reclaim {
        // ESP-IDF defers TCB/stack cleanup if deletion catches a task on another core.
        out.push_str("\nstatic void sk_task_delete_completed(SkTask *task) {\n    while (eTaskGetState(task->thread) != eSuspended) vTaskDelay(1);\n    vTaskDelete(task->thread);\n    task->thread = NULL;\n}\n");
    }
    out.push_str(r#"
static void sk_task_platform_entry(void *raw) {
#if SKADI_STATIC_RUNTIME
    SkTask *task = (SkTask*)raw;
    SkTaskEntry entry = task->entry;
#else
    SkTaskLaunch *launch = (SkTaskLaunch*)raw;
    SkTask *task = launch->task;
    SkTaskEntry entry = launch->entry;
    free(launch);
#endif
    sk_current_task = task;
    entry(task, task->context);
    taskENTER_CRITICAL(&task->lock);
    task->completed = true;
    taskEXIT_CRITICAL(&task->lock);
    for (;;) {
        taskENTER_CRITICAL(&task->lock);
        bool controls_finished = task->active_controls == 0;
        taskEXIT_CRITICAL(&task->lock);
        if (controls_finished) break;
        taskYIELD();
    }
    xSemaphoreGive(task->completion);
    sk_current_task = NULL;
    vTaskSuspend(NULL);
}

static bool sk_task_start(SkTask *task, SkTaskEntry entry, void *context) {
    if (!task || !entry || !context) return false;
    memset(task, 0, sizeof(*task));
    task->context = context;
    task->lock = (portMUX_TYPE)portMUX_INITIALIZER_UNLOCKED;
#if SKADI_STATIC_RUNTIME
    task->completion = xSemaphoreCreateBinaryStatic(&task->completion_buffer);
    task->entry = entry;
#else
    task->completion = xSemaphoreCreateBinary();
#endif
    if (!task->completion) return false;
#if SKADI_STATIC_RUNTIME
    task->thread = xTaskCreateStaticPinnedToCore(
        sk_task_platform_entry,
        "skadi-task",
        SKADI_TASK_STACK_BYTES,
        task,
        SKADI_TASK_PRIORITY,
        task->stack,
        &task->task_buffer,
        SKADI_TASK_CORE
    );
    if (!task->thread) { task->completion = NULL; return false; }
#else
    SkTaskLaunch *launch = (SkTaskLaunch*)malloc(sizeof(SkTaskLaunch));
    if (!launch) { vSemaphoreDelete(task->completion); task->completion = NULL; return false; }
    launch->task = task;
    launch->entry = entry;
    BaseType_t created = xTaskCreatePinnedToCore(
        sk_task_platform_entry,
        "skadi-task",
        SKADI_TASK_STACK_BYTES,
        launch,
        SKADI_TASK_PRIORITY,
        &task->thread,
        SKADI_TASK_CORE
    );
    if (created != pdPASS) {
        free(launch);
        vSemaphoreDelete(task->completion);
        task->completion = NULL;
        return false;
    }
#endif
    task->started = true;
    return true;
}

static void sk_task_request_stop(SkTask *task) {
    if (!task || !task->started || task->joined) sk_task_panic("SC-RT-303", "invalid task state at stop");
    taskENTER_CRITICAL(&task->lock);
    task->stop_requested = true;
    TaskHandle_t thread = task->thread;
    bool should_abort = !task->completed && thread != NULL;
    if (should_abort) task->active_controls += 1;
    taskEXIT_CRITICAL(&task->lock);
    if (should_abort) {
        xTaskAbortDelay(thread);
        taskENTER_CRITICAL(&task->lock);
        task->active_controls -= 1;
        taskEXIT_CRITICAL(&task->lock);
    }
}

static bool sk_task_register_wait(void *context, SkTaskWake wake_wait) {
    SkTask *task = sk_current_task;
    if (!task) return true;
    taskENTER_CRITICAL(&task->lock);
    bool registered = !task->stop_requested;
    if (registered) { task->wait_context = context; task->wake_wait = wake_wait; }
    taskEXIT_CRITICAL(&task->lock);
    return registered;
}

static bool sk_task_finish_wait(void *context) {
    SkTask *task = sk_current_task;
    if (!task) return true;
    taskENTER_CRITICAL(&task->lock);
    bool active = !task->stop_requested;
    if (task->wait_context == context) { task->wait_context = NULL; task->wake_wait = NULL; }
    taskEXIT_CRITICAL(&task->lock);
    return active;
}

static bool sk_task_is_stopping(void) {
    SkTask *task = sk_current_task;
    if (!task) sk_task_panic("SC-RT-303", "stopping evaluated outside task context");
    taskENTER_CRITICAL(&task->lock);
    bool requested = task->stop_requested;
    taskEXIT_CRITICAL(&task->lock);
    return requested;
}

static void sk_task_join(SkTask *task) {
    if (!task || !task->started || task->joined) sk_task_panic("SC-RT-303", "invalid task state at wait");
    if (xSemaphoreTake(task->completion, portMAX_DELAY) != pdTRUE)
        sk_task_panic("SC-RT-302", "task join failed");
"#);
    if safe_reclaim {
        out.push_str("    sk_task_delete_completed(task);\n");
    } else {
        out.push_str("    vTaskDelete(task->thread);\n    task->thread = NULL;\n");
    }
    out.push_str(r#"#if !SKADI_STATIC_RUNTIME
    vSemaphoreDelete(task->completion);
#endif
    task->completion = NULL;
    task->joined = true;
}

static bool sk_task_join_for(SkTask *task, int64_t timeout_ns) {
    if (!task || !task->started || task->joined) sk_task_panic("SC-RT-303", "invalid task state at timed wait");
    if (timeout_ns < 0) timeout_ns = 0;
    uint64_t millis = ((uint64_t)timeout_ns + 999999ULL) / 1000000ULL;
    TickType_t ticks = timeout_ns == 0 ? 0 : pdMS_TO_TICKS(millis);
    if (timeout_ns > 0 && ticks == 0) ticks = 1;
    if (xSemaphoreTake(task->completion, ticks) != pdTRUE) return false;
"#);
    if safe_reclaim {
        out.push_str("    sk_task_delete_completed(task);\n");
    } else {
        out.push_str("    vTaskDelete(task->thread);\n    task->thread = NULL;\n");
    }
    out.push_str(r#"#if !SKADI_STATIC_RUNTIME
    vSemaphoreDelete(task->completion);
#endif
    task->completion = NULL;
    task->joined = true;
    return true;
}

static void sk_task_release_context(SkTask *task) {
    if (!task || !task->joined || !task->context) sk_task_panic("SC-RT-303", "invalid task state at context release");
#if !SKADI_STATIC_RUNTIME
    free(task->context);
#endif
    task->context = NULL;
}

"#,
    );
}

fn emit_desktop_task_runtime(out: &mut String) {
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("typedef HANDLE SkPlatformThread;\n");
    out.push_str("#else\n");
    out.push_str("typedef pthread_t SkPlatformThread;\n");
    out.push_str("#endif\n\n");
    out.push_str("typedef struct SkTask SkTask;\n");
    out.push_str("typedef void (*SkTaskEntry)(SkTask *task, void *context);\n\n");
    out.push_str("typedef void (*SkTaskWake)(void *context);\n\n");
    out.push_str("struct SkTask {\n");
    out.push_str("    SkPlatformThread thread;\n");
    out.push_str("    void *context;\n");
    out.push_str("    bool started;\n");
    out.push_str("    bool joined;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    CRITICAL_SECTION stop_lock;\n");
    out.push_str("    volatile LONG stop_requested;\n");
    out.push_str("#else\n");
    out.push_str("    pthread_mutex_t stop_mutex;\n");
    out.push_str("    pthread_cond_t completed_cv;\n");
    out.push_str("    bool stop_requested;\n");
    out.push_str("    bool completed;\n");
    out.push_str("#endif\n");
    out.push_str("    void *wait_context;\n");
    out.push_str("    SkTaskWake wake_wait;\n");
    out.push_str("};\n\n");
    out.push_str("static SK_THREAD_LOCAL SkTask *sk_current_task = NULL;\n");
    out.push_str("static SK_THREAD_LOCAL bool sk_operation_timed_out_state = false;\n\n");
    out.push_str("static bool sk_operation_timed_out(void) {\n");
    out.push_str("    return sk_operation_timed_out_state;\n");
    out.push_str("}\n\n");
    out.push_str("typedef struct {\n");
    out.push_str("    SkTask *task;\n");
    out.push_str("    SkTaskEntry entry;\n");
    out.push_str("} SkTaskLaunch;\n\n");
    out.push_str("static void sk_task_panic(const char *code, const char *message);\n\n");
    out.push_str("static void sk_task_mark_completed(SkTask *task) {\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    (void)task;\n");
    out.push_str("#else\n");
    out.push_str("    if (pthread_mutex_lock(&task->stop_mutex) != 0) sk_task_panic(\"SC-RT-305\", \"task completion synchronization failed\");\n");
    out.push_str("    task->completed = true;\n");
    out.push_str("    if (pthread_cond_broadcast(&task->completed_cv) != 0) sk_task_panic(\"SC-RT-305\", \"task completion notification failed\");\n");
    out.push_str("    if (pthread_mutex_unlock(&task->stop_mutex) != 0) sk_task_panic(\"SC-RT-305\", \"task completion synchronization failed\");\n");
    out.push_str("#endif\n");
    out.push_str("}\n\n");
    out.push_str("static void sk_task_panic(const char *code, const char *message) {\n");
    out.push_str("    fprintf(stderr, \"Runtime error: [%s] %s\\n\", code, message);\n");
    out.push_str("    exit(1);\n");
    out.push_str("}\n\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("static DWORD WINAPI sk_task_platform_entry(LPVOID raw) {\n");
    out.push_str("    SkTaskLaunch *launch = (SkTaskLaunch*)raw;\n");
    out.push_str("    SkTask *task = launch->task;\n");
    out.push_str("    SkTaskEntry entry = launch->entry;\n");
    out.push_str("    free(launch);\n");
    out.push_str("    sk_current_task = task;\n");
    out.push_str("    entry(task, task->context);\n");
    out.push_str("    sk_task_mark_completed(task);\n");
    out.push_str("    sk_current_task = NULL;\n");
    out.push_str("    return 0;\n");
    out.push_str("}\n");
    out.push_str("#else\n");
    out.push_str("static void* sk_task_platform_entry(void *raw) {\n");
    out.push_str("    SkTaskLaunch *launch = (SkTaskLaunch*)raw;\n");
    out.push_str("    SkTask *task = launch->task;\n");
    out.push_str("    SkTaskEntry entry = launch->entry;\n");
    out.push_str("    free(launch);\n");
    out.push_str("    sk_current_task = task;\n");
    out.push_str("    entry(task, task->context);\n");
    out.push_str("    sk_task_mark_completed(task);\n");
    out.push_str("    sk_current_task = NULL;\n");
    out.push_str("    return NULL;\n");
    out.push_str("}\n");
    out.push_str("#endif\n\n");
    out.push_str("static bool sk_task_start(SkTask *task, SkTaskEntry entry, void *context) {\n");
    out.push_str("    if (!task || !entry || !context) return false;\n");
    out.push_str("    task->context = context;\n");
    out.push_str("    task->started = false;\n");
    out.push_str("    task->joined = false;\n");
    out.push_str("    task->wait_context = NULL;\n");
    out.push_str("    task->wake_wait = NULL;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    InitializeCriticalSection(&task->stop_lock);\n");
    out.push_str("    task->stop_requested = 0;\n");
    out.push_str("#else\n");
    out.push_str("    task->stop_requested = false;\n");
    out.push_str("    task->completed = false;\n");
    out.push_str("    if (pthread_mutex_init(&task->stop_mutex, NULL) != 0) return false;\n");
    out.push_str("    if (pthread_cond_init(&task->completed_cv, NULL) != 0) { pthread_mutex_destroy(&task->stop_mutex); return false; }\n");
    out.push_str("#endif\n");
    out.push_str("    SkTaskLaunch *launch = (SkTaskLaunch*)malloc(sizeof(SkTaskLaunch));\n");
    out.push_str("    if (!launch) {\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("        DeleteCriticalSection(&task->stop_lock);\n");
    out.push_str("#else\n");
    out.push_str("        pthread_cond_destroy(&task->completed_cv); pthread_mutex_destroy(&task->stop_mutex);\n");
    out.push_str("#endif\n");
    out.push_str("        return false;\n");
    out.push_str("    }\n");
    out.push_str("    launch->task = task;\n");
    out.push_str("    launch->entry = entry;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str(
        "    task->thread = CreateThread(NULL, 0, sk_task_platform_entry, launch, 0, NULL);\n",
    );
    out.push_str("    if (!task->thread) { free(launch); DeleteCriticalSection(&task->stop_lock); return false; }\n");
    out.push_str("#else\n");
    out.push_str("    if (pthread_create(&task->thread, NULL, sk_task_platform_entry, launch) != 0) { free(launch); pthread_cond_destroy(&task->completed_cv); pthread_mutex_destroy(&task->stop_mutex); return false; }\n");
    out.push_str("#endif\n");
    out.push_str("    task->started = true;\n");
    out.push_str("    return true;\n");
    out.push_str("}\n\n");
    out.push_str("static void sk_task_request_stop(SkTask *task) {\n");
    out.push_str("    if (!task || !task->started || task->joined) sk_task_panic(\"SC-RT-303\", \"invalid task state at stop\");\n");
    out.push_str("    void *wait_context = NULL;\n");
    out.push_str("    SkTaskWake wake_wait = NULL;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    EnterCriticalSection(&task->stop_lock);\n");
    out.push_str("    InterlockedExchange(&task->stop_requested, 1);\n");
    out.push_str("    wait_context = task->wait_context;\n");
    out.push_str("    wake_wait = task->wake_wait;\n");
    out.push_str("    LeaveCriticalSection(&task->stop_lock);\n");
    out.push_str("#else\n");
    out.push_str("    if (pthread_mutex_lock(&task->stop_mutex) != 0) sk_task_panic(\"SC-RT-304\", \"task stop synchronization failed\");\n");
    out.push_str("    task->stop_requested = true;\n");
    out.push_str("    wait_context = task->wait_context;\n");
    out.push_str("    wake_wait = task->wake_wait;\n");
    out.push_str("    if (pthread_mutex_unlock(&task->stop_mutex) != 0) sk_task_panic(\"SC-RT-304\", \"task stop synchronization failed\");\n");
    out.push_str("#endif\n");
    out.push_str("    if (wake_wait && wait_context) wake_wait(wait_context);\n");
    out.push_str("}\n\n");
    out.push_str("static bool sk_task_register_wait(void *context, SkTaskWake wake_wait) {\n");
    out.push_str("    SkTask *task = sk_current_task;\n");
    out.push_str("    if (!task) return true;\n");
    out.push_str("    bool registered = false;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    EnterCriticalSection(&task->stop_lock);\n");
    out.push_str("    if (InterlockedCompareExchange(&task->stop_requested, 0, 0) == 0) { task->wait_context = context; task->wake_wait = wake_wait; registered = true; }\n");
    out.push_str("    LeaveCriticalSection(&task->stop_lock);\n");
    out.push_str("#else\n");
    out.push_str("    if (pthread_mutex_lock(&task->stop_mutex) != 0) sk_task_panic(\"SC-RT-304\", \"task wait registration failed\");\n");
    out.push_str("    if (!task->stop_requested) { task->wait_context = context; task->wake_wait = wake_wait; registered = true; }\n");
    out.push_str("    if (pthread_mutex_unlock(&task->stop_mutex) != 0) sk_task_panic(\"SC-RT-304\", \"task wait registration failed\");\n");
    out.push_str("#endif\n");
    out.push_str("    return registered;\n");
    out.push_str("}\n\n");
    out.push_str("static bool sk_task_finish_wait(void *context) {\n");
    out.push_str("    SkTask *task = sk_current_task;\n");
    out.push_str("    if (!task) return true;\n");
    out.push_str("    bool active = true;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    EnterCriticalSection(&task->stop_lock);\n");
    out.push_str("    active = InterlockedCompareExchange(&task->stop_requested, 0, 0) == 0;\n");
    out.push_str("    if (task->wait_context == context) { task->wait_context = NULL; task->wake_wait = NULL; }\n");
    out.push_str("    LeaveCriticalSection(&task->stop_lock);\n");
    out.push_str("#else\n");
    out.push_str("    if (pthread_mutex_lock(&task->stop_mutex) != 0) sk_task_panic(\"SC-RT-304\", \"task wait completion failed\");\n");
    out.push_str("    active = !task->stop_requested;\n");
    out.push_str("    if (task->wait_context == context) { task->wait_context = NULL; task->wake_wait = NULL; }\n");
    out.push_str("    if (pthread_mutex_unlock(&task->stop_mutex) != 0) sk_task_panic(\"SC-RT-304\", \"task wait completion failed\");\n");
    out.push_str("#endif\n");
    out.push_str("    return active;\n");
    out.push_str("}\n\n");
    out.push_str("static bool sk_task_is_stopping(void) {\n");
    out.push_str("    SkTask *task = sk_current_task;\n");
    out.push_str("    if (!task) sk_task_panic(\"SC-RT-303\", \"stopping evaluated outside task context\");\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    return InterlockedCompareExchange(&task->stop_requested, 0, 0) != 0;\n");
    out.push_str("#else\n");
    out.push_str("    if (pthread_mutex_lock(&task->stop_mutex) != 0) sk_task_panic(\"SC-RT-304\", \"task stop synchronization failed\");\n");
    out.push_str("    bool requested = task->stop_requested;\n");
    out.push_str("    if (pthread_mutex_unlock(&task->stop_mutex) != 0) sk_task_panic(\"SC-RT-304\", \"task stop synchronization failed\");\n");
    out.push_str("    return requested;\n");
    out.push_str("#endif\n");
    out.push_str("}\n\n");
    out.push_str("static void sk_task_join(SkTask *task) {\n");
    out.push_str("    if (!task || !task->started || task->joined) sk_task_panic(\"SC-RT-303\", \"invalid task state at wait\");\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    if (WaitForSingleObject(task->thread, INFINITE) != WAIT_OBJECT_0) sk_task_panic(\"SC-RT-302\", \"task join failed\");\n");
    out.push_str("    CloseHandle(task->thread);\n");
    out.push_str("    DeleteCriticalSection(&task->stop_lock);\n");
    out.push_str("#else\n");
    out.push_str("    if (pthread_join(task->thread, NULL) != 0) sk_task_panic(\"SC-RT-302\", \"task join failed\");\n");
    out.push_str("    if (pthread_cond_destroy(&task->completed_cv) != 0) sk_task_panic(\"SC-RT-305\", \"task completion synchronization teardown failed\");\n");
    out.push_str("    if (pthread_mutex_destroy(&task->stop_mutex) != 0) sk_task_panic(\"SC-RT-304\", \"task stop synchronization teardown failed\");\n");
    out.push_str("#endif\n");
    out.push_str("    task->joined = true;\n");
    out.push_str("}\n\n");
    out.push_str("static bool sk_task_join_for(SkTask *task, int64_t timeout_ns) {\n");
    out.push_str("    if (!task || !task->started || task->joined) sk_task_panic(\"SC-RT-303\", \"invalid task state at timed wait\");\n");
    out.push_str("    if (timeout_ns < 0) timeout_ns = 0;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    uint64_t rounded_ms = timeout_ns == 0 ? 0 : ((uint64_t)timeout_ns + 999999ULL) / 1000000ULL;\n");
    out.push_str("    ULONGLONG deadline = GetTickCount64() + rounded_ms;\n");
    out.push_str("    for (;;) {\n");
    out.push_str("        ULONGLONG now = GetTickCount64();\n");
    out.push_str(
        "        uint64_t remaining = now >= deadline ? 0 : (uint64_t)(deadline - now);\n",
    );
    out.push_str("        DWORD timeout_ms = remaining >= (uint64_t)(INFINITE - 1) ? INFINITE - 1 : (DWORD)remaining;\n");
    out.push_str("        DWORD result = WaitForSingleObject(task->thread, timeout_ms);\n");
    out.push_str("        if (result == WAIT_OBJECT_0) break;\n");
    out.push_str(
        "        if (result == WAIT_TIMEOUT && GetTickCount64() >= deadline) return false;\n",
    );
    out.push_str("        if (result != WAIT_TIMEOUT) sk_task_panic(\"SC-RT-302\", \"timed task wait failed\");\n");
    out.push_str("    }\n");
    out.push_str("#else\n");
    out.push_str("    struct timespec deadline;\n");
    out.push_str("    if (clock_gettime(CLOCK_REALTIME, &deadline) != 0) sk_task_panic(\"SC-RT-305\", \"task deadline clock read failed\");\n");
    out.push_str("    deadline.tv_sec += (time_t)(timeout_ns / 1000000000LL);\n");
    out.push_str("    deadline.tv_nsec += (long)(timeout_ns % 1000000000LL);\n");
    out.push_str("    if (deadline.tv_nsec >= 1000000000L) { deadline.tv_sec += 1; deadline.tv_nsec -= 1000000000L; }\n");
    out.push_str("    if (pthread_mutex_lock(&task->stop_mutex) != 0) sk_task_panic(\"SC-RT-305\", \"task completion synchronization failed\");\n");
    out.push_str("    while (!task->completed) {\n");
    out.push_str(
        "        if (timeout_ns == 0) { pthread_mutex_unlock(&task->stop_mutex); return false; }\n",
    );
    out.push_str("        int wait_result = pthread_cond_timedwait(&task->completed_cv, &task->stop_mutex, &deadline);\n");
    out.push_str("        if (wait_result == ETIMEDOUT && !task->completed) { pthread_mutex_unlock(&task->stop_mutex); return false; }\n");
    out.push_str("        if (wait_result != 0 && wait_result != ETIMEDOUT) { pthread_mutex_unlock(&task->stop_mutex); sk_task_panic(\"SC-RT-305\", \"timed task wait failed\"); }\n");
    out.push_str("    }\n");
    out.push_str("    if (pthread_mutex_unlock(&task->stop_mutex) != 0) sk_task_panic(\"SC-RT-305\", \"task completion synchronization failed\");\n");
    out.push_str("#endif\n");
    out.push_str("    sk_task_join(task);\n");
    out.push_str("    return true;\n");
    out.push_str("}\n\n");
    out.push_str("static void sk_task_release_context(SkTask *task) {\n");
    out.push_str("    if (!task || !task->joined || !task->context) sk_task_panic(\"SC-RT-303\", \"invalid task state at context release\");\n");
    out.push_str("    free(task->context);\n");
    out.push_str("    task->context = NULL;\n");
    out.push_str("}\n\n");
}
