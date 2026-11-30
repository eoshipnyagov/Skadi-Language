/* Shared software rasterizer for Image drawing, native tests and the C demo.
 * The source is a borrowed, non-overlapping byte span in R,G,B,A order with
 * straight alpha. The caller keeps it alive for the duration of the draw. */
typedef struct {
    const uint8_t *pixels;
    size_t bytes, stride;
    int32_t width, height;
} SkRgba8ImageView;

typedef struct { int32_t x, y, width, height; } SkImagePixelRect;

static bool sk_rgba8_image_valid(SkRgba8ImageView image) {
    if (!image.pixels || image.width <= 0 || image.height <= 0) return false;
    uint64_t row_bytes = (uint64_t)image.width * 4;
    if (row_bytes > image.stride || row_bytes > image.bytes) return false;
    return (uint64_t)(image.height - 1) <= (image.bytes - (size_t)row_bytes) / image.stride;
}

/* Skadi Angle stores float radians. Preserve exact quarter turns from the
 * corresponding float representation without snapping nearby angles. */
static double sk_image_degrees(float radians) {
    const double quarter = 1.57079632679489661923;
    double turns = (double)radians / quarter;
    if (isfinite(turns) && fabs(turns) <= 5.0) {
        double integer = round(turns);
        if (radians == (float)(integer * quarter)) return integer * 90.0;
    }
    return turns * 90.0;
}

static bool sk_image_pixel_rect(SkRect rect, bool integral, SkImagePixelRect *out) {
    double x = rect.x, y = rect.y, right = x + rect.width, bottom = y + rect.height;
    if (!isfinite(right) || !isfinite(bottom) || !isfinite(x) || !isfinite(y) ||
        (integral && (trunc(x) != x || trunc(y) != y || trunc(right) != right || trunc(bottom) != bottom)))
        return false;
    x = round(x); y = round(y); right = round(right); bottom = round(bottom);
    double w = right - x, h = bottom - y;
    if (!(x >= INT32_MIN && x <= INT32_MAX && y >= INT32_MIN && y <= INT32_MAX &&
          w >= 1 && w <= INT32_MAX && h >= 1 && h <= INT32_MAX)) return false;
    *out = (SkImagePixelRect){(int32_t)x, (int32_t)y, (int32_t)w, (int32_t)h};
    return true;
}

/* Sample at the destination pixel center; exact ties choose the larger index.
 * For offsets inside the destination, int32_t extents keep products in range. */
static size_t sk_image_nearest_index(int64_t offset, int32_t source, int32_t destination) {
    return (size_t)(((2 * (uint64_t)offset + 1) * (uint64_t)source) /
                    (2 * (uint64_t)destination));
}

/* local is inside the half-open destination extent. Clamp a rounded endpoint
 * so a sample near an atlas boundary cannot read the neighbouring sprite. */
static size_t sk_image_rotated_index(double local, int32_t source, int32_t destination) {
    size_t index = (size_t)(local * source / destination);
    return index < (size_t)source ? index : (size_t)source - 1;
}

typedef enum { SK_IMAGE_NEAREST, SK_IMAGE_LINEAR } SkImageFilter;

/* Validated region. Rasterization only needs its origin, stride and extent. */
typedef struct {
    const uint8_t *pixels;
    size_t stride;
    int32_t width, height;
} SkImageRegion;

typedef struct {
    const uint8_t *first, *second;
    double fraction;
} SkImageLinearRows;

/* Finite coordinates are relative to the atlas region, with texel centers at n+0.5. */
static inline SkImageLinearRows sk_image_linear_rows(const SkImageRegion *image, double y) {
    y -= 0.5;
    double max_y = image->height - 1.0;
    y = y < 0.0 ? 0.0 : y > max_y ? max_y : y;
    size_t y0 = (size_t)y;
    size_t y1 = y0 + (y0 + 1 < (size_t)image->height);
    return (SkImageLinearRows){image->pixels + y0 * image->stride,
                               image->pixels + y1 * image->stride, y - (double)y0};
}

