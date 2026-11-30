/* Injected only by the internal probe, after the generated Canvas/Image code. */
#if defined(SK_BATCH_PROBE_HEADLESS_BENCH)
#define SK_BATCH_PROBE_BENCH 1
#endif
#if defined(SK_IMAGE_BATCH_THREADS) && !defined(SK_BATCH_PROBE_WORKERS)
#define SK_BATCH_PROBE_WORKERS SK_IMAGE_BATCH_WORKERS
#endif
#if !defined(SK_BATCH_PROBE_C_OPT)
#define SK_BATCH_PROBE_C_OPT 0
#endif
#if defined(SK_BATCH_PROBE_VERIFY) || defined(SK_BATCH_PROBE_HEADLESS)
static SK_THREAD_LOCAL unsigned probe_verified_frames;
#endif
#if defined(SK_BATCH_PROBE_VERIFY)
static SK_THREAD_LOCAL bool probe_frame_ready;
#endif

#if defined(SK_BATCH_PROBE_BENCH)
enum { BATCH_BENCH_SAMPLE_FRAMES = 128 };

static SK_THREAD_LOCAL struct {
    int32_t trial, case_id;
    bool batched, done;
    bool sample_frame;
    int64_t frame_start, list_start, submit_start, submit_end, sample_start;
    int64_t list_ns, submit_ns, draw_ns, present_ns;
    int64_t draw_samples[BATCH_BENCH_SAMPLE_FRAMES];
#if !defined(SK_BATCH_PROBE_HEADLESS_BENCH)
    int64_t present_samples[BATCH_BENCH_SAMPLE_FRAMES];
    int64_t frame_samples[BATCH_BENCH_SAMPLE_FRAMES];
#endif
    unsigned frames, warmup_frames, tiled_frames;
    unsigned index_growth_warmup, index_growth_sample;
    unsigned workers;
    size_t prepared_bytes, tile_bytes, index_bytes;
} probe_bench;

void batch_bench_begin_case(int32_t trial, int32_t case_id) {
    if (trial == 0 && case_id == 0)
        puts("trial,mode,sprites,filter,frames,elapsed_ms,fps,list_ms,submit_ms,draw_ms,present_ms,"
             "workers,c_opt,tile_width,tile_height,prepared_bytes,tile_bytes,index_bytes,"
             "index_growth_warmup,index_growth_sample,tiled_frames,draw_p95_ms,present_p95_ms,frame_p95_ms");
    memset(&probe_bench, 0, sizeof(probe_bench));
    probe_bench.trial = trial;
    probe_bench.case_id = case_id;
    probe_bench.batched = trial == 1 || trial == 2;
}

int32_t batch_bench_begin_frame(bool sample_frame) {
    probe_bench.sample_frame = sample_frame;
    probe_bench.frame_start = sk_time_now();
    if (sample_frame) return (int32_t)probe_bench.frames;
    return (int32_t)(probe_bench.warmup_frames++ % BATCH_BENCH_SAMPLE_FRAMES);
}
void batch_bench_begin_list(void) { probe_bench.list_start = sk_time_now(); }
bool batch_bench_done(void) { return probe_bench.done; }
bool batch_bench_is_batched(void) { return probe_bench.batched; }

#define BATCH_PROBE_BEGIN_SUBMIT() (probe_bench.submit_start = sk_time_now())
#define BATCH_PROBE_END_SUBMIT() (probe_bench.submit_end = sk_time_now())
#else
#define BATCH_PROBE_BEGIN_SUBMIT() ((void)0)
#define BATCH_PROBE_END_SUBMIT() ((void)0)
#endif

#if defined(SK_BATCH_PROBE_VERIFY) || defined(SK_BATCH_PROBE_HEADLESS)
static void batch_probe_draw_sequential(SkCanvas *canvas, const SkImage *image, const void *commands, size_t count, SkImageCommandReader read) {
    for (size_t i = 0; i < count; ++i) {
        SkImageDrawCommand command = read(commands, i);
        sk_unicode_canvas_draw_image(canvas, image, &command.source, command.destination,
                                     command.angle, command.pivot, command.filter);
    }
}
#endif

