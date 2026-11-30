mod support;

fn execute_case(source: &str, suffix: &str, flags: &[&str]) -> std::process::Output {
    let cc = support::compiler().expect("native compiler required for Canvas contracts");
    let workspace = support::Workspace::new();
    let c = format!("{}\n{suffix}", support::generate(source));
    let mut flags = flags.to_vec();
    if support::audit_sanitizer_mode().as_deref() == Some("address,undefined") {
        flags.push("-fsanitize=float-cast-overflow");
    }
    let exe = support::build(&cc, &c, &workspace.0, &flags).expect("compile Canvas contract");
    support::execute(&exe, &workspace.0, &[], "")
}

#[test]
fn excessive_geometry_fails_before_cast_or_rasterization() {
    let cases = [
        include_str!("../docs/repros/canvas-radius-overflow.skd"),
        include_str!("../docs/repros/canvas-coordinate-range.skd"),
        "Canvas frame = canvas(1, 1)\nnew Vec2 a = {x = 0.0, y = 0.0}\nnew Vec2 b = {x = 1000000000000000000000000000000.0, y = 0.0}\nframe.line(a, b, Color.terminal_white)",
        "Canvas frame = canvas(1, 1)\nframe.rect(rect(0.0, 0.0, 1000000000000000000000000000000.0, 1.0), Color.terminal_white)",
        "Canvas frame = canvas(1, 1)\nframe.fill_rect(rect(1000000000000000000000000000000.0, 0.0, 1.0, 1.0), Color.terminal_white)",
        "Canvas frame = canvas(1, 1)\nnew Vec2 a = {x = 0.0, y = 0.0}\nframe.circle(a, 4000000000.0, Color.terminal_white)",
    ];
    for flags in [vec![], vec!["-O2"]] {
        for source in cases {
            let output = execute_case(source, "", &flags);
            assert!(!output.status.success(), "{source}");
            let error = String::from_utf8_lossy(&output.stderr);
            assert!(error.contains("Runtime error: [SC-RT-330]"), "{error}");
            assert!(error.contains("rounded geometry"), "{error}");
            assert!(!error.contains("runtime error:"), "{error}");
        }
    }
}

#[test]
fn nonfinite_geometry_is_a_coded_error() {
    for expression in ["NAN", "INFINITY", "-INFINITY"] {
        for operation in [
            "pixel",
            "circle",
            "fill_circle",
            "line",
            "rect",
            "fill_rect",
        ] {
            let statement = match operation {
                "pixel" => "frame.pixel(point, Color.terminal_white)",
                "line" => "frame.line(origin, point, Color.terminal_white)",
                "circle" => "frame.circle(origin, unusual(), Color.terminal_white)",
                "fill_circle" => "frame.fill_circle(origin, unusual(), Color.terminal_white)",
                "rect" => "frame.rect(rect(unusual(), 0.0, 1.0, 1.0), Color.terminal_white)",
                _ => "frame.fill_rect(rect(unusual(), 0.0, 1.0, 1.0), Color.terminal_white)",
            };
            let source = format!(
                "external fn unusual() returns f32\nCanvas frame = canvas(2, 2)\nnew Vec2 origin = {{x = 0.0, y = 0.0}}\nnew Vec2 point = {{x = unusual(), y = 0.0}}\n{statement}"
            );
            let output = execute_case(
                &source,
                &format!("#include <math.h>\nfloat unusual(void) {{ return {expression}; }}"),
                &["-O2"],
            );
            assert!(!output.status.success(), "{operation} {expression}");
            let error = String::from_utf8_lossy(&output.stderr);
            assert!(error.contains("[SC-RT-330]"), "{error}");
            assert!(!error.contains("runtime error:"), "{error}");
        }
    }
}

