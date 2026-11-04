#include <stdatomic.h>
#ifndef _WIN32
#include <sched.h>
#endif

enum { AUDIT_WORK = 4000, AUDIT_STEP = 64, AUDIT_MAX_WORKERS = 8 };
typedef struct {
    SkChannel *queue;
    atomic_int ready;
    atomic_bool start;
    int count, producers;
    int64_t timeout;
    bool text;
} AuditQueue;
typedef struct {
    AuditQueue *shared;
    int index;
    size_t count;
    SkInt *received;
    uint64_t latency[(AUDIT_WORK + AUDIT_STEP - 1) / AUDIT_STEP];
} AuditWorker;

static void audit_check(bool ok, const char *message) {
    if (!ok) { fprintf(stderr, "channel audit: %s\n", message); exit(2); }
}

static void audit_yield(void) {
#ifdef _WIN32
    SwitchToThread();
#else
    sched_yield();
#endif
}

static uint64_t audit_clock(void) {
#ifdef _WIN32
    LARGE_INTEGER ticks;
    QueryPerformanceCounter(&ticks);
    return (uint64_t)ticks.QuadPart;
#else
    struct timespec ticks;
    clock_gettime(CLOCK_MONOTONIC, &ticks);
    return (uint64_t)ticks.tv_sec * UINT64_C(1000000000) + (uint64_t)ticks.tv_nsec;
#endif
}

static void audit_worker(SkTask *task, void *opaque) {
    (void)task;
    AuditWorker *worker = opaque;
    AuditQueue *shared = worker->shared;
    bool producer = worker->index < shared->producers;
    SkUnicodeTextBinding text = sk_unicode_binding_empty(NULL);
    if (producer && shared->text) {
        const unsigned char payload[] =
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        audit_check(sk_unicode_binding_assign_utf8(&text, payload, 64, SIZE_MAX, NULL), "seed Text");
    }
    atomic_fetch_add(&shared->ready, 1);
    while (!atomic_load(&shared->start)) audit_yield();
    if (producer) {
        for (int i = 0; i < shared->count; ++i) {
            bool sample = i % AUDIT_STEP == 0;
            uint64_t began = sample ? audit_clock() : 0;
            int64_t status;
            if (shared->text) {
                status = sk_channel_send_for_unicode_text(shared->queue, text.value, shared->timeout);
            } else {
                SkInt item = worker->index * shared->count + i;
                status = sk_channel_send_raw(shared->queue, &item, shared->timeout);
            }
            if (sample) worker->latency[i / AUDIT_STEP] = audit_clock() - began;
            audit_check(status == SK_CHANNEL_OK, "send under load");
        }
    } else {
        for (;;) {
            SkInt item = 0;
            int64_t status = shared->text
                ? sk_channel_receive_unicode_text(shared->queue, &text, shared->timeout)
                : sk_channel_receive_raw(shared->queue, &item, shared->timeout);
            if (status == SK_CHANNEL_CLOSED) break;
            audit_check(status == SK_CHANNEL_OK, "receive under load");
            audit_check(worker->count < (size_t)(shared->count * shared->producers), "excess receives");
            if (shared->text) {
                SkUtf8View view = sk_unicode_text_view(text.value);
                audit_check(view.info.bytes == 64 && view.data[0] == '0' && view.data[63] == 'f', "Text payload");
            } else {
                worker->received[worker->count] = item;
            }
            ++worker->count;
        }
    }
    sk_unicode_binding_drop(&text);
}

static int audit_compare(const void *a, const void *b) {
    uint64_t x = *(const uint64_t*)a, y = *(const uint64_t*)b;
    return (x > y) - (x < y);
}

