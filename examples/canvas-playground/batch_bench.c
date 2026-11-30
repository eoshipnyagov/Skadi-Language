enum { WIDTH = 960, HEIGHT = 540, MAX_SPRITES = 2048 };

static const SkColor background = {12, 20, 34, 255};
static const SkRect cells[] = {
    {0, 0, 16, 16}, {16, 0, 16, 16}, {32, 0, 16, 16}, {48, 0, 16, 16}
};

static double bench_seconds(void) {
    static LARGE_INTEGER frequency;
    LARGE_INTEGER counter;
    if ((!frequency.QuadPart && !QueryPerformanceFrequency(&frequency)) ||
        !QueryPerformanceCounter(&counter)) sk_visual_panic("benchmark clock failed");
    return (double)counter.QuadPart / frequency.QuadPart;
}

/* The same trajectories and atlas cells as the Skadi playground. */
static void bench_draw(SkCanvas *canvas, SkRgba8ImageView atlas, SkImageBatch *batch,
        SkImageDrawCommand *draws, int count, float seconds, SkImageFilter filter) {
    sk_canvas_clear(canvas, background);
    const float rad = 0.01745329251994329577f;
    for (int i = 0; i < count; ++i) {
        float phase = (137.5f * rad) * i;
        float drift = seconds * (1 + i % 5) * 0.25f;
        float x = 480.0f + 503.0f * sinf(phase + drift);
        float y = 270.0f + 293.0f * cosf(phase * 1.7f - drift * 0.8f);
        float half_size = 17.0f + 9.0f * sinf(phase + seconds * 2.0f);
        SkImageDrawCommand command = {
            .source = cells[i % 4],
            .destination = {x - half_size, y - half_size, half_size * 2.0f, half_size * 2.0f},
            .angle = phase + seconds * (i % 7 - 3.5f),
            .pivot = {0.5f, 0.5f},
            .filter = filter
        };
        if (batch) {
            draws[i] = command;
        } else if (!sk_canvas_blit_image_rects(canvas, atlas, &command.source,
                       command.destination, command.angle, command.pivot, command.filter)) {
            sk_visual_panic("invalid benchmark sprite");
        }
    }
    if (batch && sk_canvas_draw_image_batch(batch, canvas, atlas, draws, (size_t)count) != SK_IMAGE_BATCH_OK)
        sk_visual_panic("invalid benchmark batch");
}

static bool bench_case(SkWindow *window, SkCanvas *canvas, SkRgba8ImageView atlas,
        SkImageBatch *batch, SkImageDrawCommand *draws, int count, SkImageFilter filter, int trial) {
    double start = bench_seconds(), first = 0.0, duration = 0.0, draw_sum = 0.0, present_sum = 0.0;
    unsigned frames = 0;
    while (sk_window_is_open(window)) {
        double before_draw = bench_seconds();
        bench_draw(canvas, atlas, batch, draws, count, (float)(before_draw - start), filter);
        double before_present = bench_seconds();
        if (sk_window_present(window, canvas)) break;
        double end = bench_seconds();

        if (before_draw - start < 0.4) continue;
        if (!frames) first = before_draw;
        ++frames;
        duration = end - first;
        draw_sum += before_present - before_draw;
        present_sum += end - before_present;
        if (duration >= 1.6) {
            printf("%d,%s,%d,%s,%u,%.3f,%.3f,%.3f\n", trial, batch ? "tiled" : "immediate",
                count, filter == SK_IMAGE_NEAREST ? "Nearest" : "Linear", frames, frames / duration,
                1000.0 * draw_sum / frames, 1000.0 * present_sum / frames);
            fflush(stdout);
            return true;
        }
    }
    return false;
}

int main(void) {
    uint8_t pixels[64 * 16 * 4];
    FILE *file = fopen("assets/atlas.rgba", "rb");
    if (!file) sk_visual_panic("cannot open assets/atlas.rgba");
    bool valid_atlas = fread(pixels, 1, sizeof(pixels), file) == sizeof(pixels) &&
        fgetc(file) == EOF && !ferror(file);
    fclose(file);
    if (!valid_atlas) sk_visual_panic("unexpected atlas size");
    SkRgba8ImageView atlas = {pixels, sizeof(pixels), 64 * 4, 64, 16};
    static SkImageDrawCommand draws[MAX_SPRITES];
    SkImageBatch batch;
    sk_image_batch_init(&batch, SK_IMAGE_BATCH_WORKERS);

    SkCanvas canvas = sk_canvas_create(WIDTH, HEIGHT);
    SkCanvas reference = sk_canvas_create(WIDTH, HEIGHT);
    for (int count = 256; count <= MAX_SPRITES; count *= 2) {
        for (int filter = SK_IMAGE_NEAREST; filter <= SK_IMAGE_LINEAR; ++filter) {
            for (int phase = 0; phase < 5; ++phase) {
                bench_draw(&reference, atlas, NULL, draws, count, phase * 1.375f, (SkImageFilter)filter);
                bench_draw(&canvas, atlas, &batch, draws, count, phase * 1.375f, (SkImageFilter)filter);
                if (memcmp(reference.pixels, canvas.pixels, WIDTH * HEIGHT * sizeof(uint32_t)))
                    sk_visual_panic("tiled and immediate pixels differ");
            }
        }
    }
    if (batch.worker_count != SK_IMAGE_BATCH_WORKERS) sk_visual_panic("cannot start benchmark workers");
    sk_canvas_destroy(&reference);
    fprintf(stderr, "Pixel comparison passed: 40 scenes\n");

    SkWindow window = sk_window_open("Skadi - Canvas batch benchmark", WIDTH, HEIGHT);
    puts("trial,mode,sprites,filter,frames,fps,draw_ms,present_ms");
    bool completed = true;
    for (int trial = 0; trial < 4 && completed; ++trial) {
        SkImageBatch *mode = trial == 1 || trial == 2 ? &batch : NULL;
        for (int i = 0; i < 8 && completed; ++i) {
            int case_id = trial % 2 == 0 ? i : 7 - i;
            completed = bench_case(&window, &canvas, atlas, mode, draws,
                256 << (case_id / 2), (SkImageFilter)(case_id % 2), trial);
        }
    }
    sk_window_destroy(&window);
    sk_canvas_destroy(&canvas);
    sk_image_batch_destroy(&batch);
    return completed ? 0 : 1;
}