#[test]
fn rounded_boundaries_and_normal_geometry_remain_valid() {
    let source = r#"
external fn inspect() returns Bool
Canvas frame = canvas(4, 4)
new Vec2 origin = {x = 1.0, y = 1.0}
frame.pixel(origin, Color.terminal_white)
frame.line(origin, origin, Color.terminal_white)
frame.circle(origin, 1.0, Color.terminal_white)
frame.fill_circle(origin, 1.0, Color.terminal_white)
frame.rect(rect(0.0, 0.0, 4.0, 4.0), Color.terminal_white)
frame.fill_rect(rect(0.0, 0.0, 4.0, 4.0), Color.terminal_white)
output(inspect())
"#;
    let suffix = r#"
bool inspect(void) {
    return sk_visual_round(2147483647.0) == INT64_C(2147483647)
        && sk_visual_round(-2147483647.0) == -INT64_C(2147483647)
        && sk_visual_round(0.5) == 1 && sk_visual_round(-0.5) == -1
        && sk_visual_round(0.49) == 0 && sk_visual_round(-0.49) == 0;
}
"#;
    for flags in [vec![], vec!["-O2"]] {
        support::assert_lines(&execute_case(source, suffix, &flags), &["true"]);
    }
}

#[test]
fn translucent_outlines_blend_each_covered_pixel_once() {
    let source = r#"
external fn inspect() returns Bool
Canvas dependency = canvas(1, 1)
output(inspect())
"#;
    let suffix = r#"
static bool once(const SkCanvas *canvas) {
    for (int64_t y = 0; y < canvas->height; ++y)
        for (int64_t x = 0; x < canvas->width; ++x) {
            SkColor pixel = sk_color_unpack(canvas->pixels[y * canvas->width + x]);
            if (pixel.r != 0 && pixel.r != 128) return false;
            if (pixel.g != pixel.r || pixel.b != pixel.r || pixel.a != 255) return false;
        }
    return true;
}
bool inspect(void) {
    SkCanvas canvas = sk_canvas_create(17, 17);
    SkColor ink = sk_color(255, 255, 255, 128);
    bool ok = true;
    for (int width = 1; width <= 9; ++width)
        for (int height = 1; height <= 9; ++height) {
            sk_canvas_clear(&canvas, sk_color(0, 0, 0, 255));
            sk_canvas_rect(&canvas, sk_rect(1, 1, width, height), ink);
            int count = 0;
            for (int y = 0; y < 17; ++y)
                for (int x = 0; x < 17; ++x)
                    if (sk_color_unpack(canvas.pixels[y * 17 + x]).r != 0) ++count;
            int expected = width == 1 ? height : height == 1 ? width : 2 * width + 2 * height - 4;
            ok = ok && once(&canvas) && count == expected;
        }
    for (int radius = 0; radius <= 8; ++radius) {
        sk_canvas_clear(&canvas, sk_color(0, 0, 0, 255));
        sk_canvas_circle(&canvas, (Vec2){8, 8}, (float)radius, ink);
        ok = ok && once(&canvas);
    }
    sk_canvas_destroy(&canvas);
    return ok;
}
"#;
    for flags in [vec![], vec!["-O2"]] {
        support::assert_lines(&execute_case(source, suffix, &flags), &["true"]);
    }
}

#[test]
fn packed_alpha_blend_matches_scalar_rounding_for_all_channel_values() {
    let source = r#"
external fn inspect() returns Bool
Canvas dependency = canvas(1, 1)
output(inspect())
"#;
    let suffix = r#"
static uint8_t blend_channel(uint8_t source, uint8_t target, uint8_t alpha) {
    return (uint8_t)((source * alpha + target * (255 - alpha) + 127) / 255);
}

bool inspect(void) {
    for (int a = 0; a < 256; ++a) {
        for (int s = 0; s < 256; ++s) {
            for (int d = 0; d < 256; ++d) {
                SkColor source = {(uint8_t)s, (uint8_t)(255 - d), (uint8_t)(255 - s), (uint8_t)a};
                SkColor target = {(uint8_t)d, (uint8_t)s, (uint8_t)(255 - d), (uint8_t)(s + d)};
                SkColor expected = {
                    blend_channel(source.r, target.r, source.a),
                    blend_channel(source.g, target.g, source.a),
                    blend_channel(source.b, target.b, source.a),
                    blend_channel(255, target.a, source.a)
                };
                uint32_t pixel = sk_color_pack(target);
                sk_canvas_blend_pixel_at(&pixel, source);
                if (pixel != sk_color_pack(expected)) return false;
            }
        }
    }
    return true;
}
"#;
    for flags in [vec![], vec!["-O2"]] {
        support::assert_lines(&execute_case(source, suffix, &flags), &["true"]);
    }
}

