/* Synchronous host loop with one Skadi drawing task, two owned buffers and
 * one pending frame. Only this file shares pixel ownership across threads. */
typedef bool (*SkWindowDraw)(SkWindow, SkInt *);

#if defined(__linux__) && defined(SKADI_USE_SDL3)
typedef struct {
    pthread_mutex_t lock;
    pthread_cond_t changed;
    SkTask task;
    SkWindow window;
    SkWindowDraw draw;
    SkCanvas buffers[2];
    bool available[2];
    int pending, reading, leased;
    bool closed, done, success;
    int64_t presented_frames;
    SkInt result;
    SkUnicodeFailure failure;
} SkFramePool;

static void sk_frame_lock(SkFramePool *pool) {
    if (pthread_mutex_lock(&pool->lock)) sk_visual_panic("frame pool lock failed");
}
static void sk_frame_unlock(SkFramePool *pool) {
    if (pthread_mutex_unlock(&pool->lock)) sk_visual_panic("frame pool unlock failed");
}
static void sk_frame_notify(SkFramePool *pool) {
    if (pthread_cond_broadcast(&pool->changed)) sk_visual_panic("frame pool notification failed");
}
static SkFramePool *sk_window_drawing_pool(const SkWindow *window) {
    if (!window || !window->drawing || !window->state) return NULL;
    SkFramePool *pool = window->state->frame_pool;
    return pool && sk_current_task == &pool->task ? pool : NULL;
}

static void sk_frame_return(SkCanvas *canvas) {
    SkFramePool *pool = canvas->frame_pool;
    int slot = canvas->frame_slot;
    sk_frame_lock(pool);
    if (pool->leased != slot) sk_visual_panic("invalid framebuffer ownership");
    pool->buffers[slot] = sk_canvas_move(canvas);
    pool->leased = -1;
    pool->available[slot] = true;
    sk_frame_notify(pool);
    sk_frame_unlock(pool);
}

static int64_t sk_window_get_framebuffer(SkWindow *window, SkCanvas *out) {
    SkFramePool *pool = sk_window_drawing_pool(window);
    if (!pool) return 3;
    sk_frame_lock(pool);
    if (pool->leased != -1) { sk_frame_unlock(pool); return 3; }
    while (!pool->closed && !pool->available[0] && !pool->available[1]) {
        if (pthread_cond_wait(&pool->changed, &pool->lock))
            sk_visual_panic("frame pool wait failed");
    }
    if (pool->closed) { sk_frame_unlock(pool); return 1; }
    int slot = pool->available[0] ? 0 : 1;
    pool->available[slot] = false;
    pool->leased = slot;
    *out = sk_canvas_move(&pool->buffers[slot]);
    sk_frame_unlock(pool);
    return 0;
}

static int64_t sk_window_publish(SkWindow *window, SkCanvas *frame) {
    SkFramePool *pool = sk_window_drawing_pool(window);
    if (!pool || frame->frame_pool != pool || !frame->return_buffer) {
        sk_canvas_destroy(frame);
        return 3;
    }
    sk_frame_lock(pool);
    int slot = frame->frame_slot;
    if (slot != pool->leased) sk_visual_panic("invalid published framebuffer");
    pool->buffers[slot] = sk_canvas_move(frame);
    pool->leased = -1;
    if (pool->closed) {
        pool->available[slot] = true;
    } else {
        if (pool->pending != -1) pool->available[pool->pending] = true;
        pool->pending = slot;
    }
    sk_frame_notify(pool);
    sk_frame_unlock(pool);
    return 0;
}

static void sk_frame_close(SkFramePool *pool) {
    pool->closed = true;
    if (pool->pending != -1) pool->available[pool->pending] = true;
    pool->pending = -1;
    sk_frame_notify(pool);
}
static bool sk_window_stream_open(const SkWindow *window) {
    SkFramePool *pool = sk_window_drawing_pool(window);
    if (!pool) return false;
    sk_frame_lock(pool);
    bool open = !pool->closed;
    sk_frame_unlock(pool);
    return open;
}
static int64_t sk_window_presented_frames(const SkWindow *window) {
    SkFramePool *pool = sk_window_drawing_pool(window);
    if (!pool) return 0;
    sk_frame_lock(pool);
    int64_t count = pool->presented_frames;
    sk_frame_unlock(pool);
    return count;
}
static int64_t sk_window_stream_close(SkWindow *window) {
    SkFramePool *pool = sk_window_drawing_pool(window);
    if (!pool) return 3;
    sk_frame_lock(pool);
    int64_t result = pool->closed ? 1 : 0;
    sk_frame_close(pool);
    sk_frame_unlock(pool);
    return result;
}
static SkInput sk_window_stream_input(const SkWindow *window) {
    SkFramePool *pool = sk_window_drawing_pool(window);
    if (!pool) sk_visual_panic("Window input requires its drawing task");
    sk_frame_lock(pool);
    window->state->needs_snapshot = true;
    sk_window_publish_input(window->state);
    SkInput input = window->state->current;
    sk_frame_unlock(pool);
    return input;
}

static void sk_window_draw_entry(SkTask *task, void *context) {
    (void)task;
    SkFramePool *pool = context;
    SkWindow drawing = {pool->window.state, true};
    bool success = pool->draw(drawing, &pool->result);
    sk_frame_lock(pool);
    pool->success = success;
    pool->failure = sk_unicode_failure;
    pool->done = true;
    sk_frame_notify(pool);
    sk_frame_unlock(pool);
}

