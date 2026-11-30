/* Image owns tightly packed RGBA8 pixels allocated once at load time. */
typedef struct { uint8_t *pixels; int32_t width, height; } SkImage;

static SkImage sk_unicode_image_empty(SkMemoryRegion *unused) {
    (void)unused;
    return (SkImage){0};
}

static void sk_unicode_image_drop(SkImage *image) {
    free(image->pixels);
    *image = (SkImage){0};
}

static bool sk_unicode_image_take(SkImage *target, SkImage *source, SkUnicodeTextError *unused) {
    (void)unused;
    if (target != source) {
        sk_unicode_image_drop(target);
        *target = *source;
        *source = (SkImage){0};
    }
    return true;
}

static bool sk_unicode_image_load_rgba8(SkUnicodePathArgument path, int64_t width, int64_t height,
                                        SkImage *target, SkUnicodeTextError *error) {
    if (width <= 0 || width > INT32_MAX || height <= 0 || height > INT32_MAX ||
        (uint64_t)width > SIZE_MAX / 4 || (uint64_t)height > SIZE_MAX / ((size_t)width * 4))
        return sk_unicode_text_error(error, SK_UNICODE_TEXT_LENGTH_LIMIT, 0);
    FILE *file = sk_unicode_open_path_mode(path, "rb", error);
    if (!file) return false;
    size_t bytes = (size_t)width * (size_t)height * 4;
    uint8_t *pixels = malloc(bytes);
    if (!pixels) {
        fclose(file);
        return sk_unicode_text_error(error, SK_UNICODE_TEXT_NO_MEMORY, 0);
    }
    bool exact = fread(pixels, 1, bytes, file) == bytes && fgetc(file) == EOF && !ferror(file);
    if (fclose(file) != 0) exact = false;
    if (!exact) {
        free(pixels);
        return sk_unicode_text_error(error, SK_UNICODE_TEXT_IO_ERROR, 0);
    }
    SkImage fresh = {pixels, (int32_t)width, (int32_t)height};
    return sk_unicode_image_take(target, &fresh, NULL);
}

static SkRgba8ImageView sk_unicode_image_view(const SkImage *image) {
    size_t stride = (size_t)image->width * 4;
    return (SkRgba8ImageView){image->pixels, stride * (size_t)image->height, stride,
                             image->width, image->height};
}

static SkInt sk_unicode_canvas_draw_image(SkCanvas *canvas, const SkImage *image,
        const SkRect *region, SkRect destination, float angle, Vec2 pivot, int64_t filter) {
    if (!sk_canvas_blit_image_rects(canvas, sk_unicode_image_view(image),
                                    region, destination, angle, pivot, filter))
        sk_visual_panic("invalid draw_image source, angle or pivot");
    return 0;
}
