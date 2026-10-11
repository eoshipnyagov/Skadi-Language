/* Linear Window ownership adapters; its heap state remains at a stable address. */
static SkWindow sk_unicode_window_empty(SkMemoryRegion *unused) {
    (void)unused; return (SkWindow){0};
}
static void sk_unicode_window_drop(SkWindow *window) { sk_window_destroy(window); }
static bool sk_unicode_window_take(SkWindow *target, SkWindow *source, SkUnicodeTextError *error) {
    (void)error;
    if (target != source) { sk_window_destroy(target); *target = sk_window_move(source); }
    return true;
}
