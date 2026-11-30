//! Shared monotonic time and delay runtime, including ESP-IDF.
use super::CTarget;

pub(super) fn emit_time_runtime(out: &mut String, target: CTarget) {
    if target == CTarget::EspIdf {
        emit_esp_idf_time_runtime(out);
        return;
    }
    out.push_str("static void sk_time_panic(const char *message) {\n");
    out.push_str("    fprintf(stderr, \"Skadi time runtime error [SC-RT-320]: %s\\n\", message ? message : \"unknown\");\n");
    out.push_str("    abort();\n");
    out.push_str("}\n\n");
    out.push_str("static int64_t sk_time_now(void) {\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    LARGE_INTEGER frequency;\n");
    out.push_str("    LARGE_INTEGER counter;\n");
    out.push_str("    if (!QueryPerformanceFrequency(&frequency) || frequency.QuadPart <= 0) sk_time_panic(\"monotonic clock frequency query failed\");\n");
    out.push_str("    if (!QueryPerformanceCounter(&counter)) sk_time_panic(\"monotonic clock query failed\");\n");
    out.push_str("    return (int64_t)(((long double)counter.QuadPart * 1000000000.0L) / (long double)frequency.QuadPart);\n");
    out.push_str("#else\n");
    out.push_str("    struct timespec value;\n");
    out.push_str("    if (clock_gettime(CLOCK_MONOTONIC, &value) != 0) sk_time_panic(\"monotonic clock query failed\");\n");
    out.push_str("    return ((int64_t)value.tv_sec * 1000000000LL) + (int64_t)value.tv_nsec;\n");
    out.push_str("#endif\n");
    out.push_str("}\n\n");
    out.push_str("static int64_t sk_time_elapsed(int64_t started_at) {\n");
    out.push_str("    int64_t finished_at = sk_time_now();\n");
    out.push_str("    if (started_at < 0 && finished_at > INT64_MAX + started_at) sk_time_panic(\"elapsed duration overflow\");\n");
    out.push_str("    return finished_at >= started_at ? finished_at - started_at : 0;\n");
    out.push_str("}\n\n");
    out.push_str("static int64_t sk_time_sleep(int64_t duration_ns) {\n");
    out.push_str("    if (duration_ns <= 0) return 0;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    uint64_t remaining_ms = ((uint64_t)duration_ns + 999999ULL) / 1000000ULL;\n");
    out.push_str("    while (remaining_ms > 0) {\n");
    out.push_str("        DWORD chunk = remaining_ms > 0xFFFFFFFEULL ? 0xFFFFFFFEUL : (DWORD)remaining_ms;\n");
    out.push_str("        Sleep(chunk);\n");
    out.push_str("        remaining_ms -= chunk;\n");
    out.push_str("    }\n");
    out.push_str("#else\n");
    out.push_str("    struct timespec request;\n");
    out.push_str("    request.tv_sec = (time_t)(duration_ns / 1000000000LL);\n");
    out.push_str("    request.tv_nsec = (long)(duration_ns % 1000000000LL);\n");
    out.push_str("    while (nanosleep(&request, &request) != 0) {\n");
    out.push_str("        if (errno != EINTR) sk_time_panic(\"sleep failed\");\n");
    out.push_str("    }\n");
    out.push_str("#endif\n");
    out.push_str("    return 0;\n");
    out.push_str("}\n\n");
}

fn emit_esp_idf_time_runtime(out: &mut String) {
    out.push_str(
        r#"static void sk_time_panic(const char *message) {
    fprintf(stderr, "Skadi time runtime error [SC-RT-320]: %s\n", message ? message : "unknown");
    abort();
}

static int64_t sk_time_now(void) {
    return esp_timer_get_time() * 1000LL;
}

static int64_t sk_time_elapsed(int64_t started_at) {
    int64_t finished_at = sk_time_now();
    if (started_at < 0 && finished_at > INT64_MAX + started_at) sk_time_panic("elapsed duration overflow");
    return finished_at >= started_at ? finished_at - started_at : 0;
}

static int64_t sk_time_sleep(int64_t duration_ns) {
    if (duration_ns <= 0) return 0;
    int64_t started_at = sk_time_now();
    for (;;) {
        int64_t spent = sk_time_elapsed(started_at);
        if (spent >= duration_ns) break;
        uint64_t millis = ((uint64_t)(duration_ns - spent) + 999999ULL) / 1000000ULL;
        uint64_t wanted_ticks = (millis * configTICK_RATE_HZ + 999ULL) / 1000ULL;
        TickType_t ticks = wanted_ticks >= portMAX_DELAY ? portMAX_DELAY - 1 : (TickType_t)wanted_ticks;
        if (ticks == 0) ticks = 1;
        // FreeRTOS may wake before the requested duration at the next tick boundary.
        vTaskDelay(ticks);
    }
    return 0;
}

"#,
    );
}