static void audit_serial(int count, int run, double ns_per_tick) {
    int code;
    SkChannel *queue = sk_unicode_channel_create_typed(7, sizeof(SkInt), NULL, &code);
    audit_check(queue && !code, "serial queue creation");
    uint64_t began = audit_clock();
    for (SkInt i = 0; i < count; ++i) {
        SkInt item = -1;
        bool sent = (i & 1) ? sk_channel_try_send_raw(queue, &i)
                            : sk_channel_send_raw(queue, &i, 0) == SK_CHANNEL_OK;
        audit_check(sent, "serial send");
        audit_check(sk_channel_receive_raw(queue, &item, 0) == SK_CHANNEL_OK && item == i,
                    "serial receive");
    }
    uint64_t elapsed = audit_clock() - began;
#ifdef SK_CHANNEL_AUDIT_CONTRACT
    audit_check(!queue->audit_signals[0] && !queue->audit_signals[1], "signal without waiters");
#endif
    if (run >= 0) {
        printf("0,0,7,int,serial,%d,%d,%.0f,0,0,0", run, count, elapsed * ns_per_tick);
#ifdef SK_CHANNEL_AUDIT_PROBE
        printf(",0,0,%llu,%llu,%llu,%llu",
               (unsigned long long)queue->audit_signals[0], (unsigned long long)queue->audit_signals[1],
               (unsigned long long)queue->audit_idle[0], (unsigned long long)queue->audit_idle[1]);
#endif
        puts("");
    }
    sk_channel_destroy(queue);
}

static void audit_case(int producers, int consumers, int capacity, int64_t timeout,
                       bool text, int count, int run, double ns_per_tick) {
    int code;
    SkChannel *queue = text ? sk_unicode_channel_create(capacity, &code)
        : sk_unicode_channel_create_typed(capacity, sizeof(SkInt), NULL, &code);
    audit_check(queue && !code, "queue creation");
    AuditQueue shared = {.queue=queue,.count=count,.producers=producers,.timeout=timeout,.text=text};
    atomic_init(&shared.ready, 0);
    atomic_init(&shared.start, false);
    AuditWorker workers[AUDIT_MAX_WORKERS] = {0};
    SkTask tasks[AUDIT_MAX_WORKERS] = {0};
    size_t total = (size_t)(producers * count);
    for (int i = 0; i < producers + consumers; ++i) {
        workers[i].shared = &shared;
        workers[i].index = i;
        if (i >= producers && !text) {
            workers[i].received = malloc(total * sizeof(SkInt));
            audit_check(workers[i].received != NULL, "receiver check buffer");
        }
        audit_check(sk_task_start(&tasks[i], audit_worker, &workers[i]), "task start");
    }
    while (atomic_load(&shared.ready) != producers + consumers) audit_yield();
    uint64_t began = audit_clock();
    atomic_store(&shared.start, true);
    for (int i = 0; i < producers; ++i) sk_task_join(&tasks[i]);
    audit_check(sk_channel_close(queue), "close after producers");
    for (int i = producers; i < producers + consumers; ++i) sk_task_join(&tasks[i]);
    uint64_t elapsed = audit_clock() - began;

    size_t delivered = 0;
    unsigned char *seen = text ? NULL : calloc(total, 1);
    audit_check(text || seen != NULL, "seen buffer");
    for (int i = producers; i < producers + consumers; ++i) {
        AuditWorker *worker = &workers[i];
        delivered += worker->count;
        if (!text) for (size_t j = 0; j < worker->count; ++j) {
            SkInt item = worker->received[j];
            audit_check(item >= 0 && (size_t)item < total && !seen[item], "duplicate or invalid item");
            seen[item] = 1;
        }
        free(worker->received);
    }
    free(seen);
    audit_check(delivered == total && queue->count == 0, "lost items");
    uint64_t samples[AUDIT_MAX_WORKERS * ((AUDIT_WORK + AUDIT_STEP - 1) / AUDIT_STEP)];
    size_t samples_count = 0;
    for (int i = 0; i < producers; ++i)
        for (int j = 0; j < count; j += AUDIT_STEP)
            samples[samples_count++] = workers[i].latency[j / AUDIT_STEP];
    qsort(samples, samples_count, sizeof(*samples), audit_compare);
    if (run >= 0) {
        printf("%d,%d,%d,%s,%s,%d,%llu,%.0f,%.0f,%.0f,%.0f",
               producers, consumers, capacity, text ? "text" : "int",
               timeout > 0 ? "timed" : "blocking", run, (unsigned long long)total,
               elapsed * ns_per_tick, samples[(samples_count-1)*50/100] * ns_per_tick,
               samples[(samples_count-1)*95/100] * ns_per_tick,
               samples[(samples_count-1)*99/100] * ns_per_tick);
#ifdef SK_CHANNEL_AUDIT_PROBE
        audit_check(!queue->audit_waiting[0] && !queue->audit_waiting[1], "stale wait");
        printf(",%llu,%llu,%llu,%llu,%llu,%llu",
               (unsigned long long)queue->audit_waits[1], (unsigned long long)queue->audit_waits[0],
               (unsigned long long)queue->audit_signals[0], (unsigned long long)queue->audit_signals[1],
               (unsigned long long)queue->audit_idle[0], (unsigned long long)queue->audit_idle[1]);
#endif
        puts("");
    }
    sk_channel_destroy(queue);
}