#[test]
fn alpha_overdraw_reproducer_matches_single_pixel() {
    for flags in [vec![], vec!["-O2"]] {
        let output = execute_case(
            include_str!("../docs/repros/canvas-alpha-overdraw.skd"),
            "",
            &flags,
        );
        assert!(output.status.success());
        let stdout = String::from_utf8(output.stdout).unwrap();
        let values: Vec<_> = stdout.lines().collect();
        assert_eq!(values.len(), 5);
        assert_eq!(values[0], values[1]);
        assert_eq!(values[0], values[2]);
        assert_eq!(&values[3..], &["true", "true"]);
    }
}

#[test]
fn clipped_rasterization_preserves_unclipped_pixel_coverage() {
    let source =
        "external fn inspect() returns Bool\nCanvas dependency = canvas(1, 1)\noutput(inspect())";
    let suffix = r#"
static void reference_line(SkCanvas *canvas, int64_t x0, int64_t y0, int64_t x1, int64_t y1, SkColor ink) {
    int64_t dx = x1 >= x0 ? x1 - x0 : x0 - x1, sx = x0 < x1 ? 1 : -1;
    int64_t dy = -(y1 >= y0 ? y1 - y0 : y0 - y1), sy = y0 < y1 ? 1 : -1;
    int64_t error = dx + dy;
    for (;;) {
        sk_canvas_blend_pixel(canvas, x0, y0, ink);
        if (x0 == x1 && y0 == y1) return;
        int64_t twice = 2 * error;
        if (twice >= dy) { error += dy; x0 += sx; }
        if (twice <= dx) { error += dx; y0 += sy; }
    }
}
static void reference_circle(SkCanvas *canvas, int64_t cx, int64_t cy, int64_t r, SkColor ink) {
    int64_t x = r, y = 0, error = 1 - x;
    while (x >= y) {
        sk_canvas_circle_octants(canvas, cx, cy, x, y, ink);
        ++y;
        if (error < 0) error += 2 * y + 1;
        else { --x; error += 2 * (y - x) + 1; }
    }
}
bool inspect(void) {
    SkCanvas a = sk_canvas_create(9, 7), b = sk_canvas_create(9, 7);
    SkColor empty = sk_color(0, 0, 0, 255), ink = sk_color(255, 255, 255, 128);
    bool ok = true;
    for (int r = 0; r <= 1024; ++r) {
        int64_t x = r, y = 0, error = 1 - x;
        while (x >= y) {
            ok = ok && sk_canvas_circle_x(r, y) == x;
            ++y;
            if (error < 0) error += 2 * y + 1;
            else { --x; error += 2 * (y - x) + 1; }
        }
    }
    for (int x0 = -3; x0 <= 11; ++x0)
        for (int y0 = -3; y0 <= 9; ++y0)
            for (int x1 = -3; x1 <= 11; ++x1)
                for (int y1 = -3; y1 <= 9; ++y1) {
                    sk_canvas_clear(&a, empty); sk_canvas_clear(&b, empty);
                    sk_canvas_line(&a, (Vec2){x0, y0}, (Vec2){x1, y1}, ink);
                    reference_line(&b, x0, y0, x1, y1, ink);
                    ok = ok && memcmp(a.pixels, b.pixels, 9 * 7 * sizeof(uint32_t)) == 0;
                }
    for (int cx = -12; cx <= 12; ++cx)
        for (int cy = -12; cy <= 12; ++cy)
            for (int r = 0; r <= 24; ++r) {
                sk_canvas_clear(&a, empty); sk_canvas_clear(&b, empty);
                sk_canvas_circle(&a, (Vec2){cx, cy}, (float)r, ink);
                reference_circle(&b, cx, cy, r, ink);
                ok = ok && memcmp(a.pixels, b.pixels, 9 * 7 * sizeof(uint32_t)) == 0;
                sk_canvas_clear(&a, empty); sk_canvas_clear(&b, empty);
                sk_canvas_fill_circle(&a, (Vec2){cx, cy}, (float)r, ink);
                for (int y = -r; y <= r; ++y)
                    for (int x = -r; x <= r; ++x)
                        if (x * x + y * y <= r * r) sk_canvas_blend_pixel(&b, cx + x, cy + y, ink);
                ok = ok && memcmp(a.pixels, b.pixels, 9 * 7 * sizeof(uint32_t)) == 0;
            }
    /* At this scale, double rounds r*r - 1 to r*r. Only y = 0 covers
     * column 64, which is the far edge of the circle. */
    SkCanvas edge = sk_canvas_create(65, 2);
    sk_canvas_clear(&edge, empty);
    sk_canvas_fill_circle(&edge, (Vec2){-1073741760.0f, 0}, 1073741824.0f, ink);
    ok = ok && edge.pixels[64] != sk_color_pack(empty)
            && edge.pixels[65 + 63] != sk_color_pack(empty)
            && edge.pixels[65 + 64] == sk_color_pack(empty);
    sk_canvas_destroy(&edge);
    for (int left = -4; left <= 12; ++left)
        for (int top = -4; top <= 10; ++top)
            for (int width = 1; width <= 16; ++width) {
                sk_canvas_clear(&a, empty); sk_canvas_clear(&b, empty);
                sk_canvas_fill_rect(&a, sk_rect(left, top, width, 5), ink);
                for (int y = top; y < top + 5; ++y)
                    for (int x = left; x < left + width; ++x) sk_canvas_blend_pixel(&b, x, y, ink);
                ok = ok && memcmp(a.pixels, b.pixels, 9 * 7 * sizeof(uint32_t)) == 0;
            }
    sk_canvas_destroy(&a); sk_canvas_destroy(&b);
    return ok;
}
"#;
    for flags in [vec![], vec!["-O2"]] {
        support::assert_lines(&execute_case(source, suffix, &flags), &["true"]);
    }
}

