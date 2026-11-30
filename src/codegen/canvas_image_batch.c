/* Internal synchronous executor for prepared Image draws. Initialize a batch
 * once at a stable address and destroy it from its owner when idle. During a
 * run the live Canvas is exclusive, and the draws and borrowed pixels are
 * immutable and stay alive until the call returns. */
#if !defined(SK_CANVAS_OWNS_IMAGE_BATCH)
typedef struct SkImageBatch SkImageBatch;
#endif

typedef struct {
    SkRect source, destination;
    float angle;
    Vec2 pivot;
    int64_t filter;
} SkImageDrawCommand;

typedef SkImageDrawCommand (*SkImageCommandReader)(const void *, size_t);

typedef enum {
    SK_IMAGE_BATCH_OK,
    SK_IMAGE_BATCH_INVALID_DRAW,
    SK_IMAGE_BATCH_NO_MEMORY
} SkImageBatchResult;

#ifndef SK_IMAGE_TILE_WIDTH
#define SK_IMAGE_TILE_WIDTH 128
#endif
#ifndef SK_IMAGE_TILE_HEIGHT
#define SK_IMAGE_TILE_HEIGHT 64
#endif
#if SK_IMAGE_TILE_WIDTH <= 0 || SK_IMAGE_TILE_HEIGHT <= 0
#error "Image tile dimensions must be positive"
#endif

#if !defined(SK_IMAGE_BATCH_NO_THREADS) && defined(_WIN32)
#include <windows.h>
#include <process.h>
#define SK_IMAGE_BATCH_THREADS 1
#elif !defined(SK_IMAGE_BATCH_NO_THREADS) && (defined(__unix__) || defined(__APPLE__))
#include <pthread.h>
#include <stdatomic.h>
#define SK_IMAGE_BATCH_THREADS 1
#define SK_IMAGE_BATCH_POSIX 1
#endif

#if defined(SK_IMAGE_BATCH_THREADS)
enum { SK_IMAGE_BATCH_WORKERS = 5 };
static const uint64_t sk_image_batch_tile_area = (uint64_t)SK_IMAGE_TILE_WIDTH * SK_IMAGE_TILE_HEIGHT;

#if defined(_WIN32)
typedef struct {
    SkImageBatch *batch;
    HANDLE start, done, thread;
} SkImageBatchWorker;
#endif

typedef struct {
    size_t offset, count, grid_index;
    uint64_t work;
#if defined(SK_WIN32_CANVAS_DAMAGE)
    SkImageClip damage;
#endif
} SkImageBatchTile;
#endif

struct SkImageBatch {
    SkPreparedImageDraw *prepared;
    size_t prepared_capacity;
#if defined(SK_IMAGE_BATCH_THREADS)
#if defined(_WIN32)
    SkImageBatchWorker workers[SK_IMAGE_BATCH_WORKERS];
    volatile LONG next_tile;
#else
    pthread_t workers[SK_IMAGE_BATCH_WORKERS];
    pthread_mutex_t lock;
    pthread_cond_t work, done;
    bool sync_ready;
    unsigned pending, remaining;
    atomic_size_t next_tile;
#endif
    unsigned worker_count, pending_workers;
    bool stopping;
    SkImageBatchTile *tiles;
    uint32_t *indices;
    size_t tile_capacity, index_capacity;
    size_t columns, active_tile_count;
    size_t first_row, first_col;
    SkCanvas *canvas;
    const uint8_t *pixels;
    size_t stride;
    const SkPreparedImageDraw *draws;
    const uint32_t *draw_indices;
#if defined(SK_WIN32_CANVAS_DAMAGE)
    bool track_damage;
#endif
#endif
};

#if defined(SK_IMAGE_BATCH_THREADS)
static void sk_image_batch_merge_bounds(SkImageClip *damage, SkImageClip painted) {
    if (painted.left >= painted.right) return;
    if (damage->left >= damage->right) {
        *damage = painted;
    } else {
        if (painted.left < damage->left) damage->left = painted.left;
        if (painted.top < damage->top) damage->top = painted.top;
        if (painted.right > damage->right) damage->right = painted.right;
        if (painted.bottom > damage->bottom) damage->bottom = painted.bottom;
    }
}

static void sk_image_batch_require(bool ok) {
    if (!ok) sk_visual_panic("Canvas Image batch synchronization failed");
}