#ifdef SK_CHANNEL_AUDIT_CONTRACT
typedef struct {
    SkChannel *queue;
    bool send;
    SkInt value;
    SkChannelStatus status;
} AuditWaiter;

static void audit_wait_once(SkTask *task, void *opaque) {
    (void)task;
    AuditWaiter *waiter = opaque;
    waiter->status = waiter->send
        ? sk_channel_send_raw(waiter->queue, &waiter->value, -1)
        : sk_channel_receive_raw(waiter->queue, &waiter->value, -1);
}

static void audit_await(SkChannel *queue, size_t side, size_t expected) {
    for (;;) {
#ifdef _WIN32
        EnterCriticalSection(&queue->lock);
#else
        audit_check(!pthread_mutex_lock(&queue->lock), "waiter observer lock");
#endif
        size_t waiting = queue->audit_waiting[side];
#ifdef _WIN32
        LeaveCriticalSection(&queue->lock);
#else
        audit_check(!pthread_mutex_unlock(&queue->lock), "waiter observer unlock");
#endif
        if (waiting == expected) return;
        audit_yield();
    }
}

static void audit_parked(bool send) {
    int code;
    SkChannel *queue = sk_unicode_channel_create_typed(1, sizeof(SkInt), NULL, &code);
    audit_check(queue && !code, "parked queue creation");
    SkInt item = 99;
    if (send) audit_check(sk_channel_try_send_raw(queue, &item), "fill before parking");
    AuditWaiter waiters[4];
    SkTask tasks[4] = {0};
    for (int i = 0; i < 4; ++i) {
        waiters[i] = (AuditWaiter){queue, send, i, SK_CHANNEL_OK};
        audit_check(sk_task_start(&tasks[i], audit_wait_once, &waiters[i]), "park task");
    }
    audit_await(queue, send, 4);
    sk_task_request_stop(&tasks[0]);
    sk_task_join(&tasks[0]);
    audit_check(waiters[0].status == SK_CHANNEL_CANCELLED, "cancel one parked task");
    audit_await(queue, send, 3);
    if (send) {
        audit_check(sk_channel_receive_raw(queue, &item, 0) == SK_CHANNEL_OK && item == 99,
                    "free one slot");
    } else {
        // try_send may transiently lose the mutex to a waiter returning from cancellation wakeup.
        while (!sk_channel_try_send_raw(queue, &item)) audit_yield();
    }
    audit_await(queue, send, 2);
    audit_check(sk_channel_close(queue), "close with multiple waiters");
    int success = 0, closed = 0;
    for (int i = 1; i < 4; ++i) {
        sk_task_join(&tasks[i]);
        if (waiters[i].status == SK_CHANNEL_OK) {
            ++success;
            if (send) {
                audit_check(sk_channel_receive_raw(queue, &item, 0) == SK_CHANNEL_OK && item == i,
                            "drain after close");
            } else {
                audit_check(waiters[i].value == 99, "parked receiver payload");
            }
        } else if (waiters[i].status == SK_CHANNEL_CLOSED) {
            ++closed;
        }
    }
    audit_check(success == 1 && closed == 2, "one success and two close notifications");
    audit_check(sk_channel_receive_raw(queue, &item, 0) == SK_CHANNEL_CLOSED, "empty closed queue");
    audit_check(!queue->audit_waiting[0] && !queue->audit_waiting[1], "stale observed wait");
    audit_check(!queue->waiting_receivers && !queue->waiting_senders, "stale channel waiter");
    sk_channel_destroy(queue);
}

