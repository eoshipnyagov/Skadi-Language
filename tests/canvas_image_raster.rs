#[path = "../src/codegen/runtime_visual.rs"]
mod runtime_visual;
mod support;

#[test]
fn rgba8_atlas_blit_respects_sampling_alpha_and_clipped_cost() {
    check_raster(
        r#"
#include <assert.h>
int main(void) {
    /* Atlas with a one-pixel gutter on each side, row padding, and no trailing padding. */
    static const uint8_t atlas[] = {
        255,255,0,255, 255,0,0,128, 255,0,255,0, 255,255,0,255, 1,2,3,4,
        255,255,0,255, 0,255,0,255, 0,0,255,255, 255,255,0,255
    };
    const SkRgba8ImageView image = {atlas, sizeof(atlas), 20, 4, 2};
    const SkImagePixelRect sprite = {1, 0, 2, 2};
    SkCanvas canvas = sk_canvas_create(4, 3);
    sk_canvas_clear(&canvas, (SkColor){0,0,0,255});
#if defined(SK_WIN32_CANVAS_DAMAGE)
    canvas.damage = (SkCanvasDamage){0};
#endif
    assert(sk_canvas_blit_rgba8_nearest(&canvas, image, sprite, (SkImagePixelRect){-1,0,4,2}));
    static const uint32_t expected[] = {
        0xff800000, 0xff000000, 0xff000000, 0xff000000,
        0xff00ff00, 0xff0000ff, 0xff0000ff, 0xff000000,
        0xff000000, 0xff000000, 0xff000000, 0xff000000
    };
    assert(memcmp(canvas.pixels, expected, sizeof(expected)) == 0);
#if defined(SK_WIN32_CANVAS_DAMAGE)
    assert(canvas.damage.left == 0 && canvas.damage.top == 0 &&
           canvas.damage.right == 3 && canvas.damage.bottom == 2);
#endif

    /* Reject malformed views and rectangles before touching pixels or damage. */
#if defined(SK_WIN32_CANVAS_DAMAGE)
    canvas.damage = (SkCanvasDamage){0};
#endif
    SkRgba8ImageView bad = image;
    bad.bytes--;
    assert(!sk_canvas_blit_rgba8_nearest(&canvas, bad, sprite, (SkImagePixelRect){0,0,2,2}));
    bad = image; bad.stride = SIZE_MAX;
    assert(!sk_canvas_blit_rgba8_nearest(&canvas, bad, sprite, (SkImagePixelRect){0,0,2,2}));
    assert(!sk_canvas_blit_rgba8_nearest(&canvas, image, (SkImagePixelRect){3,0,2,2}, (SkImagePixelRect){0,0,2,2}));
    assert(!sk_canvas_blit_rgba8_nearest(&canvas, image, sprite, (SkImagePixelRect){0,0,0,2}));
    assert(sk_canvas_blit_rgba8_nearest(&canvas, image, sprite, (SkImagePixelRect){INT32_MAX,0,INT32_MAX,2}));
    assert(sk_canvas_blit_rgba8_nearest(&canvas, image, (SkImagePixelRect){2,0,1,1}, (SkImagePixelRect){0,0,4,3}));
    assert(memcmp(canvas.pixels, expected, sizeof(expected)) == 0);
#if defined(SK_WIN32_CANVAS_DAMAGE)
    assert(canvas.damage.right == 0);
#endif

    /* Downscale 2 to 1: the destination center selects the second source pixel. */
    assert(sk_canvas_blit_rgba8_nearest(&canvas, image, (SkImagePixelRect){1,1,2,1}, (SkImagePixelRect){3,2,1,1}));
    assert(canvas.pixels[11] == 0xff0000ff);

    /* A huge rectangle spans just three visible columns and samples its far edge. */
    assert(sk_canvas_blit_rgba8_nearest(&canvas, image, sprite,
        (SkImagePixelRect){3 - INT32_MAX,3 - INT32_MAX,INT32_MAX,INT32_MAX}));
    for (int y = 0; y < 3; ++y) {
        for (int x = 0; x < 3; ++x) assert(canvas.pixels[y*4 + x] == 0xff0000ff);
    }
    sk_canvas_destroy(&canvas);
    puts("ok");
    return 0;
}
"#,
    );
}