static size_t sk_image_batch_claim_tile(SkImageBatch *batch) {
#if defined(_WIN32)
    return (size_t)(InterlockedIncrement(&batch->next_tile) - 1);
#else
    return atomic_fetch_add_explicit(&batch->next_tile, 1, memory_order_relaxed);
#endif
}

static void sk_image_batch_drain(SkImageBatch *batch) {
    size_t index;
    while ((index = sk_image_batch_claim_tile(batch)) < batch->active_tile_count) {
        SkImageBatchTile *tile = &batch->tiles[index];
        SkImageClip clip = {
            .left = (int64_t)(batch->first_col + tile->grid_index % batch->columns) * SK_IMAGE_TILE_WIDTH,
            .top = (int64_t)(batch->first_row + tile->grid_index / batch->columns) * SK_IMAGE_TILE_HEIGHT
        };
        int64_t width = batch->canvas->width - clip.left, height = batch->canvas->height - clip.top;
        clip.right = clip.left + (width < SK_IMAGE_TILE_WIDTH ? width : SK_IMAGE_TILE_WIDTH);
        clip.bottom = clip.top + (height < SK_IMAGE_TILE_HEIGHT ? height : SK_IMAGE_TILE_HEIGHT);

#if defined(SK_WIN32_CANVAS_DAMAGE)
        SkImageClip damage = {0};
#endif
        for (size_t i = 0; i < tile->count; ++i) {
            const SkPreparedImageDraw *draw = &batch->draws[batch->draw_indices[tile->offset + i]];
            SkImageClip painted = sk_canvas_raster_image(batch->canvas, batch->pixels, batch->stride, draw, clip);
#if defined(SK_WIN32_CANVAS_DAMAGE)
            if (batch->track_damage) sk_image_batch_merge_bounds(&damage, painted);
#else
            (void)painted;
#endif
        }
#if defined(SK_WIN32_CANVAS_DAMAGE)
        if (batch->track_damage) tile->damage = damage;
#endif
    }
}

#if defined(_WIN32)
static unsigned __stdcall sk_image_batch_worker(void *context) {
    SkImageBatchWorker *worker = context;
    for (;;) {
        sk_image_batch_require(WaitForSingleObject(worker->start, INFINITE) == WAIT_OBJECT_0);
        if (worker->batch->stopping) return 0;
        sk_image_batch_drain(worker->batch);
        sk_image_batch_require(SetEvent(worker->done) != 0);
    }
}
#else
static void *sk_image_batch_worker(void *context) {
    SkImageBatch *batch = context;
    sk_image_batch_require(pthread_mutex_lock(&batch->lock) == 0);
    for (;;) {
        while (!batch->stopping && !batch->pending)
            sk_image_batch_require(pthread_cond_wait(&batch->work, &batch->lock) == 0);
        if (batch->stopping) break;
        --batch->pending;
        sk_image_batch_require(pthread_mutex_unlock(&batch->lock) == 0);
        sk_image_batch_drain(batch);
        sk_image_batch_require(pthread_mutex_lock(&batch->lock) == 0);
        if (--batch->remaining == 0)
            sk_image_batch_require(pthread_cond_signal(&batch->done) == 0);
    }
    sk_image_batch_require(pthread_mutex_unlock(&batch->lock) == 0);
    return NULL;
}
#endif
#endif

static void sk_image_batch_destroy(SkImageBatch *batch) {
#if defined(SK_IMAGE_BATCH_THREADS) && defined(_WIN32)
    batch->stopping = true;
    for (unsigned i = 0; i < batch->worker_count; ++i)
        sk_image_batch_require(SetEvent(batch->workers[i].start) != 0);
    for (unsigned i = 0; i < batch->worker_count; ++i) {
        SkImageBatchWorker *worker = &batch->workers[i];
        sk_image_batch_require(WaitForSingleObject(worker->thread, INFINITE) == WAIT_OBJECT_0);
        CloseHandle(worker->thread);
        CloseHandle(worker->start);
        CloseHandle(worker->done);
    }
#elif defined(SK_IMAGE_BATCH_POSIX)
    if (batch->sync_ready) {
        sk_image_batch_require(pthread_mutex_lock(&batch->lock) == 0);
        batch->stopping = true;
        sk_image_batch_require(pthread_cond_broadcast(&batch->work) == 0);
        sk_image_batch_require(pthread_mutex_unlock(&batch->lock) == 0);
        for (unsigned i = 0; i < batch->worker_count; ++i)
            sk_image_batch_require(pthread_join(batch->workers[i], NULL) == 0);
        pthread_cond_destroy(&batch->done);
        pthread_cond_destroy(&batch->work);
        pthread_mutex_destroy(&batch->lock);
    }
#endif
#if defined(SK_IMAGE_BATCH_THREADS)
    free(batch->tiles);
    free(batch->indices);
#endif
    free(batch->prepared);
    *batch = (SkImageBatch){0};
}

