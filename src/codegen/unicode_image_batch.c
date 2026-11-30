/* Adapter for a borrowed Skadi list and its active prefix. */
static SkImageBatch *sk_unicode_canvas_image_batch(SkCanvas *canvas, unsigned workers) {
    if (!canvas->image_batch) {
        canvas->image_batch = sk_image_batch_create(workers);
        if (!canvas->image_batch) sk_visual_panic("cannot allocate Canvas image batch");
    }
    return canvas->image_batch;
}

static size_t sk_unicode_image_batch_count(SkInt count, size_t length) {
    if (count < 0 || (uint64_t)count > length)
        sk_visual_panic("draw_image batch count is outside the command list");
    return (size_t)count;
}

static void sk_unicode_canvas_draw_image_batch(SkImageBatch *batch, SkCanvas *canvas,
        const SkImage *image, const void *commands, size_t count, SkImageCommandReader read) {
    sk_canvas_submit_image_batch(batch, canvas, sk_unicode_image_view(image), commands, count, read);
}

static void sk_unicode_canvas_submit_image_list(SkCanvas *canvas, const SkImage *image,
        const void *commands, size_t length, SkInt count, SkImageCommandReader read) {
    size_t active = sk_unicode_image_batch_count(count, length);
    if (!active) return;
#if defined(SK_IMAGE_BATCH_THREADS)
    unsigned workers = SK_IMAGE_BATCH_WORKERS;
#else
    unsigned workers = 0;
#endif
    SkImageBatch *batch = sk_unicode_canvas_image_batch(canvas, workers);
    sk_unicode_canvas_draw_image_batch(batch, canvas, image, commands, active, read);
}