#[test]
fn axis_aligned_nearest_keeps_exact_samples_across_clips() {
    check_raster(
        r#"
#include <assert.h>
int main(void) {
    uint8_t atlas[32 * 4] = {0};
    for (int i = 0; i < 32; ++i) {
        atlas[i * 4] = (uint8_t)(i + 1);
        atlas[i * 4 + 3] = i % 3 == 0 ? 0 : 255;
    }
    SkRgba8ImageView image = {atlas, sizeof(atlas), sizeof(atlas), 32, 1};
    SkCanvas canvas = sk_canvas_create(37, 1);
    for (int source_width = 1; source_width <= 32; ++source_width) {
        for (int target_width = 1; target_width <= 73; ++target_width) {
            for (int origin = -17; origin <= 7; origin += 6) {
                SkImagePixelRect source = {32 - source_width, 0, source_width, 1};
                SkImagePixelRect target = {origin, 0, target_width, 1};
                SkPreparedImageDraw draw;
                sk_canvas_clear(&canvas, (SkColor){0, 0, 0, 255});
                assert(sk_canvas_prepare_image(&canvas, image, source, target, 0, 0, 0, SK_IMAGE_NEAREST, &draw));
                sk_canvas_raster_image(&canvas, image.pixels, image.stride, &draw, (SkImageClip){0, 0, 17, 1});
                sk_canvas_raster_image(&canvas, image.pixels, image.stride, &draw, (SkImageClip){17, 0, 37, 1});
                for (int x = 0; x < 37; ++x) {
                    uint32_t expected = 0xff000000;
                    int offset = x - origin;
                    if (offset >= 0 && offset < target_width) {
                        int sample = source.x + (2 * offset + 1) * source_width / (2 * target_width);
                        if (atlas[sample * 4 + 3]) expected |= (uint32_t)atlas[sample * 4] << 16;
                    }
                    assert(canvas.pixels[x] == expected);
                }
            }
        }
    }
    sk_canvas_destroy(&canvas);
    puts("ok");
    return 0;
}
"#,
    );
}

#[test]
fn rotated_atlas_blits_match_pixel_maps_before_and_after_clipping() {
    check_raster(
        r#"
#include <assert.h>
/* Sprite ABC/DEF with magenta atlas neighbours. B blends; F is transparent. */
static const uint8_t atlas[] = {
    255,0,255,255, 255,0,0,255, 0,255,0,128, 0,0,255,255, 255,0,255,255, 1,2,3,4,
    255,0,255,255, 255,255,0,255, 0,255,255,255, 255,255,255,0, 255,0,255,255
};
static const SkRgba8ImageView image = {atlas, sizeof(atlas), 24, 5, 2};
static const SkImagePixelRect sprite = {1, 0, 3, 2};
static const SkColor black = {0,0,0,255};

static void expect_rotation(int width, int height, SkImagePixelRect destination,
                            double angle, double px, double py, const char *expected) {
    static const uint32_t colors[] = {
        0xffff0000, 0xff008000, 0xff0000ff, 0xffffff00, 0xff00ffff, 0xff000000
    };
    assert(strlen(expected) == (size_t)(width * height));
    SkCanvas canvas = sk_canvas_create(width, height);
    sk_canvas_clear(&canvas, black);
#if defined(SK_WIN32_CANVAS_DAMAGE)
    canvas.damage = (SkCanvasDamage){0};
#endif
    assert(sk_canvas_blit_rgba8_rotated_nearest(&canvas, image, sprite, destination, angle, px, py));
    for (int i = 0; i < width * height; ++i) {
        uint32_t pixel = expected[i] == '.' ? 0xff000000 : colors[expected[i] - 'A'];
        if (canvas.pixels[i] != pixel) {
            fprintf(stderr, "angle %g, Canvas %dx%d, pixel (%d,%d): expected %08lx, got %08lx\n",
                angle, width, height, i % width, i / width,
                (unsigned long)pixel, (unsigned long)canvas.pixels[i]);
            abort();
        }
#if defined(SK_WIN32_CANVAS_DAMAGE)
        if (pixel != 0xff000000) {
            assert(i % width >= canvas.damage.left && i % width < canvas.damage.right);
            assert(i / width >= canvas.damage.top && i / width < canvas.damage.bottom);
        }
#endif
    }
    sk_canvas_destroy(&canvas);
}

int main(void) {
    /* A clockwise quarter turn around the top-left puts DA / EB / FC left of it. */
    expect_rotation(5, 5, (SkImagePixelRect){3,2,3,2}, 90.0, 0.0, 0.0,
        "....." "....." ".DA.." ".EB.." ".FC..");
    expect_rotation(2, 2, (SkImagePixelRect){1,-1,3,2}, 90.0, 0.0, 0.0,
        "B." "C.");

    /* Oracle from forward-rotated 2x2 texel quads, not inverse sampling.
     * Off-centre pivot: (4.5,4) in the full scene. */
    expect_rotation(11, 9, (SkImagePixelRect){3,2,6,4}, 22.5, 0.25, 0.5,
        "..........."
        "..........."
        "...AAA....."
        "...AABBCC.."
        "...DDEBCC.."
        "...DEEEFC.."
        ".....EFF..."
        "..........."
        "...........");
    expect_rotation(4, 3, (SkImagePixelRect){-2,-1,6,4}, 22.5, 0.25, 0.5,
        "BBCC" "EBCC" "EEFC");

    SkCanvas canvas = sk_canvas_create(2, 2);
    sk_canvas_clear(&canvas, black);
#if defined(SK_WIN32_CANVAS_DAMAGE)
    canvas.damage = (SkCanvasDamage){0};
#endif
    const SkImagePixelRect target = {0,0,2,2};
    assert(!sk_canvas_blit_rgba8_rotated_nearest(&canvas, image, sprite, target, INFINITY, 0.5, 0.5));
    assert(!sk_canvas_blit_rgba8_rotated_nearest(&canvas, image, sprite, target, 22.5, NAN, 0.5));
    assert(!sk_canvas_blit_rgba8_rotated_nearest(&canvas, image, sprite, target, 90.0, 0.5, 1.1));
    assert(sk_canvas_blit_rgba8_rotated_nearest(&canvas, image, sprite,
        (SkImagePixelRect){INT32_MAX,0,INT32_MAX,2}, 22.5, 0.5, 0.5));
    assert(sk_canvas_blit_rgba8_rotated_nearest(&canvas, image,
        (SkImagePixelRect){3,1,1,1}, target, 22.5, 0.5, 0.5));
    for (int i = 0; i < 4; ++i) assert(canvas.pixels[i] == 0xff000000);
#if defined(SK_WIN32_CANVAS_DAMAGE)
    assert(canvas.damage.right == 0);
#endif
    sk_canvas_destroy(&canvas);
    puts("ok");
    return 0;
}
"#,
    );
}