#[test]
fn large_geometry_work_is_bounded_by_viewport_not_requested_extent() {
    let source =
        "external fn inspect() returns Bool\nCanvas dependency = canvas(1, 1)\noutput(inspect())";
    let c = support::generate(source);
    let seam = "static inline void sk_canvas_blend_pixel_at(uint32_t *pixel, SkColor source) {";
    assert_eq!(c.matches(seam).count(), 1);
    let c = format!(
        "static unsigned long long attempts;\n{}",
        c.replace(seam, &format!("{seam}\n    ++attempts;"))
    );
    let suffix = r#"
bool inspect(void) {
    SkCanvas canvas = sk_canvas_create(8, 8);
    SkColor ink = sk_color(255, 255, 255, 128);
    bool ok = true;
    for (int64_t extent = 32; extent <= 1073741824; extent *= 32) {
        attempts = 0;
        sk_canvas_fill_rect(&canvas, sk_rect(1000, 1000, extent, extent), ink);
        ok = ok && attempts == 0;
        attempts = 0;
        sk_canvas_fill_rect(&canvas, sk_rect(-extent / 2, -extent / 2, extent, extent), ink);
        ok = ok && attempts == 64;
        attempts = 0;
        sk_canvas_fill_rect(&canvas, sk_rect(-extent / 2, -extent / 2, extent, extent),
                            (SkColor){255, 255, 255, 0});
        ok = ok && attempts == 0;
        attempts = 0;
        sk_canvas_fill_circle(&canvas, (Vec2){0, 0}, extent, ink);
        ok = ok && attempts == 64;
        attempts = 0;
        sk_canvas_rect(&canvas, sk_rect(-extent / 2, -extent / 2, extent, extent), ink);
        ok = ok && attempts == 0;
        attempts = 0;
        sk_canvas_line(&canvas, (Vec2){-extent, -extent}, (Vec2){extent, extent}, ink);
        ok = ok && attempts == 8;
        attempts = 0;
        sk_canvas_circle(&canvas, (Vec2){0, 0}, extent, ink);
        ok = ok && attempts <= 32 * (canvas.width + canvas.height);
    }
    sk_canvas_destroy(&canvas);
    return ok;
}
"#;
    let cc = support::compiler().expect("native compiler");
    for flags in [vec![], vec!["-O2"]] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &format!("{c}\n{suffix}"), &workspace.0, &flags).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["true"]);
    }
}