#if defined(__OPTIMIZE__) && (defined(__GNUC__) || defined(__clang__))
/* Keep tap selection and interpolation in the same hot loop. */
__attribute__((always_inline))
#endif
static inline SkColor sk_image_interpolate_linear(double fx, double fy,
        const uint8_t *p00, const uint8_t *p10, const uint8_t *p01, const uint8_t *p11) {
    double w00 = ((1.0 - fx) * (1.0 - fy)) * p00[3];
    double w10 = (fx * (1.0 - fy)) * p10[3];
    double w01 = ((1.0 - fx) * fy) * p01[3];
    double w11 = (fx * fy) * p11[3];
    double a = w00 + w10 + w01 + w11;
    if (a < 0.5) return (SkColor){0};
    // Weight RGB by alpha and accumulate taps in the same order as alpha.
    double r = w00 * p00[0] + w10 * p10[0] + w01 * p01[0] + w11 * p11[0];
    double g = w00 * p00[1] + w10 * p10[1] + w01 * p01[1] + w11 * p11[1];
    double b = w00 * p00[2] + w10 * p10[2] + w01 * p01[2] + w11 * p11[2];
    // Return to straight alpha before using the existing Canvas blend operation.
    return (SkColor){(uint8_t)(r / a + 0.5), (uint8_t)(g / a + 0.5),
                     (uint8_t)(b / a + 0.5), (uint8_t)(a + 0.5)};
}

static inline SkColor sk_image_sample_linear_rows(SkImageLinearRows rows, int32_t width, double x) {
    x -= 0.5;
    double max_x = width - 1.0;
    x = x < 0.0 ? 0.0 : x > max_x ? max_x : x;
    size_t x0 = (size_t)x;
    size_t x1 = x0 + (x0 + 1 < (size_t)width);
    return sk_image_interpolate_linear(x - (double)x0, rows.fraction,
        rows.first + x0 * 4, rows.first + x1 * 4,
        rows.second + x0 * 4, rows.second + x1 * 4);
}

static inline SkColor sk_image_sample_linear(const SkImageRegion *image, double x, double y) {
    x -= 0.5;
    y -= 0.5;
    double max_x = image->width - 1.0, max_y = image->height - 1.0;
    x = x < 0.0 ? 0.0 : x > max_x ? max_x : x;
    y = y < 0.0 ? 0.0 : y > max_y ? max_y : y;
    size_t x0 = (size_t)x, y0 = (size_t)y;
    size_t x1 = x0 + (x0 + 1 < (size_t)image->width);
    size_t y1 = y0 + (y0 + 1 < (size_t)image->height);
    double fx = x - (double)x0, fy = y - (double)y0;
    const uint8_t *row0 = image->pixels + y0 * image->stride;
    const uint8_t *row1 = image->pixels + y1 * image->stride;
    return sk_image_interpolate_linear(fx, fy, row0 + x0 * 4, row0 + x1 * 4,
                                       row1 + x0 * 4, row1 + x1 * 4);
}

typedef struct { int64_t left, top, right, bottom; } SkImageClip;

typedef struct {
    size_t image_offset;
    int32_t image_width, image_height;
    int32_t destination_width, destination_height;
    SkImageClip bounds;
    double c, s, tx, ty;
    SkImageFilter filter;
    bool unrotated;
} SkPreparedImageDraw;

/* Requires a validated image view.
 * Positive degrees rotate clockwise (Y points down). The pivot is relative to
 * the unrotated destination, in fractions of its width/height, within [0,1].
 * Preparation validates geometry and stores an offset into the supplied image. */