#[test]
fn linear_filter_respects_alpha_atlas_edges_and_clipping() {
    check_raster(
        r#"
#include <assert.h>
int main(void) {
    /* Select a 2x2 sprite inside magenta gutters in a padded atlas.
     * The last row has no trailing padding; the green texel is transparent. */
    static const uint8_t atlas[] = {
        255,0,255,255, 255,0,0,255, 0,255,0,0, 255,0,255,255, 1,2,3,4,
        255,0,255,255, 0,0,255,128, 255,255,255,255, 255,0,255,255
    };
    SkRgba8ImageView image = {atlas, sizeof(atlas), 20, 4, 2};
    SkCanvas canvas = sk_canvas_create(4, 2);
    const SkColor black = {0,0,0,255};
    SkImagePixelRect strip = {1,0,2,1};
    sk_canvas_clear(&canvas, black);
    assert(sk_canvas_blit_rgba8_transformed(&canvas, image, strip, (SkImagePixelRect){0,0,4,1},
                                          0, 0.5, 0.5, SK_IMAGE_LINEAR));
    /* 100%, 75%, 25%, 0% red, with no green or magenta fringe. */
    const uint32_t expected[] = {0xffff0000,0xffbf0000,0xff400000,0xff000000};
    assert(memcmp(canvas.pixels, expected, sizeof(expected)) == 0);

    /* At the 2x2 center all four taps contribute; alpha affects RGB weights. */
    assert(sk_canvas_blit_rgba8_transformed(&canvas, image, (SkImagePixelRect){1,0,2,2},
        (SkImagePixelRect){0,1,1,1}, 0, 0.5, 0.5, SK_IMAGE_LINEAR));
    assert(canvas.pixels[4] == 0xff804060);

    /* A clipped 1:1 atlas view samples texel centers with either filter. */
    const SkImagePixelRect identity_source = {1,0,2,2};
    const SkImagePixelRect identity_target = {-1,0,2,2};
    SkPreparedImageDraw identity;
    assert(sk_image_prepare_draw(image, identity_source, identity_target, 0.0,
                                 0.25, 0.75, SK_IMAGE_LINEAR, &identity));
    assert(identity.filter == SK_IMAGE_NEAREST);
    sk_canvas_clear(&canvas, black);
    assert(sk_canvas_blit_rgba8_transformed(&canvas, image, identity_source, identity_target,
                                           0.0, 0.25, 0.75, SK_IMAGE_LINEAR));
    assert(canvas.pixels[0] == 0xff000000 && canvas.pixels[4] == 0xffffffff);

    /* Alpha at the half-unit boundary rounds up; just below it is transparent. */
    static const uint8_t faint[] = {255,0,0,1, 0,255,0,0};
    const SkImageRegion faint_view = {faint, 8, 2, 1};
    assert(sk_color_pack(sk_image_sample_linear(&faint_view, 1.0, 0.5)) == 0x01ff0000);
    assert(sk_color_pack(sk_image_sample_linear(&faint_view, nextafter(1.0, 2.0), 0.5)) == 0);

    /* A quarter turn maps the strip downwards along column 3. The last two
     * rows fall outside Canvas; the first two keep the same weights. */
    sk_canvas_clear(&canvas, black);
#if defined(SK_WIN32_CANVAS_DAMAGE)
    canvas.damage = (SkCanvasDamage){0};
#endif
    assert(sk_canvas_blit_rgba8_transformed(&canvas, image, strip, (SkImagePixelRect){4,0,4,1},
        90, 0, 0, SK_IMAGE_LINEAR));
    for (int i = 0; i < 8; ++i) {
        assert(canvas.pixels[i] == (i == 3 ? expected[0] : i == 7 ? expected[1] : 0xff000000));
    }
#if defined(SK_WIN32_CANVAS_DAMAGE)
    assert(canvas.damage.left == 3 && canvas.damage.top == 0 &&
           canvas.damage.right == 4 && canvas.damage.bottom == 2);
#endif

    /* A fully transparent atlas subregion is a no-op even when enlarged and rotated. */
    uint32_t before[8];
    memcpy(before, canvas.pixels, sizeof(before));
#if defined(SK_WIN32_CANVAS_DAMAGE)
    canvas.damage = (SkCanvasDamage){0};
#endif
    assert(sk_canvas_blit_rgba8_transformed(&canvas, image, (SkImagePixelRect){2,0,1,1},
        (SkImagePixelRect){0,0,4,2}, 22.5, 0.5, 0.5, SK_IMAGE_LINEAR));
    assert(memcmp(canvas.pixels, before, sizeof(before)) == 0);
#if defined(SK_WIN32_CANVAS_DAMAGE)
    assert(canvas.damage.right == 0);
#endif
    /* A single translucent texel has the same sample for both filters,
     * including when the destination is rotated and clipped. */
    SkImagePixelRect texel = {1,1,1,1};
    SkImagePixelRect scaled = {-1,-1,5,4};
    const double angles[] = {0, 22.5, 90};
    for (size_t i = 0; i < sizeof(angles) / sizeof(*angles); ++i) {
        sk_canvas_clear(&canvas, black);
        assert(sk_canvas_blit_rgba8_transformed(&canvas, image, texel, scaled,
            angles[i], 0.25, 0.5, SK_IMAGE_NEAREST));
        memcpy(before, canvas.pixels, sizeof(before));
        sk_canvas_clear(&canvas, black);
        assert(sk_canvas_blit_rgba8_transformed(&canvas, image, texel, scaled,
            angles[i], 0.25, 0.5, SK_IMAGE_LINEAR));
        assert(memcmp(canvas.pixels, before, sizeof(before)) == 0);
    }
    sk_canvas_destroy(&canvas);
    puts("ok");
    return 0;
}
"#,
    );
}

