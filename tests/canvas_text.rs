mod support;

fn run(source: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    let program = support::frontend(source).unwrap();
    let unicode =
        v01::codegen::transpile_unicode_carrier_slice(&program, Default::default()).unwrap();
    for c in [support::generate(source), unicode] {
        assert!(
            !c.contains("StretchDIBits"),
            "text must work without Window"
        );
        for opt in ["-O0", "-O2"] {
            let workspace = support::Workspace::new();
            let exe = support::build(
                &cc,
                &c,
                &workspace.0,
                &[
                    opt,
                    "-Werror=implicit-function-declaration",
                    "-Werror=incompatible-pointer-types",
                ],
            )
            .unwrap();
            support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
        }
    }
}

#[test]
fn scalar_metrics_handle_cyrillic_fallback_and_multiline() {
    run(
        r#"
Canvas frame = canvas(80, 32)
new Vec2 empty = frame.measure_text("")
new Vec2 russian = frame.measure_text("Привет Ёё")
new Vec2 fallback = frame.measure_text("中🙂")
new Vec2 multiline = frame.measure_text("A\r\nB\rC\n", 2)
new Vec2 tabs = frame.measure_text("A\tB")
output(empty.x, "|", empty.y)
output(russian.x, "|", russian.y)
output(fallback.x, "|", fallback.y)
output(multiline.x, "|", multiline.y)
output(tabs.x, "|", tabs.y)
frame.text({x = 0.0, y = 0.0}, "Привет Ёё", Color.white)
"#,
        &[
            "0.000000|0.000000",
            "54.000000|8.000000",
            "12.000000|8.000000",
            "12.000000|64.000000",
            "30.000000|8.000000",
        ],
    );
}

#[test]
fn glyph_pixels_and_clipping_match_independent_reference() {
    run(
        r#"
Canvas actual = canvas(11, 13)
Canvas expected = canvas(11, 13)
new Color ink = color(80, 160, 240, 128)
actual.clear(Color.black)
expected.clear(Color.black)
// A at scale 2, shifted outside the viewport. Reference rows:
// 01110 / 10001 / 10001 / 11111 / 10001 / 10001 / 10001.
actual.text({x = -3.0, y = -1.0}, "A", ink, 2)
new Int y = 0
while y < 13 {
    new Int x = 0
    while x < 11 {
        new Int col = (x + 3) / 2
        new Int row = (y + 1) / 2
        new Bool covered = false
        if col < 5 {
            if row == 0 {
                covered = col > 0 and col < 4
            } else {
                if row == 3 {
                    covered = true
                } else {
                    covered = col == 0 or col == 4
                }
            }
        }
        if covered { expected.pixel({x = x, y = y}, ink) }
        x = x + 1
    }
    y = y + 1
}
output(actual.checksum() == expected.checksum())
"#,
        &["true"],
    );
}

#[test]
fn russian_glyphs_are_not_fallback_and_yo_is_distinct() {
    run(
        r#"
Canvas first = canvas(6, 8)
Canvas second = canvas(6, 8)
first.text({x = 0.0, y = 0.0}, "Ё", Color.white)
second.text({x = 0.0, y = 0.0}, "Е", Color.white)
output(first.checksum() != second.checksum())
first.clear(Color.transparent)
second.clear(Color.transparent)
first.text({x = 0.0, y = 0.0}, "ё", Color.white)
second.text({x = 0.0, y = 0.0}, "е", Color.white)
output(first.checksum() != second.checksum())
first.clear(Color.transparent)
second.clear(Color.transparent)
first.text({x = 0.0, y = 0.0}, "Я", Color.white)
second.text({x = 0.0, y = 0.0}, "中", Color.white)
output(first.checksum() != second.checksum())
"#,
        &["true", "true", "true"],
    );
}

#[test]
fn text_read_borrows_work_and_measurement_does_not_draw() {
    run(
        r#"
fn paint(edit Canvas frame, view Text caption) {
    frame.text({x = 0.0, y = 0.0}, caption, Color.white)
}
fn measure(view Canvas frame, view Text caption) returns Vec2 {
    return frame.measure_text(caption, 2)
}
Canvas frame = canvas(30, 16)
new Text caption = concat("Ё", "ж")
new Int before = frame.checksum()
new Vec2 size = measure(view frame, view caption)
output(size.x, "|", size.y, "|", before == frame.checksum())
paint(edit frame, view caption)
output(before != frame.checksum())
"#,
        &["24.000000|16.000000|true", "true"],
    );
}