static void sk_image_batch_init(SkImageBatch *batch, unsigned worker_count) {
    *batch = (SkImageBatch){0};
#if defined(SK_IMAGE_BATCH_THREADS)
    batch->pending_workers = worker_count > SK_IMAGE_BATCH_WORKERS ? SK_IMAGE_BATCH_WORKERS : worker_count;
#if defined(SK_IMAGE_BATCH_POSIX)
    atomic_init(&batch->next_tile, 0);
#endif
#else
    (void)worker_count;
#endif
}

#if defined(SK_IMAGE_BATCH_THREADS)
static void sk_image_batch_start_workers(SkImageBatch *batch) {
    /* Attempt startup once. A partial pool can still run the prepared batch. */
    unsigned worker_count = batch->pending_workers;
    if (!worker_count) return;
    batch->pending_workers = 0;
#if defined(_WIN32)
    while (batch->worker_count < worker_count) {
        SkImageBatchWorker *worker = &batch->workers[batch->worker_count];
        worker->batch = batch;
        worker->start = CreateEventW(NULL, FALSE, FALSE, NULL);
        worker->done = CreateEventW(NULL, FALSE, FALSE, NULL);
        if (worker->start && worker->done)
            worker->thread = (HANDLE)_beginthreadex(NULL, 0, sk_image_batch_worker, worker, 0, NULL);
        if (!worker->thread) {
            if (worker->start) CloseHandle(worker->start);
            if (worker->done) CloseHandle(worker->done);
            return;
        }
        ++batch->worker_count;
    }
#elif defined(SK_IMAGE_BATCH_POSIX)
    if (pthread_mutex_init(&batch->lock, NULL) != 0) return;
    if (pthread_cond_init(&batch->work, NULL) != 0) {
        pthread_mutex_destroy(&batch->lock);
        return;
    }
    if (pthread_cond_init(&batch->done, NULL) != 0) {
        pthread_cond_destroy(&batch->work);
        pthread_mutex_destroy(&batch->lock);
        return;
    }
    batch->sync_ready = true;
    while (batch->worker_count < worker_count) {
        if (pthread_create(&batch->workers[batch->worker_count], NULL, sk_image_batch_worker, batch) != 0) return;
        ++batch->worker_count;
    }
#endif
}
#endif

/* Heap-backed pools keep a stable address across worker calls. */
static SkImageBatch *sk_image_batch_create(unsigned workers) {
    SkImageBatch *batch = malloc(sizeof(*batch));
    if (batch) sk_image_batch_init(batch, workers);
    return batch;
}

static void sk_image_batch_release(SkImageBatch *batch) {
    if (!batch) return;
    sk_image_batch_destroy(batch);
    free(batch);
}

#if defined(SK_IMAGE_BATCH_THREADS)
static void sk_image_batch_dispatch(SkImageBatch *batch, unsigned workers) {
#if defined(_WIN32)
    HANDLE completed[SK_IMAGE_BATCH_WORKERS];
    InterlockedExchange(&batch->next_tile, 0);
    for (unsigned i = 0; i < workers; ++i) {
        completed[i] = batch->workers[i].done;
        sk_image_batch_require(SetEvent(batch->workers[i].start) != 0);
    }
    sk_image_batch_drain(batch);
    sk_image_batch_require(WaitForMultipleObjects(workers, completed, TRUE, INFINITE) == WAIT_OBJECT_0);
#else
    /* The mutex publishes the job and its completion. The atomic only assigns
     * distinct tiles after the worker has acquired a permit. */
    atomic_store_explicit(&batch->next_tile, 0, memory_order_relaxed);
    sk_image_batch_require(pthread_mutex_lock(&batch->lock) == 0);
    batch->pending = batch->remaining = workers;
    for (unsigned i = 0; i < workers; ++i)
        sk_image_batch_require(pthread_cond_signal(&batch->work) == 0);
    sk_image_batch_require(pthread_mutex_unlock(&batch->lock) == 0);
    sk_image_batch_drain(batch);
    sk_image_batch_require(pthread_mutex_lock(&batch->lock) == 0);
    while (batch->remaining)
        sk_image_batch_require(pthread_cond_wait(&batch->done, &batch->lock) == 0);
    sk_image_batch_require(pthread_mutex_unlock(&batch->lock) == 0);
#endif
}

