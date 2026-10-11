/* Linear Canvas ownership adapters for the checked Unicode source backend. */
static SkCanvas sk_unicode_canvas_empty(SkMemoryRegion *unused) {
    (void)unused; return (SkCanvas){0};
}
static void sk_unicode_canvas_drop(SkCanvas *canvas) { sk_canvas_destroy(canvas); }
static bool sk_unicode_canvas_take(SkCanvas *target, SkCanvas *source, SkUnicodeTextError *error) {
    (void)error;
    if (target != source) { sk_canvas_destroy(target); *target = sk_canvas_move(source); }
    return true;
}