#[test]
fn frontend_rejects_invalid_calls_and_readonly_drawing() {
    for source in [
        "Canvas f = canvas(8,8)\nf.text({x=0.0,y=0.0}, 1, Color.white)",
        "Canvas f = canvas(8,8)\nf.text({x=0.0,y=0.0}, \"x\", Color.white, 1.5)",
        "Canvas f = canvas(8,8)\nf.text({x=0.0,y=0.0}, \"x\")",
        "Canvas f = canvas(8,8)\nf.measure_text(\"x\", 1, 2)",
        "fn paint(view Canvas f) { f.text({x=0.0,y=0.0}, \"x\", Color.white) }",
    ] {
        assert!(support::frontend(source).is_err(), "accepted {source}");
    }
}

#[test]
fn explicit_length_literal_preserves_nul() {
    run(
        r#"
Canvas frame = canvas(24, 8)
new Vec2 size = frame.measure_text("A\0Б")
output(size.x, "|", size.y)
frame.text({x = 0.0, y = 0.0}, "A\0Б", Color.white)
Canvas expected = canvas(24, 8)
expected.text({x = 0.0, y = 0.0}, "A中Б", Color.white)
output(frame.checksum() == expected.checksum())
"#,
        &["18.000000|8.000000", "true"],
    );
}

#[test]
fn temporary_list_and_record_text_values_remain_live() {
    run(
        r#"
struct Panel { Text caption }
new Panel panel = {caption = "Ёж"}
new Text List captions = ["Я", "ё"]
Canvas frame = canvas(24, 16)
new Vec2 record_size = frame.measure_text(panel.caption)
new Vec2 list_size = frame.measure_text(captions[1])
new Vec2 temporary_size = frame.measure_text(concat("Ё", "ж"))
frame.text({x = 0.0, y = 0.0}, concat("При", "вет"), Color.white)
output(record_size.x, "|", list_size.x, "|", temporary_size.x)
"#,
        &["12.000000|6.000000|12.000000"],
    );
}

#[test]
fn unicode_text_bindings_preserve_nul_and_late_argument_edit_snapshots() {
    let source = r#"
fn change(edit Text caption) returns Int {
    caption = "changed"
    return 1
}
fn make() returns Canvas {
    Canvas f = canvas(30, 8)
    return move f
}
Canvas actual = make()
Canvas expected = canvas(30, 8)
new Text caption = concat("Ё", "\0я")
new Vec2 size = actual.measure_text(caption)
output(size.x, "|", size.y)
actual.text({x=0.0,y=0.0}, caption, Color.white, change(edit caption))
expected.text({x=0.0,y=0.0}, "Ё\0я", Color.white)
output(actual.checksum() == expected.checksum(), "|", caption)
Canvas transferred = move actual
output(transferred.checksum() == expected.checksum())
"#;
    let program = support::frontend(source).unwrap();
    let c = v01::codegen::transpile_unicode_carrier_slice(&program, Default::default()).unwrap();
    let c = support::check_heap_allocations_at_exit(&c)
        .replace(
            "if (!canvas.pixels)",
            "if (canvas.pixels) ++sk_test_canvases; if (!canvas.pixels)",
        )
        .replace(
            "free(canvas->pixels);",
            "if (canvas->pixels) --sk_test_canvases; free(canvas->pixels);",
        )
        .replace(
            "if (sk_test_allocations)",
            "if (sk_test_allocations || sk_test_canvases)",
        );
    let c = format!("static int sk_test_canvases;\n{c}");
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(
            &cc,
            &c,
            &workspace.0,
            &[
                opt,
                "-Werror=implicit-function-declaration",
                "-Werror=incompatible-pointer-types",
            ],
        )
        .unwrap();
        support::assert_lines(
            &support::execute(&exe, &workspace.0, &[], ""),
            &["18.000000|8.000000", "true|changed", "true"],
        );
    }
}

#[test]
fn unicode_canvas_primitives_match_the_existing_backend() {
    let source = r##"
Canvas frame = canvas(16, 16)
new Color background = color_hex("#1d1f21", 255)
new Rect panel = rect(1.0, 1.0, 14.0, 14.0)
new Vec2 center = {x = 8.0, y = 8.0}
frame.clear(background)
frame.pixel({x = 0.0, y = 0.0}, Color.white)
frame.fill_rect(panel, Color.terminal_blue)
frame.rect(rect(-2.0, -2.0, 8.0, 8.0), Color.terminal_green)
frame.circle(center, 5.0, Color.terminal_bright_yellow)
frame.fill_circle(center, 2.0, color(213, 78, 83, 192))
frame.line({x = -10.0, y = 8.0}, {x = 30.0, y = 0.0}, Color.white)
output(frame.checksum())
"##;
    let program = support::frontend(source).unwrap();
    let legacy = support::generate(source);
    let unicode =
        v01::codegen::transpile_unicode_carrier_slice(&program, Default::default()).unwrap();
    assert!(!unicode.contains("StretchDIBits"));
    assert!(!unicode.contains("sk_canvas_font"));
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let mut outputs = Vec::new();
        for c in [&legacy, &unicode] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, c, &workspace.0, &[opt]).unwrap();
            let result = support::execute(&exe, &workspace.0, &[], "");
            assert!(result.status.success(), "{:?}", result);
            outputs.push(result.stdout);
        }
        assert_eq!(outputs[0], outputs[1]);
    }
}