static void sk_frame_pool_destroy(SkFramePool *pool) {
    if (pool->leased != -1 || pool->reading != -1)
        sk_visual_panic("framebuffer still held after drawing task completion");
    for (int slot = 0; slot < 2; ++slot) {
        pool->buffers[slot].return_buffer = NULL;
        sk_canvas_destroy(&pool->buffers[slot]);
    }
    pool->window.state->frame_pool = NULL;
    sk_window_destroy(&pool->window);
    if (pthread_cond_destroy(&pool->changed) || pthread_mutex_destroy(&pool->lock))
        sk_visual_panic("frame pool synchronization teardown failed");
}

static int64_t sk_window_run(const char *title, int64_t width, int64_t height,
                             SkWindowDraw draw, SkInt *out) {
    SkWindow window = {0};
    int64_t status = sk_window_try_open(&window, title, width, height);
    if (status) {
        sk_unicode_failure = (SkUnicodeFailure){SK_UNICODE_FAILURE_VISUAL, status};
        return status;
    }
    SkFramePool pool = {.window = window, .draw = draw, .pending = -1, .reading = -1, .leased = -1};
    if (pthread_mutex_init(&pool.lock, NULL)) {
        sk_window_destroy(&window);
        sk_unicode_failure = (SkUnicodeFailure){SK_UNICODE_FAILURE_VISUAL, 2};
        return 2;
    }
    if (pthread_cond_init(&pool.changed, NULL)) {
        pthread_mutex_destroy(&pool.lock);
        sk_window_destroy(&window);
        sk_unicode_failure = (SkUnicodeFailure){SK_UNICODE_FAILURE_VISUAL, 2};
        return 2;
    }
    window.state->frame_pool = &pool;
    for (int slot = 0; slot < 2; ++slot) {
        SkCanvas *frame = &pool.buffers[slot];
        frame->width = width;
        frame->height = height;
        if ((uint64_t)width > SIZE_MAX / sizeof(uint32_t) / (uint64_t)height ||
            !(frame->pixels = calloc((size_t)width * (size_t)height, sizeof(uint32_t)))) {
            sk_frame_pool_destroy(&pool);
            sk_unicode_failure = (SkUnicodeFailure){SK_UNICODE_FAILURE_VISUAL, 4};
            return 4;
        }
        frame->frame_pool = &pool;
        frame->frame_slot = slot;
        frame->return_buffer = sk_frame_return;
        pool.available[slot] = true;
    }
    if (!sk_task_start(&pool.task, sk_window_draw_entry, &pool)) {
        sk_frame_pool_destroy(&pool);
        sk_unicode_failure = (SkUnicodeFailure){SK_UNICODE_FAILURE_VISUAL, 2};
        return 2;
    }
    for (;;) {
        sk_frame_lock(&pool);
        sk_window_pump();
        if (!window.state->open) sk_frame_close(&pool);
        if (pool.closed) { sk_frame_unlock(&pool); break; }
        int slot = pool.pending;
        pool.pending = -1;
        pool.reading = slot;
        bool done = pool.done;
        sk_frame_unlock(&pool);
        if (slot != -1) {
            status = sk_sdl_window_show(window.state, &pool.buffers[slot]);
            sk_frame_lock(&pool);
            pool.reading = -1;
            pool.available[slot] = true;
            if (status == 0 && pool.presented_frames < INT64_MAX) ++pool.presented_frames;
            sk_frame_notify(&pool);
            sk_frame_unlock(&pool);
            if (status) break;
        } else if (done) {
            break;
        }
        SDL_Delay(1);
    }
    sk_frame_lock(&pool);
    sk_frame_close(&pool);
    sk_frame_unlock(&pool);
    SDL_HideWindow(window.state->native);
    sk_task_join(&pool.task);
    bool success = pool.success;
    SkUnicodeFailure failure = pool.failure;
    *out = pool.result;
    sk_frame_pool_destroy(&pool);
    if (status) {
        sk_unicode_failure = (SkUnicodeFailure){SK_UNICODE_FAILURE_VISUAL, status};
    } else if (!success) {
        sk_unicode_failure = failure;
        status = 2;
    }
    return status;
}
#else
static int64_t sk_window_presented_frames(const SkWindow *window) { (void)window; return 0; }
static bool sk_window_stream_open(const SkWindow *window) { (void)window; return false; }
static SkInput sk_window_stream_input(const SkWindow *window) { (void)window; return (SkInput){0}; }
static int64_t sk_window_stream_close(SkWindow *window) { (void)window; return 3; }
static int64_t sk_window_get_framebuffer(SkWindow *window, SkCanvas *out) {
    (void)window; (void)out; return 3;
}
static int64_t sk_window_publish(SkWindow *window, SkCanvas *frame) {
    (void)window; sk_canvas_destroy(frame); return 3;
}
static int64_t sk_window_run(const char *title, int64_t width, int64_t height,
                             SkWindowDraw draw, SkInt *out) {
    (void)title; (void)width; (void)height; (void)draw; (void)out;
    sk_unicode_failure = (SkUnicodeFailure){SK_UNICODE_FAILURE_VISUAL, 2};
    return 2;
}
#endif