static void sk_image_batch_bin(SkImageBatch *batch,
        const SkPreparedImageDraw *draws, size_t count, bool fill) {
    for (size_t i = 0; i < count; ++i) {
        SkImageClip clip = draws[i].bounds;
        size_t first_row = (size_t)(clip.top / SK_IMAGE_TILE_HEIGHT);
        size_t first_col = (size_t)(clip.left / SK_IMAGE_TILE_WIDTH);
        size_t last_row = (size_t)((clip.bottom - 1) / SK_IMAGE_TILE_HEIGHT);
        size_t last_col = (size_t)((clip.right - 1) / SK_IMAGE_TILE_WIDTH);
        for (size_t row = first_row; row <= last_row; ++row) {
            int64_t top = row == first_row ? clip.top : (int64_t)row * SK_IMAGE_TILE_HEIGHT;
            int64_t bottom = row == last_row ? clip.bottom : (int64_t)(row + 1) * SK_IMAGE_TILE_HEIGHT;
            for (size_t col = first_col; col <= last_col; ++col) {
                size_t index = (row - batch->first_row) * batch->columns + (col - batch->first_col);
                SkImageBatchTile *tile = &batch->tiles[index];
                if (fill) {
                    batch->indices[tile->offset + tile->count] = (uint32_t)i;
                } else {
                    int64_t left = col == first_col ? clip.left : (int64_t)col * SK_IMAGE_TILE_WIDTH;
                    int64_t right = col == last_col ? clip.right : (int64_t)(col + 1) * SK_IMAGE_TILE_WIDTH;
                    uint64_t area = (uint64_t)(right - left) * (uint64_t)(bottom - top);
                    /* The batch has at most 2^32 commands. Only large custom tiles can overflow. */
                    if (sk_image_batch_tile_area > UINT32_MAX && area > UINT64_MAX - tile->work)
                        tile->work = UINT64_MAX;
                    else
                        tile->work += area;
                }
                ++tile->count;
            }
        }
    }
}

static int sk_image_batch_compare_tiles(const void *left, const void *right) {
    uint64_t a = ((const SkImageBatchTile *)left)->work;
    uint64_t b = ((const SkImageBatchTile *)right)->work;
    return (a < b) - (a > b);
}