static bool sk_image_prepare_draw(SkRgba8ImageView image,
        SkImagePixelRect source, SkImagePixelRect destination, double degrees,
        double pivot_x, double pivot_y, SkImageFilter filter, SkPreparedImageDraw *out) {
    if ((filter != SK_IMAGE_NEAREST && filter != SK_IMAGE_LINEAR) ||
        !isfinite(degrees) || !(pivot_x >= 0.0 && pivot_x <= 1.0) ||
        !(pivot_y >= 0.0 && pivot_y <= 1.0) ||
        source.x < 0 || source.y < 0 || source.width <= 0 || source.height <= 0 ||
        (int64_t)source.x + source.width > image.width ||
        (int64_t)source.y + source.height > image.height ||
        destination.width <= 0 || destination.height <= 0) return false;

    /* Keep the atlas stride but make the selected rectangle the sampling view. */
    size_t offset = (size_t)source.y * image.stride + (size_t)source.x * 4;
    if (source.width == 1 && source.height == 1) {
        if (image.pixels[offset + 3] == 0) {
            *out = (SkPreparedImageDraw){0};
            return true;
        }
        /* All Linear taps clamp to the same texel in a 1x1 region. */
        filter = SK_IMAGE_NEAREST;
    }
    double angle = fmod(degrees, 360.0);
    bool unrotated = angle == 0.0;
    *out = (SkPreparedImageDraw){
        .image_offset = offset,
        .image_width = source.width, .image_height = source.height,
        .destination_width = destination.width, .destination_height = destination.height,
        .filter = filter, .unrotated = unrotated
    };
    if (unrotated && filter == SK_IMAGE_NEAREST) {
        /* The integer origin fits exactly in the same fields as the rotated origin. */
        out->tx = destination.x;
        out->ty = destination.y;
        out->bounds = (SkImageClip){destination.x, destination.y,
            (int64_t)destination.x + destination.width, (int64_t)destination.y + destination.height};
        return true;
    }

    /* Avoid tiny trig residuals at right angles, which can shift nearest ties. */
    double c, s;
    if (angle == 0.0) { c = 1.0; s = 0.0; }
    else if (angle == 90.0 || angle == -270.0) { c = 0.0; s = 1.0; }
    else if (angle == -90.0 || angle == 270.0) { c = 0.0; s = -1.0; }
    else if (angle == 180.0 || angle == -180.0) { c = -1.0; s = 0.0; }
    else {
        double radians = angle * (3.14159265358979323846 / 180.0);
        c = cos(radians);
        s = sin(radians);
    }

    double px = pivot_x * destination.width, py = pivot_y * destination.height;
    double tx = destination.x + px - c * px + s * py;
    double ty = destination.y + py - s * px - c * py;
    /* With aligned pixel centers the filter reads exactly one texel. Keep the
     * scale products exact in double, even at the far edge of a large image. */
    if (unrotated && tx == destination.x && ty == destination.y &&
        source.width == destination.width && source.height == destination.height &&
        source.width <= (1 << 26) && source.height <= (1 << 26)) {
        out->filter = SK_IMAGE_NEAREST;
    }
    double xx = c * destination.width, xy = s * destination.width;
    double yx = -s * destination.height, yy = c * destination.height;
    /* The rotated bounds are sums of int32-sized terms and fit int64_t. */
    int64_t left = (int64_t)floor(tx + fmin(0.0, xx) + fmin(0.0, yx));
    int64_t top = (int64_t)floor(ty + fmin(0.0, xy) + fmin(0.0, yy));
    int64_t right = (int64_t)ceil(tx + fmax(0.0, xx) + fmax(0.0, yx));
    int64_t bottom = (int64_t)ceil(ty + fmax(0.0, xy) + fmax(0.0, yy));
    out->bounds = (SkImageClip){left, top, right, bottom};
    out->c = c;
    out->s = s;
    out->tx = tx;
    out->ty = ty;
    return true;
}

static bool sk_canvas_prepare_image(const SkCanvas *canvas, SkRgba8ImageView image,
        SkImagePixelRect source, SkImagePixelRect destination, double degrees,
        double pivot_x, double pivot_y, SkImageFilter filter, SkPreparedImageDraw *out) {
    return canvas && canvas->pixels && sk_rgba8_image_valid(image) &&
        sk_image_prepare_draw(image, source, destination, degrees, pivot_x, pivot_y, filter, out);
}