static void batch_probe_submit(SkCanvas *canvas, const SkImage *image, const void *commands, size_t count, SkImageCommandReader read) {
#if defined(SK_BATCH_PROBE_HEADLESS)
    if (probe_verified_frames && !canvas->image_batch)
        sk_visual_panic("Canvas lost its batch pool between submissions");
#endif
#if defined(SK_BATCH_PROBE_BENCH)
    if (count != (size_t)(256 << (probe_bench.case_id / 2)) || read(commands, 0).filter != probe_bench.case_id % 2)
        sk_visual_panic("unexpected sprite count or filter in the Skadi batch benchmark");
#endif
#if defined(SK_IMAGE_BATCH_THREADS)
    SkImageBatch *probe_pool = sk_unicode_canvas_image_batch(canvas, SK_BATCH_PROBE_WORKERS);
#else
    SkImageBatch *probe_pool = sk_unicode_canvas_image_batch(canvas, 0);
#endif
#if defined(SK_BATCH_PROBE_VERIFY) || defined(SK_BATCH_PROBE_HEADLESS)
    bool larger = probe_verified_frames >= 4 && probe_verified_frames < 8;
    int64_t expected_filter = larger ? SK_IMAGE_LINEAR : SK_IMAGE_NEAREST;
#if defined(SK_BATCH_PROBE_HEADLESS)
    size_t expected_count = larger ? 4096 : 256;
#else
    size_t expected_count = larger ? 320 : 256;
#endif
    if (count != expected_count || read(commands, 0).filter != expected_filter)
        sk_visual_panic("unexpected sprite count or filter in the Skadi batch probe");
    SkCanvas reference = sk_canvas_create(canvas->width, canvas->height);
    size_t bytes = (size_t)reference.width * reference.height * sizeof(*reference.pixels);
    memcpy(reference.pixels, canvas->pixels, bytes);
    batch_probe_draw_sequential(&reference, image, commands, count, read);
#if defined(SK_IMAGE_BATCH_THREADS)
    /* The previous submission has joined all workers. Clear its claim counter
     * so a sequential fallback in this frame cannot pass the check. */
    if (probe_pool->worker_count) probe_pool->next_tile = 0;
#endif
#endif
#if defined(SK_BATCH_PROBE_BENCH) && defined(SK_IMAGE_BATCH_THREADS)
    size_t previous_index_capacity = probe_pool->index_capacity;
#endif
    sk_unicode_canvas_draw_image_batch(probe_pool, canvas, image, commands, count, read);
#if defined(SK_IMAGE_BATCH_THREADS)
    if (probe_pool->worker_count != SK_BATCH_PROBE_WORKERS)
        sk_visual_panic("cannot start batch probe workers");
#endif
#if defined(SK_BATCH_PROBE_BENCH)
    probe_bench.prepared_bytes = probe_pool->prepared_capacity * sizeof(*probe_pool->prepared);
#endif
#if defined(SK_BATCH_PROBE_BENCH) && defined(SK_IMAGE_BATCH_THREADS)
    probe_bench.workers = probe_pool->worker_count;
    probe_bench.tile_bytes = probe_pool->tile_capacity * sizeof(*probe_pool->tiles);
    probe_bench.index_bytes = probe_pool->index_capacity * sizeof(*probe_pool->indices);
    if (probe_bench.sample_frame && probe_pool->active_tile_count > 1)
        ++probe_bench.tiled_frames;
    if (probe_pool->index_capacity > previous_index_capacity) {
        if (probe_bench.sample_frame) ++probe_bench.index_growth_sample;
        else ++probe_bench.index_growth_warmup;
    }
#endif
#if defined(SK_BATCH_PROBE_VERIFY) || defined(SK_BATCH_PROBE_HEADLESS)
    if (memcmp(reference.pixels, canvas->pixels, bytes))
        sk_visual_panic("Skadi batch probe pixels differ");
    sk_canvas_destroy(&reference);
#if defined(SK_IMAGE_BATCH_THREADS)
    if (probe_pool->worker_count &&
            (probe_pool->active_tile_count < 2 ||
             (size_t)probe_pool->next_tile <= probe_pool->active_tile_count))
        sk_visual_panic("Skadi batch probe did not dispatch this frame");
#endif
#endif
#if defined(SK_BATCH_PROBE_VERIFY)
    probe_frame_ready = true;
#endif
#if defined(SK_BATCH_PROBE_HEADLESS)
    ++probe_verified_frames;
#endif
}

#if defined(SK_BATCH_PROBE_VERIFY)
static void batch_probe_press(HWND hwnd, WPARAM key) {
    if (!PostMessageW(hwnd, WM_KEYDOWN, key, 0) || !PostMessageW(hwnd, WM_KEYUP, key, 0))
        sk_visual_panic("cannot switch Skadi batch probe controls");
}

static int64_t batch_probe_present(SkWindow *window, SkCanvas *canvas) {
    if (!probe_frame_ready)
        sk_visual_panic("present did not follow the requested batch mode");
    probe_frame_ready = false;
    if (canvas->damage.right != canvas->width || canvas->damage.bottom != canvas->height ||
            canvas->damage.left != 0 || canvas->damage.top != 0)
        sk_visual_panic("Skadi batch probe expected a full-frame update");
    int64_t result = sk_window_present(window, canvas);
    if (result == 0) {
        if (canvas->damage.right != 0 || window->state->needs_repaint ||
                window->state->presented_pixels != (uintptr_t)canvas->pixels)
            sk_visual_panic("Skadi batch probe frame was not uploaded");
        ++probe_verified_frames;
        HWND hwnd = window->state->hwnd;
        if (probe_verified_frames == 4) {
            batch_probe_press(hwnd, VK_UP);
            batch_probe_press(hwnd, 'L');
        } else if (probe_verified_frames == 8) {
            batch_probe_press(hwnd, VK_DOWN);
            batch_probe_press(hwnd, 'N');
        } else if (probe_verified_frames == 12) {
            puts("Skadi batch probe passed: 12 presented frames match sequential drawing");
            if (!PostMessageW(hwnd, WM_CLOSE, 0, 0))
                sk_visual_panic("cannot close Skadi batch probe window");
        }
    }
    return result;
}
#define sk_window_present batch_probe_present
#elif defined(SK_BATCH_PROBE_BENCH)
static int batch_probe_compare_ns(const void *left, const void *right) {
    int64_t a = *(const int64_t *)left, b = *(const int64_t *)right;
    return (a > b) - (a < b);
}