static bool sk_image_batch_parallel(SkImageBatch *batch, SkCanvas *canvas, const uint8_t *pixels, size_t stride,
        const SkPreparedImageDraw *draws, size_t count, SkImageClip bounds) {
    /* Larger lists still work through the sequential path. Tile offsets use size_t. */
    if (count - 1 > UINT32_MAX) return false;
    uint64_t first_col = (uint64_t)(bounds.left / SK_IMAGE_TILE_WIDTH);
    uint64_t first_row = (uint64_t)(bounds.top / SK_IMAGE_TILE_HEIGHT);
    uint64_t columns = (uint64_t)((bounds.right - 1) / SK_IMAGE_TILE_WIDTH) - first_col + 1;
    uint64_t rows = (uint64_t)((bounds.bottom - 1) / SK_IMAGE_TILE_HEIGHT) - first_row + 1;
    if (columns > (INT32_MAX - SK_IMAGE_BATCH_WORKERS - 1) / rows) return false;
    size_t tile_count = (size_t)(columns * rows);
    if (tile_count == 1) {
        batch->active_tile_count = 1;
        return false;
    }
    if (tile_count > SIZE_MAX / sizeof(*batch->tiles) ||
        count > SIZE_MAX / tile_count) return false;
    if (tile_count > batch->tile_capacity) {
        SkImageBatchTile *tiles = realloc(batch->tiles, tile_count * sizeof(*tiles));
        if (!tiles) return false;
        batch->tiles = tiles;
        batch->tile_capacity = tile_count;
    }
    batch->columns = (size_t)columns;
    batch->first_col = (size_t)first_col;
    batch->first_row = (size_t)first_row;
    size_t active = tile_count;
    if (count == 1) {
        /* Each tile references the same prepared draw. */
        for (size_t i = 0; i < tile_count; ++i) {
            batch->tiles[i].grid_index = i;
            batch->tiles[i].count = 1;
            batch->tiles[i].offset = 0;
        }
    } else {
        memset(batch->tiles, 0, tile_count * sizeof(*batch->tiles));
        sk_image_batch_bin(batch, draws, count, false);
        size_t entries = 0;
        active = 0;
        for (size_t i = 0; i < tile_count; ++i) {
            SkImageBatchTile *tile = &batch->tiles[i];
            if (!tile->count) continue;
            tile->grid_index = i;
            tile->offset = entries;
            entries += tile->count;
            tile->count = 0;
            ++active;
        }
        /* Leave a single tile to the sequential path before allocating its list. */
        if (active < 2) {
            batch->active_tile_count = active;
            return active == 0;
        }
        size_t index_limit = (size_t)PTRDIFF_MAX / sizeof(*batch->indices);
        if (entries > index_limit) return false;
        if (entries > batch->index_capacity) {
            uint32_t *indices = realloc(batch->indices, entries * sizeof(*indices));
            if (!indices) return false;
            batch->indices = indices;
            batch->index_capacity = entries;
        }
        sk_image_batch_bin(batch, draws, count, true);

        /* Binning is complete. Compact the jobs in place and keep their grid
         * coordinates so workers can claim only tiles that have commands. */
        if (active != tile_count) {
            size_t next = 0;
            for (size_t i = 0; i < tile_count; ++i) {
                if (!batch->tiles[i].count) continue;
                if (next != i) batch->tiles[next] = batch->tiles[i];
                ++next;
            }
        }
        /* Start tiles with more candidate pixels first. Keep commands in draw order. */
        qsort(batch->tiles, active, sizeof(*batch->tiles), sk_image_batch_compare_tiles);
    }

    /* Preparation and binning succeeded and at least two jobs are available. */
    sk_image_batch_start_workers(batch);
    if (!batch->worker_count) return false;

    batch->canvas = canvas;
    batch->active_tile_count = active;
    batch->pixels = pixels;
    batch->stride = stride;
    batch->draws = draws;
    static const uint32_t first_draw = 0;
    batch->draw_indices = count == 1 ? &first_draw : batch->indices;
#if defined(SK_WIN32_CANVAS_DAMAGE)
    const SkCanvasDamage *damage_before = &canvas->damage;
    batch->track_damage = bounds.left < damage_before->left || bounds.top < damage_before->top ||
                          bounds.right > damage_before->right || bounds.bottom > damage_before->bottom;
#endif
    unsigned workers = batch->worker_count;
    if (workers >= active) workers = (unsigned)(active - 1);
    sk_image_batch_dispatch(batch, workers);
    batch->canvas = NULL;
    batch->pixels = NULL;
    batch->draws = NULL;
    batch->draw_indices = NULL;
#if defined(SK_WIN32_CANVAS_DAMAGE)
    if (batch->track_damage) {
        SkImageClip damage = {0};
        for (size_t i = 0; i < active; ++i)
            sk_image_batch_merge_bounds(&damage, batch->tiles[i].damage);
        if (damage.left < damage.right)
            sk_canvas_damage(canvas, damage.left, damage.top, damage.right, damage.bottom, ((SkColor){.a = 255}));
    }
#endif
    return true;
}
#endif

static void sk_image_batch_run(SkImageBatch *batch, SkCanvas *canvas, const uint8_t *pixels, size_t stride,
        const SkPreparedImageDraw *draws, size_t count, SkImageClip bounds, uint64_t work) {
#if defined(SK_IMAGE_BATCH_THREADS)
    batch->active_tile_count = 0;
    /* A few tiny draws can touch distant tiles while doing little raster work. */
    if ((batch->worker_count || batch->pending_workers) && work > sk_image_batch_tile_area &&
        sk_image_batch_parallel(batch, canvas, pixels, stride, draws, count, bounds)) return;
#else
    (void)batch;
    (void)bounds;
    (void)work;
#endif
    for (size_t i = 0; i < count; ++i)
        sk_canvas_raster_full_image(canvas, pixels, stride, &draws[i]);
}