/* Resolve the floating-point geometry used by Skadi and by the batch input. */
static bool sk_image_prepare_rects(SkRgba8ImageView image, const SkRect *region,
        SkRect destination, float angle, Vec2 pivot, int64_t filter, SkPreparedImageDraw *out) {
    SkImagePixelRect source = {0, 0, image.width, image.height}, dest;
    if ((region && !sk_image_pixel_rect(*region, true, &source)) ||
        !sk_image_pixel_rect(destination, false, &dest) ||
        (filter != SK_IMAGE_NEAREST && filter != SK_IMAGE_LINEAR)) return false;
    return sk_image_prepare_draw(image, source, dest, sk_image_degrees(angle),
                                 pivot.x, pivot.y, (SkImageFilter)filter, out);
}

static SkImageClip sk_image_clip_intersect(SkImageClip a, SkImageClip b) {
    return (SkImageClip){
        a.left > b.left ? a.left : b.left, a.top > b.top ? a.top : b.top,
        a.right < b.right ? a.right : b.right, a.bottom < b.bottom ? a.bottom : b.bottom
    };
}

/* The clip must lie within the Canvas. Return a damage bound for the caller to
 * publish. Parallel callers must use disjoint clips and preserve draw order
 * per clip. The Canvas and borrowed image stay live until all draws finish. */
static SkImageClip sk_canvas_raster_image(SkCanvas *canvas, const uint8_t *pixels, size_t stride, const SkPreparedImageDraw *draw,
                                          SkImageClip clip) {
    clip = sk_image_clip_intersect(draw->bounds, clip);
    int64_t left = clip.left, top = clip.top, right = clip.right, bottom = clip.bottom;
    if (left >= right || top >= bottom) return (SkImageClip){0};

    SkImageRegion image = {pixels + draw->image_offset, stride,
                           draw->image_width, draw->image_height};
    int32_t width = draw->destination_width, height = draw->destination_height;
    bool painted = false;
    if (draw->unrotated && draw->filter == SK_IMAGE_NEAREST) {
        /* Advance the exact center-sample quotient and remainder. Start at
         * the clipped column so adjacent tiles choose the same texels. */
        int64_t origin_x = (int64_t)draw->tx, origin_y = (int64_t)draw->ty;
        uint64_t divisor = 2 * (uint64_t)width;
        uint64_t start = (2 * (uint64_t)(left - origin_x) + 1) * (uint64_t)image.width;
        uint64_t step = 2 * (uint64_t)image.width;
        size_t first_x = (size_t)(start / divisor), step_x = (size_t)(step / divisor);
        uint64_t first_remainder = start % divisor, step_remainder = step % divisor;
        for (int64_t y = top; y < bottom; ++y) {
            size_t sy = sk_image_nearest_index(y - origin_y, image.height, height);
            const uint8_t *row = image.pixels + sy * image.stride;
            uint32_t *target = canvas->pixels + (size_t)y * (size_t)canvas->width;
            size_t sx = first_x;
            uint64_t remainder = first_remainder;
            for (int64_t x = left; x < right; ++x) {
                const uint8_t *pixel = row + sx * 4;
                sx += step_x;
                remainder += step_remainder;
                if (remainder >= divisor) {
                    remainder -= divisor;
                    ++sx;
                }
                if (!pixel[3]) continue;
                sk_canvas_blend_pixel_at(&target[x], (SkColor){pixel[0], pixel[1], pixel[2], pixel[3]});
                painted = true;
            }
        }
        return painted ? clip : (SkImageClip){0};
    }

    double c = draw->c, s = draw->s, tx = draw->tx, ty = draw->ty;
    if (draw->unrotated) {
        /* The vertical taps are shared by every pixel in a destination row. */
        for (int64_t y = top; y < bottom; ++y) {
            double v = (double)y + 0.5 - ty;
            if (v < 0.0 || v >= height) continue;
            SkImageLinearRows rows = sk_image_linear_rows(&image, v * image.height / height);
            uint32_t *target = canvas->pixels + (size_t)y * (size_t)canvas->width;
            for (int64_t x = left; x < right; ++x) {
                double u = (double)x + 0.5 - tx;
                if (u < 0.0 || u >= width) continue;
                SkColor color = sk_image_sample_linear_rows(rows, image.width, u * image.width / width);
                if (!color.a) continue;
                sk_canvas_blend_pixel_at(&target[x], color);
                painted = true;
            }
        }
        return painted ? clip : (SkImageClip){0};
    }
    for (int64_t y = top; y < bottom; ++y) {
        double dy = (double)y + 0.5 - ty;
        double row_u = s * dy, row_v = c * dy;
        uint32_t *target = canvas->pixels + (size_t)y * (size_t)canvas->width;
        bool entered = false;
        for (int64_t x = left; x < right; ++x) {
            double dx = (double)x + 0.5 - tx;
            double u = c * dx + row_u, v = -s * dx + row_v;
            if (u < 0.0 || v < 0.0 || u >= width || v >= height) {
                /* Each source coordinate is monotone along the row. */
                if (entered) break;
                continue;
            }
            entered = true;
            SkColor color;
            if (draw->filter == SK_IMAGE_LINEAR) {
                color = sk_image_sample_linear(&image, u * image.width / width,
                                                v * image.height / height);
            } else {
                size_t sx = sk_image_rotated_index(u, image.width, width);
                size_t sy = sk_image_rotated_index(v, image.height, height);
                const uint8_t *pixel = image.pixels + sy * image.stride + sx * 4;
                color = (SkColor){pixel[0], pixel[1], pixel[2], pixel[3]};
            }
            if (!color.a) continue;
            sk_canvas_blend_pixel_at(&target[x], color);
            painted = true;
        }
    }
    return painted ? clip : (SkImageClip){0};
}