static double batch_probe_p95_ms(int64_t *samples) {
    qsort(samples, BATCH_BENCH_SAMPLE_FRAMES, sizeof(*samples), batch_probe_compare_ns);
    const size_t rank = (95 * BATCH_BENCH_SAMPLE_FRAMES + 99) / 100;
    return samples[rank - 1] / 1e6;
}

static void batch_probe_bench_finish(int64_t draw_end, int64_t end) {
    if (!probe_bench.sample_frame) return;
    if (!probe_bench.frames) probe_bench.sample_start = probe_bench.frame_start;
    unsigned index = probe_bench.frames++;
    probe_bench.draw_samples[index] = draw_end - probe_bench.frame_start;
#if !defined(SK_BATCH_PROBE_HEADLESS_BENCH)
    probe_bench.present_samples[index] = end - draw_end;
    probe_bench.frame_samples[index] = end - probe_bench.frame_start;
#endif
    if (probe_bench.batched) {
        probe_bench.list_ns += probe_bench.submit_start - probe_bench.list_start;
        probe_bench.submit_ns += probe_bench.submit_end - probe_bench.submit_start;
    }
    probe_bench.draw_ns += draw_end - probe_bench.frame_start;
    probe_bench.present_ns += end - draw_end;
    int64_t elapsed = end - probe_bench.sample_start;
    /* Time the same animation frames in every mode. */
    if (probe_bench.frames == BATCH_BENCH_SAMPLE_FRAMES) {
        double per_frame_ms = 1e-6 / probe_bench.frames;
        unsigned workers = probe_bench.workers;
        const char *mode = !probe_bench.batched ? "sequential" : workers ? "tiled" : "batch-sequential";
        printf("%d,%s,%d,%s,%u,%.3f,%.3f,%.3f,%.3f,%.3f,",
            probe_bench.trial, mode,
            256 << (probe_bench.case_id / 2), probe_bench.case_id % 2 ? "Linear" : "Nearest",
            probe_bench.frames, elapsed / 1e6, probe_bench.frames * 1e9 / elapsed,
            probe_bench.list_ns * per_frame_ms, probe_bench.submit_ns * per_frame_ms,
            probe_bench.draw_ns * per_frame_ms);
#if !defined(SK_BATCH_PROBE_HEADLESS_BENCH)
        printf("%.3f", probe_bench.present_ns * per_frame_ms);
#endif
        double draw_p95_ms = batch_probe_p95_ms(probe_bench.draw_samples);
        printf(",%u,%d,%d,%d,%zu,%zu,%zu,%u,%u,%u,%.3f,", workers, SK_BATCH_PROBE_C_OPT,
               SK_IMAGE_TILE_WIDTH, SK_IMAGE_TILE_HEIGHT,
               probe_bench.prepared_bytes, probe_bench.tile_bytes, probe_bench.index_bytes,
               probe_bench.index_growth_warmup, probe_bench.index_growth_sample, probe_bench.tiled_frames,
               draw_p95_ms);
#if !defined(SK_BATCH_PROBE_HEADLESS_BENCH)
        printf("%.3f,%.3f", batch_probe_p95_ms(probe_bench.present_samples),
               batch_probe_p95_ms(probe_bench.frame_samples));
#else
        printf(",%.3f", draw_p95_ms);
#endif
        putchar('\n');
        fflush(stdout);
        probe_bench.done = true;
    }
}

#if defined(SK_BATCH_PROBE_HEADLESS_BENCH)
void batch_bench_end_headless_frame(void) {
    int64_t end = sk_time_now();
    batch_probe_bench_finish(end, end);
}
#else
static int64_t batch_probe_bench_present(SkWindow *window, SkCanvas *canvas) {
    int64_t before_present = sk_time_now();
    int64_t result = sk_window_present(window, canvas);
    if (!result) batch_probe_bench_finish(before_present, sk_time_now());
    return result;
}
#define sk_window_present batch_probe_bench_present
#endif
#endif

/* Read the generated record fields by name instead of casting between layouts. */
#define BATCH_PROBE_SUBMIT(canvas, image, commands, count) do { \
    BATCH_PROBE_BEGIN_SUBMIT(); \
    batch_probe_submit((canvas), (image), (commands), \
        sk_unicode_image_batch_count((count), (commands)->length), batch_probe_read); \
    BATCH_PROBE_END_SUBMIT(); \
} while (0)