#[test]
fn prepared_draws_match_full_canvas_with_ordered_disjoint_clips() {
    check_raster(
        r#"
#include <assert.h>
int main(void) {
    static const uint8_t atlas[] = {
        255,0,0,128, 255,200,0,160, 0,0,255,128, 0,100,255,192,
        255,0,0,96,  0,0,0,0,      0,0,255,96,  0,100,255,160
    };
    const SkRgba8ImageView image = {atlas, sizeof(atlas), 16, 4, 2};
    const SkImagePixelRect sources[] = {{0,0,2,2}, {2,0,2,2}, {0,0,2,2}};
    const SkImagePixelRect targets[] = {{-1,0,8,7}, {2,1,8,8}, {0,2,6,7}};
    const double angles[] = {0.0, 22.5, 90.0};
    const SkImageClip clips[] = {{0,0,4,3}, {4,0,9,3}, {0,3,4,8}, {4,3,9,8}};
    const SkColor black = {0,0,0,255};
    SkCanvas reference = sk_canvas_create(9, 8);
    SkCanvas tiled = sk_canvas_create(9, 8);
    SkCanvas reversed = sk_canvas_create(9, 8);

    for (int filter = SK_IMAGE_NEAREST; filter <= SK_IMAGE_LINEAR; ++filter) {
        sk_canvas_clear(&reference, black);
        sk_canvas_clear(&tiled, black);
        sk_canvas_clear(&reversed, black);
#if defined(SK_WIN32_CANVAS_DAMAGE)
        tiled.damage = (SkCanvasDamage){0};
#endif
        SkPreparedImageDraw draws[3];
        for (int i = 0; i < 3; ++i) {
            assert(sk_canvas_blit_rgba8_transformed(&reference, image, sources[i], targets[i],
                angles[i], 0.25, 0.5, (SkImageFilter)filter));
            assert(sk_canvas_prepare_image(&tiled, image, sources[i], targets[i],
                angles[i], 0.25, 0.5, (SkImageFilter)filter, &draws[i]));
        }
        for (int tile = 3; tile >= 0; --tile) {
            for (int i = 0; i < 3; ++i) sk_canvas_raster_image(&tiled, image.pixels, image.stride, &draws[i], clips[tile]);
            for (int i = 2; i >= 0; --i) sk_canvas_raster_image(&reversed, image.pixels, image.stride, &draws[i], clips[tile]);
        }
        assert(memcmp(reference.pixels, tiled.pixels, 9 * 8 * sizeof(uint32_t)) == 0);
        assert(memcmp(reference.pixels, reversed.pixels, 9 * 8 * sizeof(uint32_t)) != 0);
#if defined(SK_WIN32_CANVAS_DAMAGE)
        assert(tiled.damage.right == 0);
#endif
    }
    sk_canvas_destroy(&reference);
    sk_canvas_destroy(&tiled);
    sk_canvas_destroy(&reversed);
    puts("ok");
    return 0;
}
"#,
    );
}