static void sk_canvas_raster_full_image(SkCanvas *canvas, const uint8_t *pixels, size_t stride, const SkPreparedImageDraw *draw) {
    SkImageClip damage = sk_canvas_raster_image(canvas, pixels, stride, draw,
        (SkImageClip){0, 0, canvas->width, canvas->height});
    if (damage.left < damage.right)
        sk_canvas_damage(canvas, damage.left, damage.top, damage.right, damage.bottom, ((SkColor){.a = 255}));
}

static bool sk_canvas_blit_image_rects(SkCanvas *canvas, SkRgba8ImageView image,
        const SkRect *region, SkRect destination, float angle, Vec2 pivot, int64_t filter) {
    SkPreparedImageDraw draw;
    if (!canvas || !canvas->pixels || !sk_rgba8_image_valid(image) ||
        !sk_image_prepare_rects(image, region, destination, angle, pivot, filter, &draw)) return false;
    sk_canvas_raster_full_image(canvas, image.pixels, image.stride, &draw);
    return true;
}

/* False means invalid input with no writes. A valid fully clipped draw succeeds.
 * Source and destination must not alias. */
static bool sk_canvas_blit_rgba8_transformed(SkCanvas *canvas, SkRgba8ImageView image,
        SkImagePixelRect source, SkImagePixelRect destination,
        double degrees, double pivot_x, double pivot_y, SkImageFilter filter) {
    SkPreparedImageDraw draw;
    if (!sk_canvas_prepare_image(canvas, image, source, destination, degrees,
                                 pivot_x, pivot_y, filter, &draw)) return false;
    sk_canvas_raster_full_image(canvas, image.pixels, image.stride, &draw);
    return true;
}

static bool sk_canvas_blit_rgba8_nearest(SkCanvas *canvas, SkRgba8ImageView image,
                                         SkImagePixelRect source, SkImagePixelRect destination) {
    return sk_canvas_blit_rgba8_transformed(canvas, image, source, destination,
                                           0.0, 0.0, 0.0, SK_IMAGE_NEAREST);
}

static bool sk_canvas_blit_rgba8_rotated_nearest(SkCanvas *canvas, SkRgba8ImageView image,
        SkImagePixelRect source, SkImagePixelRect destination,
        double degrees, double pivot_x, double pivot_y) {
    return sk_canvas_blit_rgba8_transformed(canvas, image, source, destination,
                                           degrees, pivot_x, pivot_y, SK_IMAGE_NEAREST);
}