#[test]
fn unicode_window_example_compiles_with_the_presenter() {
    let program = support::frontend(include_str!("../examples/canvas-text/src/main.skd")).unwrap();
    let c = v01::codegen::transpile_unicode_carrier_slice(&program, Default::default()).unwrap();
    assert!(c.contains("StretchDIBits"));
    if !support::canvas_window_supported() {
        return;
    }
    let Some(cc) = support::compiler() else {
        return;
    };
    let workspace = support::Workspace::new();
    let flags: &[&str] = if cfg!(windows) {
        &["-lgdi32", "-luser32"]
    } else {
        &[]
    };
    support::build(&cc, &c, &workspace.0, flags).unwrap();
}

#[test]
fn unicode_window_move_and_present_error_handlers_work() {
    if !cfg!(windows) {
        return;
    }
    let source = r#"
external fn fail_next_device_context()
external fn fail_next_upload()
external fn retried_dirty_upload() returns Bool
external fn upload_count() returns i32
external fn uploaded_glyph_bounds() returns Bool
fn create() returns Window {
    Window w = windows.open("Canvas text test", 32, 16)
    return move w
}
Canvas f = canvas(32, 16)
Window first = create()
Window w = move first
f.text({x=0.0,y=0.0}, "Ёж", Color.white)
w.present(edit f)
f.text({x=0.0,y=0.0}, "   ", Color.white)
w.present(edit f)
output(upload_count())
// Only the empty left column of the exclamation mark is visible.
f.text({x=31.0,y=0.0}, "!", Color.white)
w.present(edit f)
output(upload_count())
f.text({x=29.0,y=0.0}, "!", Color.white)
w.present(edit f)
output(upload_count())
output(uploaded_glyph_bounds())
new Vec2 spaces = f.measure_text("   ")
output(spaces.x == 18.0)
f.fill_rect(rect(19, 5, 2, 3), Color.white)
fail_next_device_context()
w.present(edit f) on error { output("context failed") }
fail_next_upload()
w.present(edit f) on error { output("transfer failed") }
w.present(edit f)
output(retried_dirty_upload())
w.close()
w.present(edit f) on error { output("closed") }
output("ok")
"#;
    let program = support::frontend(source).unwrap();
    let c = v01::codegen::transpile_unicode_carrier_slice(&program, Default::default()).unwrap();
    let seam = "static int64_t sk_window_present(SkWindow *window, SkCanvas *canvas) {";
    assert_eq!(c.matches(seam).count(), 1);
    let hook = r#"
static bool fail_context, fail_upload, retry_pending, retry_matched;
static int32_t uploads;
static bool glyph_bounds;

int32_t upload_count(void) { return uploads; }
bool uploaded_glyph_bounds(void) { return glyph_bounds; }
void fail_next_device_context(void) { fail_context = true; }
void fail_next_upload(void) { fail_upload = true; }
bool retried_dirty_upload(void) { return retry_matched; }

static HDC observe_device_context(HWND hwnd) {
    if (!fail_context) return GetDC(hwnd);
    fail_context = false;
    return NULL;
}

static int observe_upload(HDC dc, int x, int y, int width, int height,
        int sx, int sy, int sw, int sh, const void *pixels,
        const BITMAPINFO *band, UINT use, DWORD operation) {
    ++uploads;
    if (fail_upload) {
        fail_upload = false;
        retry_pending = true;
        return (int)GDI_ERROR;
    }
    int lines = StretchDIBits(dc, x, y, width, height, sx, sy, sw, sh,
                              pixels, band, use, operation);
    glyph_bounds = lines > 0 && x == 31 && y == 0 && width == 1 && height == 7;
    if (retry_pending) {
        retry_pending = false;
        retry_matched = lines > 0 && x == 19 && y == 5 && width == 2 && height == 3;
    }
    return lines;
}
#define StretchDIBits observe_upload
#define GetDC observe_device_context
"#;
    let c = c.replacen(seam, &format!("{hook}{seam}"), 1);
    let Some(cc) = support::compiler() else {
        return;
    };
    let workspace = support::Workspace::new();
    let exe = support::build(&cc, &c, &workspace.0, &["-lgdi32", "-luser32"]).unwrap();
    support::assert_lines(
        &support::execute(&exe, &workspace.0, &[], ""),
        &[
            "1",
            "1",
            "2",
            "true",
            "true",
            "context failed",
            "transfer failed",
            "true",
            "closed",
            "ok",
        ],
    );
}