#[test]
fn image_batch_reuses_workers_and_preserves_draw_order_and_damage() {
    check_raster(
        r#"
#include <assert.h>

typedef struct {
    const SkImageDrawCommand *commands;
    size_t *next;
} ReadContext;

static SkImageDrawCommand read_test_command(const void *context, size_t index) {
    const ReadContext *reader = context;
    assert(index == (*reader->next)++);
    return reader->commands[index];
}

int main(void) {
    static const uint8_t atlas[] = {
        255,0,0,128, 255,200,0,160, 0,0,255,128, 0,100,255,192,
        255,0,0,96,  0,0,0,0,      0,0,255,96,  0,100,255,160
    };
    const SkRgba8ImageView image = {atlas, sizeof(atlas), 16, 4, 2};
    const SkRect sources[] = {{0,0,2,2}, {2,0,2,2}, {0,0,2,2}, {1,1,1,1}};
    static const uint8_t padded_atlas[] = {
        0,255,0,128, 255,255,0,160, 255,0,255,128, 0,255,255,192,
        255,255,255,255,
        0,255,0,96,  0,0,0,0,      255,0,255,96,  0,255,255,160
    };
    const SkRgba8ImageView padded = {padded_atlas, sizeof(padded_atlas), 20, 4, 2};
    const SkRect targets[] = {{92.25f,38.75f,75,62}, {102,36,61,69}, {-18,0,52,36}, {0,0,240,100}};
    const float angles[] = {0.0f, 0.39269908169872414f, 1.5707963267948966f, -0.39269908169872414f};
    const SkColor black = {0,0,0,255};
    SkImageBatch parallel, serial;
    sk_image_batch_init(&parallel, 3);
    sk_image_batch_init(&serial, 0);
#if defined(SK_IMAGE_BATCH_THREADS)
    assert(parallel.worker_count == 0 && parallel.pending_workers == 3);
#endif

    for (int pass = 0; pass < 8; ++pass) {
        int width = pass == 0 ? 11 : 263 + pass * 3;
        int height = pass == 0 ? 9 : 131;
        SkImageFilter filter = pass % 2 ? SK_IMAGE_NEAREST : SK_IMAGE_LINEAR;
        SkRgba8ImageView frame_atlas = (pass / 2) % 2 ? padded : image;
        SkCanvas reference = sk_canvas_create(width, height);
        SkCanvas sequential = sk_canvas_create(width, height);
        SkCanvas tiled = sk_canvas_create(width, height);
        sk_canvas_clear(&reference, black);
        sk_canvas_clear(&sequential, black);
        sk_canvas_clear(&tiled, black);
#if defined(SK_WIN32_CANVAS_DAMAGE)
        tiled.damage = (SkCanvasDamage){0};
#endif
        SkImageDrawCommand draws[4];
        for (int i = 0; i < 4; ++i) {
            draws[i] = (SkImageDrawCommand){sources[i], targets[i], angles[i], {0.25f,0.5f}, filter};
            assert(sk_canvas_blit_image_rects(&reference, frame_atlas, &sources[i], targets[i],
                angles[i], (Vec2){0.25f,0.5f}, filter));
        }
        assert(sk_canvas_draw_image_batch(&parallel, &tiled, image, NULL, 0) == SK_IMAGE_BATCH_OK);
        const SkImageDrawCommand transparent[] = {draws[3], draws[3]};
        size_t capacity_before = parallel.prepared_capacity;
        assert(sk_canvas_draw_image_batch(&parallel, &tiled, image, transparent, 2) == SK_IMAGE_BATCH_OK);
        assert(parallel.prepared_capacity == capacity_before);
        SkImageDrawCommand invalid[] = {draws[2], draws[3]};
        invalid[1].source.x = 1.25f;
        assert(sk_canvas_draw_image_batch(&parallel, &tiled, image, invalid, 2) == SK_IMAGE_BATCH_INVALID_DRAW);
        size_t next = 0;
        const ReadContext reader = {invalid, &next};
        assert(sk_canvas_draw_image_batch_from(&parallel, &tiled, image, &reader, 2,
            NULL) == SK_IMAGE_BATCH_INVALID_DRAW);
        assert(sk_canvas_draw_image_batch_from(&parallel, &tiled, image, &reader, 2,
            read_test_command) == SK_IMAGE_BATCH_INVALID_DRAW);
        assert(next == 2);
        invalid[1] = draws[3];
        invalid[1].filter = INT64_C(4294967296);
        assert(sk_canvas_draw_image_batch(&parallel, &tiled, image, invalid, 2) == SK_IMAGE_BATCH_INVALID_DRAW);
        assert(sk_canvas_draw_image_batch(&parallel, &tiled, image, draws, SIZE_MAX) == SK_IMAGE_BATCH_NO_MEMORY);
        size_t bytes = (size_t)width * height * sizeof(uint32_t);
        assert(memcmp(sequential.pixels, tiled.pixels, bytes) == 0);
#if defined(SK_WIN32_CANVAS_DAMAGE)
        assert(tiled.damage.right == 0);
#endif
        assert(sk_canvas_draw_image_batch(&parallel, &tiled, frame_atlas, draws, 4) == SK_IMAGE_BATCH_OK);
        assert(sk_canvas_draw_image_batch(&serial, &sequential, frame_atlas, draws, 4) == SK_IMAGE_BATCH_OK);
        assert(memcmp(reference.pixels, tiled.pixels, bytes) == 0);
        assert(memcmp(reference.pixels, sequential.pixels, bytes) == 0);
#if defined(SK_IMAGE_BATCH_THREADS)
        if (pass > 0) assert(parallel.active_tile_count > 1 && parallel.index_capacity > 0);
#endif
#if defined(SK_WIN32_CANVAS_DAMAGE)
        for (int y = 0; y < height; ++y) {
            for (int x = 0; x < width; ++x) {
                if (tiled.pixels[y * width + x] == 0xff000000) continue;
                assert(x >= tiled.damage.left && x < tiled.damage.right &&
                       y >= tiled.damage.top && y < tiled.damage.bottom);
            }
        }
#endif
        sk_canvas_destroy(&reference);
        sk_canvas_destroy(&sequential);
        sk_canvas_destroy(&tiled);
    }
    SkCanvas sparse = sk_canvas_create(513, 257), expected = sk_canvas_create(513, 257);
    SkImageDrawCommand sparse_draws[] = {
        {sources[0], {397, 193, 72, 62}, 0.0f, {0.5f, 0.5f}, SK_IMAGE_LINEAR},
        {sources[1], {401, 193, 72, 62}, 0.0f, {0.5f, 0.5f}, SK_IMAGE_LINEAR},
        {sources[2], {145, 73, 24, 20}, 0.0f, {0.5f, 0.5f}, SK_IMAGE_NEAREST},
        {sources[0], {-35, -35, 10, 10}, 0.0f, {0.5f, 0.5f}, SK_IMAGE_NEAREST}
    };
    const size_t sparse_bytes = 513 * 257 * sizeof(uint32_t);
    SkImageBatch empty_batch;
    sk_image_batch_init(&empty_batch, 0);
    SkImageDrawCommand hidden[] = {sparse_draws[3], sparse_draws[3]};
    assert(sk_canvas_draw_image_batch(&empty_batch, &sparse, image, hidden, 2) == SK_IMAGE_BATCH_OK);
    assert(empty_batch.prepared_capacity == 0);
    hidden[1].filter = -1;
    assert(sk_canvas_draw_image_batch(&empty_batch, &sparse, image, hidden, 2) == SK_IMAGE_BATCH_INVALID_DRAW);
    assert(empty_batch.prepared_capacity == 0);
    assert(memcmp(sparse.pixels, expected.pixels, sparse_bytes) == 0);
    sk_image_batch_destroy(&empty_batch);
#if defined(SK_IMAGE_BATCH_THREADS)
    SkImageBatch retry;
    sk_image_batch_init(&retry, 3);
    assert(retry.worker_count == 0 && retry.pending_workers == 3);
    SkImageDrawCommand tiny[] = {
        {sources[0], {397, 198, 2, 2}, 0.0f, {0.5f, 0.5f}, SK_IMAGE_LINEAR},
        {sources[2], {145, 73, 2, 2}, 0.0f, {0.5f, 0.5f}, SK_IMAGE_NEAREST}
    };
    assert(sk_canvas_draw_image_batch(&retry, &sparse, image, tiny, 2) == SK_IMAGE_BATCH_OK);
    assert(sk_canvas_draw_image_batch(&serial, &expected, image, tiny, 2) == SK_IMAGE_BATCH_OK);
    assert(retry.tile_capacity == 0 && retry.index_capacity == 0 && (size_t)retry.next_tile == 0);
    assert(retry.worker_count == 0 && retry.pending_workers == 3);
    assert(memcmp(sparse.pixels, expected.pixels, sparse_bytes) == 0);
    const SkImageDrawCommand weighted[] = {
        {sources[0], {397, 198, 30, 30}, 0.0f, {0.5f, 0.5f}, SK_IMAGE_LINEAR},
        {sources[1], {401, 200, 30, 30}, 0.0f, {0.5f, 0.5f}, SK_IMAGE_LINEAR},
        {sources[2], {128, 64, 128, 64}, 0.0f, {0.5f, 0.5f}, SK_IMAGE_NEAREST}
    };
    assert(sk_canvas_draw_image_batch(&retry, &sparse, image, weighted, 3) == SK_IMAGE_BATCH_OK);
    assert(sk_canvas_draw_image_batch(&serial, &expected, image, weighted, 3) == SK_IMAGE_BATCH_OK);
    assert(retry.active_tile_count == 2 && retry.tiles[0].count == 1 && retry.tiles[1].count == 2);
    assert(retry.worker_count == 3 && retry.pending_workers == 0);
    assert(memcmp(sparse.pixels, expected.pixels, sparse_bytes) == 0);
    sk_image_batch_destroy(&retry);
    sk_image_batch_init(&retry, 3);
    sk_canvas_clear(&sparse, black);
    sk_canvas_clear(&expected, black);
    assert(sk_canvas_draw_image_batch(&serial, &expected, image, sparse_draws, 3) == SK_IMAGE_BATCH_OK);
    /* Preparation and the grid succeed, then the index allocation fails. */
    successful_batch_reallocs = 2;
    assert(sk_canvas_draw_image_batch(&retry, &sparse, image, sparse_draws, 3) == SK_IMAGE_BATCH_OK);
    assert(successful_batch_reallocs == 0 && retry.index_capacity == 0 && retry.tile_capacity > 0);
    assert(retry.active_tile_count == 0 && (size_t)retry.next_tile == 0);
    assert(retry.worker_count == 0 && retry.pending_workers == 3);
    assert(memcmp(sparse.pixels, expected.pixels, sparse_bytes) == 0);
    successful_batch_reallocs = -1;
    sk_canvas_clear(&sparse, black);
    assert(sk_canvas_draw_image_batch(&retry, &sparse, image, sparse_draws, 3) == SK_IMAGE_BATCH_OK);
    assert(retry.active_tile_count == 2 && retry.index_capacity == 3);
    assert(memcmp(sparse.pixels, expected.pixels, sparse_bytes) == 0);
#if defined(SK_WIN32_CANVAS_DAMAGE)
    sparse.damage = (SkCanvasDamage){128, 64, 480, 256};
    assert(sk_canvas_draw_image_batch(&retry, &sparse, image, sparse_draws, 3) == SK_IMAGE_BATCH_OK);
    assert(!retry.track_damage);
    assert(sparse.damage.left == 128 && sparse.damage.top == 64 &&
           sparse.damage.right == 480 && sparse.damage.bottom == 256);
    sparse.damage.right = 200;
    assert(sk_canvas_draw_image_batch(&retry, &sparse, image, sparse_draws, 3) == SK_IMAGE_BATCH_OK);
    assert(retry.track_damage && sparse.damage.right >= 416);
#endif
    sk_image_batch_destroy(&retry);
    for (unsigned available = 0; available < 2; ++available) {
        SkImageBatch limited;
        sk_image_batch_init(&limited, 3);
        successful_batch_threads = (int)available;
        for (int pass = 0; pass < 2; ++pass) {
            sk_canvas_clear(&sparse, black);
            sk_canvas_clear(&expected, black);
            assert(sk_canvas_draw_image_batch(&limited, &sparse, image, sparse_draws, 3) == SK_IMAGE_BATCH_OK);
            assert(sk_canvas_draw_image_batch(&serial, &expected, image, sparse_draws, 3) == SK_IMAGE_BATCH_OK);
            assert(limited.worker_count == available && limited.pending_workers == 0);
            assert(limited.active_tile_count == (available ? 2 : 0));
            assert(memcmp(sparse.pixels, expected.pixels, sparse_bytes) == 0);
            /* The next submission must use the same pool even after resources return. */
            successful_batch_threads = -1;
        }
        sk_image_batch_destroy(&limited);
    }
#endif
    for (size_t count = 2; count <= 4; ++count) {
        sk_canvas_clear(&sparse, black);
        sk_canvas_clear(&expected, black);
#if defined(SK_IMAGE_BATCH_THREADS)
        size_t next_before = (size_t)parallel.next_tile;
#endif
        assert(sk_canvas_draw_image_batch(&parallel, &sparse, image, sparse_draws, count) == SK_IMAGE_BATCH_OK);
        assert(sk_canvas_draw_image_batch(&serial, &expected, image, sparse_draws, count) == SK_IMAGE_BATCH_OK);
        assert(memcmp(sparse.pixels, expected.pixels, sparse_bytes) == 0);
#if defined(SK_IMAGE_BATCH_THREADS)
        if (count == 2) {
            assert(parallel.active_tile_count == 1 && (size_t)parallel.next_tile == next_before);
        } else {
            assert(parallel.active_tile_count == 2 && parallel.columns == 3);
            assert(parallel.first_col == 1 && parallel.first_row == 1);
            assert(parallel.tiles[0].grid_index == 8 && parallel.tiles[1].grid_index == 0);
            size_t first = parallel.tiles[0].offset;
            assert(parallel.indices[first] == 0 && parallel.indices[first + 1] == 1);
        }
#endif
    }
    const SkRect single_targets[] = {{127, 63, 2, 2}, {-20, 20, 400, 220}};
    SkImageBatch single;
    sk_image_batch_init(&single, 2);
    for (size_t i = 0; i < 2; ++i) {
        const SkImageDrawCommand draw = {
            sources[0], single_targets[i], i == 0 ? 0.0f : angles[1], {0.5f, 0.5f}, SK_IMAGE_LINEAR
        };
        sk_canvas_clear(&sparse, black);
        sk_canvas_clear(&expected, black);
        assert(sk_canvas_draw_image_batch(&single, &sparse, image, &draw, 1) == SK_IMAGE_BATCH_OK);
        assert(sk_canvas_draw_image_batch(&serial, &expected, image, &draw, 1) == SK_IMAGE_BATCH_OK);
        assert(memcmp(sparse.pixels, expected.pixels, sparse_bytes) == 0);
#if defined(SK_IMAGE_BATCH_THREADS)
        if (i == 0) assert(single.active_tile_count == 0);
        else assert(single.active_tile_count > 1 && single.index_capacity == 0);
#endif
    }
    sk_image_batch_destroy(&single);
    sk_canvas_destroy(&sparse);
    sk_canvas_destroy(&expected);
    sk_image_batch_destroy(&parallel);
    sk_image_batch_destroy(&serial);
    puts("ok");
    return 0;
}
"#,
    );
}

