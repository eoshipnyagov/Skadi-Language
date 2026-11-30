#include <assert.h>
#if defined(_WIN32)
#include <windows.h>
static SRWLOCK frame_lock = SRWLOCK_INIT;
static CONDITION_VARIABLE frame_changed = CONDITION_VARIABLE_INIT;
static DWORD host_thread;
static void record_host_thread(void) { host_thread = GetCurrentThreadId(); }
static bool is_host_thread(void) { return host_thread == GetCurrentThreadId(); }
static void lock_frames(void) { AcquireSRWLockExclusive(&frame_lock); }
static void unlock_frames(void) { ReleaseSRWLockExclusive(&frame_lock); }
static void wait_for_change(void) {
    if (!SleepConditionVariableSRW(&frame_changed, &frame_lock, INFINITE, 0)) abort();
}
static void notify_frames(void) { WakeAllConditionVariable(&frame_changed); }
#else
#include <pthread.h>
static pthread_mutex_t frame_lock = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t frame_changed = PTHREAD_COND_INITIALIZER;
static pthread_t host_thread;
static void record_host_thread(void) { host_thread = pthread_self(); }
static bool is_host_thread(void) { return pthread_equal(host_thread, pthread_self()) != 0; }
static void lock_frames(void) { if (pthread_mutex_lock(&frame_lock)) abort(); }
static void unlock_frames(void) { if (pthread_mutex_unlock(&frame_lock)) abort(); }
static void wait_for_change(void) {
    if (pthread_cond_wait(&frame_changed, &frame_lock)) abort();
}
static void notify_frames(void) { if (pthread_cond_broadcast(&frame_changed)) abort(); }
#endif

enum { no_frame = -1 };
static SkCanvas buffers[2];

/* Only the drawing task writes a free slot. The host reads its acquired slot
 * without the lock. Slot transitions and the test barriers use frame_lock. */
static int pending = no_frame;
static int reading = no_frame;
static unsigned frame_number[2];
static unsigned published, replaced;
static bool closed;


/* All transitions are called with frame_lock held. There is one producer
 * and one consumer. A slot selected by the producer cannot be acquired by
 * the host until publish_frame makes it pending. */
static int free_frame(void) {
    if (pending != no_frame && reading != no_frame) return no_frame;
    return pending == 0 || reading == 0 ? 1 : 0;
}

static void publish_frame(int slot) {
    if (closed) return;
    if (pending != no_frame) ++replaced;
    frame_number[slot] = published++;
    pending = slot;
    notify_frames();
}

static int take_frame(void) {
    assert(reading == no_frame);
    if (pending == no_frame) return no_frame;
    reading = pending;
    pending = no_frame;
    notify_frames();
    return reading;
}

static void release_frame(void) {
    assert(reading != no_frame);
    reading = no_frame;
    notify_frames();
}

static void close_frames(void) {
    closed = true;
    pending = no_frame;
    notify_frames();
}

static void destroy_frames(void) {
    assert(closed && reading == no_frame && pending == no_frame);
    for (int slot = 0; slot < 2; ++slot) sk_canvas_destroy(&buffers[slot]);
#if !defined(_WIN32)
    if (pthread_cond_destroy(&frame_changed) || pthread_mutex_destroy(&frame_lock)) abort();
#endif
}