/* The owner reads commands synchronously, in order, before touching Canvas.
 * Workers receive prepared draws only. */
static SkImageBatchResult sk_canvas_draw_image_batch_from(SkImageBatch *batch, SkCanvas *canvas,
        SkRgba8ImageView atlas, const void *commands, size_t count, SkImageCommandReader read) {
    if (!canvas || !canvas->pixels || !sk_rgba8_image_valid(atlas) ||
        (count && (!commands || !read)))
        return SK_IMAGE_BATCH_INVALID_DRAW;
    if (count == 0) return SK_IMAGE_BATCH_OK;
    size_t visible = 0;
    SkImageBatchResult result = SK_IMAGE_BATCH_OK;
    SkImageClip canvas_clip = {0, 0, canvas->width, canvas->height};
    SkImageClip bounds = {0};
    uint64_t work = 0;
    size_t capacity_limit = SIZE_MAX / sizeof(*batch->prepared);
    if (capacity_limit > count) capacity_limit = count;
    for (size_t i = 0; i < count; ++i) {
        SkImageDrawCommand command = read(commands, i);
        SkPreparedImageDraw draw;
        if (!sk_image_prepare_rects(atlas, &command.source, command.destination,
                command.angle, command.pivot, command.filter, &draw)) {
            result = SK_IMAGE_BATCH_INVALID_DRAW;
            break;
        }
        /* Both binning passes reuse these bounds. The sampling transform stays intact. */
        draw.bounds = sk_image_clip_intersect(draw.bounds, canvas_clip);
        if (draw.bounds.left >= draw.bounds.right || draw.bounds.top >= draw.bounds.bottom) continue;
        if (visible == batch->prepared_capacity) {
            size_t capacity = visible > capacity_limit / 2 ? capacity_limit : 2 * visible;
            if (!visible) capacity = capacity_limit < 32 ? capacity_limit : 32;
            if (capacity <= visible) {
                result = SK_IMAGE_BATCH_NO_MEMORY;
                break;
            }
            SkPreparedImageDraw *prepared = realloc(batch->prepared, capacity * sizeof(*prepared));
            if (!prepared) {
                result = SK_IMAGE_BATCH_NO_MEMORY;
                break;
            }
            batch->prepared = prepared;
            batch->prepared_capacity = capacity;
        }
        batch->prepared[visible++] = draw;
#if defined(SK_IMAGE_BATCH_THREADS)
        if (batch->worker_count || batch->pending_workers) {
            sk_image_batch_merge_bounds(&bounds, draw.bounds);
            /* Stop counting once the batch is eligible, also bounding the sum. */
            if (work <= sk_image_batch_tile_area) {
                work += (uint64_t)(draw.bounds.right - draw.bounds.left) *
                        (uint64_t)(draw.bounds.bottom - draw.bounds.top);
            }
        }
#endif
    }
    if (result == SK_IMAGE_BATCH_OK) sk_image_batch_run(batch, canvas, atlas.pixels, atlas.stride, batch->prepared, visible, bounds, work);
    return result;
}

static SkImageDrawCommand sk_image_read_command(const void *commands, size_t i) {
    return ((const SkImageDrawCommand *)commands)[i];
}

static SkImageBatchResult sk_canvas_draw_image_batch(SkImageBatch *batch, SkCanvas *canvas,
        SkRgba8ImageView atlas, const SkImageDrawCommand *commands, size_t count) {
    if (count > SIZE_MAX / sizeof(*commands)) return SK_IMAGE_BATCH_NO_MEMORY;
    return sk_canvas_draw_image_batch_from(batch, canvas, atlas, commands, count, sk_image_read_command);
}

/* For callers using the same runtime error convention as draw_image.
 * Validation and allocation complete before any Canvas writes. */
static void sk_canvas_submit_image_batch(SkImageBatch *batch, SkCanvas *canvas,
        SkRgba8ImageView atlas, const void *commands, size_t count, SkImageCommandReader read) {
    switch (sk_canvas_draw_image_batch_from(batch, canvas, atlas, commands, count, read)) {
        case SK_IMAGE_BATCH_OK: return;
        case SK_IMAGE_BATCH_INVALID_DRAW:
            sk_visual_panic("invalid draw_image batch command");
            return;
        case SK_IMAGE_BATCH_NO_MEMORY:
            sk_visual_panic("cannot allocate draw_image batch commands");
            return;
    }
}