static void audit_timeouts(void) {
    int code;
    SkChannel *queue = sk_unicode_channel_create_typed(1, sizeof(SkInt), NULL, &code);
    audit_check(queue && !code, "timeout queue creation");
    SkInt item = 99;
    audit_check(sk_channel_receive_raw(queue, &item, 0) == SK_CHANNEL_TIMED_OUT, "empty zero timeout");
    audit_check(sk_channel_receive_raw(queue, &item, 1000000) == SK_CHANNEL_TIMED_OUT, "empty timed wait");
    audit_check(item == 99 && queue->audit_waits[0] > 0, "receive preserves destination");
    audit_check(sk_channel_try_send_raw(queue, &item), "fill timeout queue");
    audit_check(sk_channel_send_raw(queue, &item, 0) == SK_CHANNEL_TIMED_OUT, "full zero timeout");
    audit_check(sk_channel_send_raw(queue, &item, 1000000) == SK_CHANNEL_TIMED_OUT, "full timed wait");
    audit_check(queue->count == 1 && queue->audit_waits[1] > 0, "send does not publish");
    audit_check(!queue->waiting_receivers && !queue->waiting_senders, "timeout cleared waiters");
    audit_check(!queue->audit_signals[0] && !queue->audit_signals[1], "timeout did not signal");
    sk_channel_destroy(queue);
}
#endif

bool audit_channels(void) {
#ifdef SK_CHANNEL_AUDIT_CONTRACT
    audit_serial(257, -1, 1.0);
    audit_case(4, 4, 1, -1, false, 128, -1, 1.0);
    audit_case(4, 4, 7, INT64_C(2000000000), false, 256, -1, 1.0);
    audit_case(4, 4, 64, -1, true, 256, -1, 1.0);
    audit_parked(false);
    audit_parked(true);
    audit_timeouts();
#else
    double ns_per_tick = 1.0;
#ifdef _WIN32
    LARGE_INTEGER frequency;
    audit_check(QueryPerformanceFrequency(&frequency), "clock frequency");
    ns_per_tick = 1e9 / frequency.QuadPart;
#endif
    printf("producers,consumers,capacity,payload,mode,run,messages,elapsed_ns,send_p50_ns,send_p95_ns,send_p99_ns");
#ifdef SK_CHANNEL_AUDIT_PROBE
    printf(",send_waits,recv_waits,data_signals,space_signals,idle_data_signals,idle_space_signals");
#endif
    puts("");
    for (int run = -1; run < 5; ++run) audit_serial(300000, run, ns_per_tick);
    const int cases[][5] = {
        {1,1,64,0,0}, {4,1,64,0,0}, {4,4,1,0,0}, {4,4,7,0,0},
        {4,4,64,0,0}, {4,4,256,0,0}, {4,4,64,0,1}, {4,4,64,1,0}
    };
    for (size_t i = 0; i < sizeof(cases) / sizeof(cases[0]); ++i) {
        const int *c = cases[i];
        for (int run = -1; run < 5; ++run)
            audit_case(c[0], c[1], c[2], c[3] ? INT64_C(2000000000) : -1,
                       c[4], AUDIT_WORK, run, ns_per_tick);
    }
#endif
    return true;
}