#[test]
fn invalid_scale_geometry_and_utf8_are_coded_runtime_errors() {
    let Some(cc) = support::compiler() else {
        return;
    };
    for statement in [
        "f.text({x=0.0,y=0.0}, \"x\", Color.white, 0)",
        "f.measure_text(\"\", -1)",
        "f.measure_text(\"x\", 268435456)",
        "f.text({x=3000000000.0,y=0.0}, \"x\", Color.white)",
        "f.text({x=0.0,y=0.0}, \"\\xff\", Color.white)",
        "f.measure_text(\"AB\", 268435455)",
    ] {
        let c = support::generate(&format!("Canvas f = canvas(8,8)\n{statement}"));
        for opt in ["-O0", "-O2"] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
            let result = support::execute(&exe, &workspace.0, &[], "");
            assert!(!result.status.success(), "accepted {statement}");
            assert!(
                String::from_utf8_lossy(&result.stderr).contains("SC-RT-330"),
                "{statement}: {:?}",
                result
            );
        }
    }
}

#[test]
fn huge_scaled_glyph_clips_to_viewport_before_pixel_loops() {
    run(
        r#"
Canvas actual = canvas(8, 8)
Canvas expected = canvas(8, 8)
// The upper horizontal stroke of A covers this entire viewport.
actual.text({x = -300000000.0, y = 0.0}, "A", Color.white, 268435455)
expected.clear(Color.white)
output(actual.checksum() == expected.checksum())
actual.text({x = 300000000.0, y = 0.0}, "A", Color.white)
output(actual.checksum() == expected.checksum())
actual.text({x = -300000000.0, y = 0.0}, "A", color(0, 0, 0, 0), 268435455)
output(actual.checksum() == expected.checksum())
"#,
        &["true", "true", "true"],
    );
}

#[test]
fn new_unicode_carrier_draws_nul_cyrillic_and_fallback_without_allocating() {
    let mut c = support::generate(
        r#"
external fn verify_carrier() returns Bool
Canvas f = canvas(24, 8)
new Vec2 size = f.measure_text("carrier")
output(verify_carrier())
"#,
    );
    c.push_str(r#"
bool verify_carrier(void) {
    const unsigned char bytes[] = {0xd0,0x81,0,0xf0,0x9f,0x99,0x82}; /* Yo, NUL, smile */
    SkUnicodeTextBinding binding = sk_unicode_binding_empty(NULL);
    SkUnicodeTextError error;
    if (!sk_unicode_binding_assign_utf8(&binding, bytes, sizeof(bytes), SIZE_MAX, &error)) return false;
    SkCanvas first = sk_canvas_create(18,8), second = sk_canvas_create(18,8);
    SkCanvasTextView text = sk_canvas_unicode_text_argument(sk_unicode_argument(binding.value));
    Vec2 size = sk_canvas_measure_text(&first, text, 1);
    sk_canvas_text(&first, (Vec2){0,0}, text, Color_white, 1);
    sk_canvas_draw_glyph(&second, 0,0,sk_canvas_glyph(0x401),Color_white,1);
    sk_canvas_draw_glyph(&second, 6,0,sk_canvas_missing_glyph,Color_white,1);
    sk_canvas_draw_glyph(&second,12,0,sk_canvas_missing_glyph,Color_white,1);
    bool ok = size.x == 18 && size.y == 8 && sk_canvas_checksum(&first) == sk_canvas_checksum(&second);
    sk_canvas_destroy(&first); sk_canvas_destroy(&second); sk_unicode_binding_drop(&binding);
    return ok;
}
"#);
    // No allocation is needed after carrier and framebuffer creation.
    c = c
        .replace(
            "Vec2 size = sk_canvas_measure_text(&first",
            "sk_test_forbid_allocations = true; Vec2 size = sk_canvas_measure_text(&first",
        )
        .replace(
            "sk_canvas_destroy(&first);",
            "sk_test_forbid_allocations = false; sk_canvas_destroy(&first);",
        );
    // Instrument all allocator entry points rather than only the text draw helper.
    c = c
        .replace("calloc(", "sk_test_calloc(")
        .replace("malloc(", "sk_test_malloc(")
        .replace("realloc(", "sk_test_realloc(");
    let prefix = "#include <stdlib.h>\nstatic int sk_test_forbid_allocations;\nstatic void* sk_test_calloc(size_t n,size_t s) { if (sk_test_forbid_allocations) abort(); return calloc(n,s); }\nstatic void* sk_test_malloc(size_t n) { if (sk_test_forbid_allocations) abort(); return malloc(n); }\nstatic void* sk_test_realloc(void *p,size_t n) { if (sk_test_forbid_allocations) abort(); return realloc(p,n); }\n";
    let c = format!("{prefix}{c}");
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["true"]);
    }
}