fn check_raster(harness: &str) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for track_damage in [false, true] {
        let mut visual = String::from(
            "#include <stdint.h>\n#include <stdbool.h>\n#include <stdio.h>\n#include <stdlib.h>\n#include <string.h>\n#include <math.h>\n\
             typedef int64_t SkInt;\ntypedef struct { float x, y; } Vec2;\n",
        );
        if track_damage {
            visual.push_str("#define SK_WIN32_CANVAS_DAMAGE\n");
        }
        // Exercise the actual Canvas core before feature pruning, without a window backend.
        runtime_visual::emit_visual_runtime(&mut visual, false);
        let c = format!(
            "{visual}\n{}\n{}\n{}\n#undef realloc\n#undef _beginthreadex\n#undef pthread_create\n{harness}",
            include_str!("../src/codegen/canvas_image.c"),
            r#"
static int successful_batch_reallocs = -1;
static void *batch_test_realloc(void *ptr, size_t size) {
    if (successful_batch_reallocs == 0) return NULL;
    if (successful_batch_reallocs > 0) --successful_batch_reallocs;
    return realloc(ptr, size);
}
#define realloc batch_test_realloc

#if defined(_WIN32) || defined(__unix__) || defined(__APPLE__)
static int successful_batch_threads = -1;
static bool batch_test_can_start_thread(void) {
    if (successful_batch_threads == 0) return false;
    if (successful_batch_threads > 0) --successful_batch_threads;
    return true;
}
#endif
#if defined(_WIN32)
#include <process.h>
#define _beginthreadex(...) (batch_test_can_start_thread() ? _beginthreadex(__VA_ARGS__) : 0)
#elif defined(__unix__) || defined(__APPLE__)
#include <errno.h>
#include <pthread.h>
#define pthread_create(...) (batch_test_can_start_thread() ? pthread_create(__VA_ARGS__) : EAGAIN)
#endif
"#,
            include_str!("../src/codegen/canvas_image_batch.c")
        );
        for opt in ["-O0", "-O2"] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
            support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["ok"]);
        }
    }
}
