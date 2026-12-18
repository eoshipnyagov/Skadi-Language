use std::fs;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use v01::codegen::{ensure_codegen_supported, transpile_program_to_c};
use v01::lexer::lex;
use v01::parser::parse_program;
use v01::semantic_analysis::{semantic_analyze, semantic_style_warnings};

static NEXT_ARTIFACT: AtomicU64 = AtomicU64::new(0);

fn parse_ok(source: &str) -> v01::ast_nodes::Program {
    let tokens = lex(source).expect("lex Canvas source");
    parse_program(&tokens).expect("parse Canvas source")
}

fn semantic_ok(source: &str) -> v01::ast_nodes::Program {
    let program = parse_ok(source);
    semantic_analyze(&program).expect("semantic Canvas source");
    program
}

fn semantic_err(source: &str) -> String {
    let program = parse_ok(source);
    semantic_analyze(&program).expect_err("expected Canvas semantic error")
}

fn find_c_compiler() -> Option<&'static str> {
    ["gcc", "clang", "cc"]
        .iter()
        .find(|&&compiler| Command::new(compiler).arg("--version").output().is_ok())
        .copied()
}

fn canvas_window_supported() -> bool {
    if !cfg!(target_os = "linux") {
        return true;
    }
    Command::new("pkg-config")
        .args(["--exists", "sdl3"])
        .status()
        .is_ok_and(|status| status.success())
}

fn compile_and_run(compiler: &str, c_source: &str) -> std::process::Output {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_nanos();
    let sequence = NEXT_ARTIFACT.fetch_add(1, Ordering::Relaxed);
    let artifact = format!("{}_{}_{}", std::process::id(), stamp, sequence);
    let c_path = std::env::temp_dir().join(format!("skadi_canvas_{artifact}.c"));
    let mut exe_path = std::env::temp_dir().join(format!("skadi_canvas_{artifact}"));
    if cfg!(windows) {
        exe_path.set_extension("exe");
    }
    fs::write(&c_path, c_source).expect("write Canvas C");
    let mut compile_command = Command::new(compiler);
    compile_command
        .arg(&c_path)
        .arg("-o")
        .arg(&exe_path)
        .arg("-lm");
    if cfg!(windows) && c_source.contains("StretchDIBits") {
        compile_command.arg("-lgdi32").arg("-luser32");
    }
    let compile = compile_command.output().expect("compile Canvas C");
    assert!(
        compile.status.success(),
        "Canvas C compile failed: {}",
        String::from_utf8_lossy(&compile.stderr)
    );
    let run = Command::new(&exe_path).output().expect("run Canvas binary");
    let _ = fs::remove_file(c_path);
    let _ = fs::remove_file(exe_path);
    run
}

const HEADLESS_SCENE: &str = r##"
Canvas frame = canvas(16, 16)
new Color background = color_hex("#1d1f21", 255)
new Color accent = Color.terminal_bright_yellow
new Rect panel = rect(1.0, 1.0, 14.0, 14.0)
new Vec2 center = {x = 8.0, y = 8.0}

frame.clear(background)
frame.fill_rect(panel, Color.terminal_blue)
frame.rect(rect(-2.0, -2.0, 8.0, 8.0), Color.terminal_green)
frame.circle(center, 5.0, accent)
frame.fill_circle(center, 2.0, color(213, 78, 83, 192))
output(frame.checksum())
"##;

const WINDOW_SCENE: &str = r#"
Canvas frame = canvas(64, 48)
Window window = windows.open("Skadi Canvas", 64, 48)
frame.clear(Color.terminal_black)
frame.line({x = 4.0, y = 4.0}, {x = 59.0, y = 43.0}, Color.terminal_bright_cyan)
window.present(edit frame)
window.close()
"#;

const INPUT_SCENE: &str = include_str!("../examples/canvas-input/src/main.skd");

#[test]
fn window_input_snapshot_has_typed_keyboard_and_mouse_queries() {
    let program = semantic_ok(INPUT_SCENE);
    let c = transpile_program_to_c(&program);
    assert!(c.contains("sk_window_input(&window)"), "{c}");
    assert!(c.contains("sk_input_key(&controls, 87)"), "{c}");
    assert!(c.contains("sk_mouse_button(&mouse, 0)"), "{c}");
    assert!(c.contains("SkWindowState *state"), "{c}");
    assert!(c.contains("state->current = state->pending"), "{c}");
}

#[test]
fn window_input_rejects_wrong_key_and_button_types() {
    let bad_key = semantic_err(
        r#"
Window window = windows.open("Input", 8, 8)
new Input controls = window.input
new ButtonState state = controls.key("W")
"#,
    );
    assert!(bad_key.contains("SC-SEM-032"), "{bad_key}");
    assert!(bad_key.contains("expects Key"), "{bad_key}");

    let bad_button = semantic_err(
        r#"
Window window = windows.open("Input", 8, 8)
new Input controls = window.input
new MouseInput mouse = controls.mouse
new ButtonState state = mouse.button(Key.W)
"#,
    );
    assert!(bad_button.contains("SC-SEM-032"), "{bad_button}");
    assert!(bad_button.contains("MouseButton"), "{bad_button}");
}

#[test]
fn input_constants_lower_without_a_window() {
    let Some(compiler) = find_c_compiler() else {
        eprintln!("Skipping input constants e2e: no C compiler in PATH.");
        return;
    };
    let program = semantic_ok(
        r#"
if Key.W == Key.A {
    output("wrong")
} else {
    if MouseButton.Left == MouseButton.Left {
        output("ok")
    }
}
"#,
    );
    let c = transpile_program_to_c(&program);
    assert!(!c.contains("typedef struct { SkWindowState *state; } SkWindow"));
    let run = compile_and_run(compiler, &c);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "ok");
}

#[test]
fn input_methods_accept_read_only_function_borrows() {
    let Some(compiler) = find_c_compiler() else {
        eprintln!("Skipping borrowed input e2e: no C compiler in PATH.");
        return;
    };
    let program = semantic_ok(
        r#"
fn walking(view Input controls) returns Bool {
    new ButtonState state = controls.key(Key.W)
    return state.down
}

fn clicking(view MouseInput mouse) returns Bool {
    new ButtonState state = mouse.button(MouseButton.Left)
    return state.pressed
}

output("ok")
"#,
    );
    let c = transpile_program_to_c(&program);
    assert!(c.contains("sk_input_key(controls, 87)"), "{c}");
    assert!(c.contains("sk_mouse_button(mouse, 0)"), "{c}");
    let run = compile_and_run(compiler, &c);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "ok");
}

#[test]
fn window_input_preserves_fast_edges_and_resets_them_next_frame() {
    if !canvas_window_supported() {
        return;
    }
    let Some(compiler) = find_c_compiler() else {
        eprintln!("Skipping input frame e2e: no C compiler in PATH.");
        return;
    };
    let program = semantic_ok(
        r#"
external fn verify_input_frames() returns Bool

fn include_window_runtime() {
    Window window = windows.open("unused", 8, 8)
    window.close()
}

output(verify_input_frames())
"#,
    );
    let mut c = transpile_program_to_c(&program);
    c.push_str(
        r#"
bool verify_input_frames(void) {
    SkWindowState state = {0};
    SkWindow window = {&state};
    state.open = true;
    state.needs_snapshot = true;
    state.pending.keys[87].pressed = true;
    state.pending.keys[87].released = true;
    state.pending.mouse.buttons[0].pressed = true;
    state.pending.mouse.buttons[0].released = true;
    SkInput first = sk_window_input(&window);
    SkButtonState key = sk_input_key(&first, 87);
    SkButtonState button = sk_mouse_button(&first.mouse, 0);
    if (key.down || !key.pressed || !key.released) return false;
    if (button.down || !button.pressed || !button.released) return false;
    state.needs_snapshot = true;
    SkInput next = sk_window_input(&window);
    key = sk_input_key(&next, 87);
    button = sk_mouse_button(&next.mouse, 0);
    return !key.down && !key.pressed && !key.released &&
           !button.down && !button.pressed && !button.released;
}
"#,
    );
    let run = compile_and_run(compiler, &c);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "true");
}

#[cfg(windows)]
#[test]
fn win32_window_messages_feed_frame_input() {
    let Some(compiler) = find_c_compiler() else {
        eprintln!("Skipping Win32 input e2e: no C compiler in PATH.");
        return;
    };
    let program = semantic_ok(
        r#"
external fn verify_win32_input() returns Bool

fn include_window_runtime() {
    Window window = windows.open("unused", 8, 8)
    window.close()
}

output(verify_win32_input())
"#,
    );
    let mut c = transpile_program_to_c(&program);
    c.push_str(
        r#"
bool verify_win32_input(void) {
    SkWindow window = sk_window_open("Skadi input test", 8, 8);
    ShowWindow(window.state->hwnd, SW_HIDE);
    SkCanvas frame = sk_canvas_create(8, 8);
    HWND hwnd = window.state->hwnd;

    PostMessageA(hwnd, WM_KEYDOWN, 'W', 0);
    PostMessageA(hwnd, WM_KEYUP, 'W', 0);
    PostMessageA(hwnd, WM_MOUSEMOVE, 0, MAKELPARAM(3, 4));
    PostMessageA(hwnd, WM_MOUSEMOVE, 0, MAKELPARAM(5, 7));
    PostMessageA(hwnd, WM_LBUTTONDOWN, MK_LBUTTON, MAKELPARAM(5, 7));
    PostMessageA(hwnd, WM_LBUTTONUP, 0, MAKELPARAM(5, 7));
    PostMessageA(hwnd, WM_MOUSEWHEEL, MAKEWPARAM(0, WHEEL_DELTA), 0);
    bool ok = sk_window_is_open(&window);
    SkInput first = sk_window_input(&window);
    SkButtonState key = sk_input_key(&first, 'W');
    SkButtonState button = sk_mouse_button(&first.mouse, 0);
    ok = ok && !key.down && key.pressed && key.released;
    ok = ok && !button.down && button.pressed && button.released;
    ok = ok && first.mouse.position.x == 5 && first.mouse.position.y == 7;
    ok = ok && first.mouse.delta.x == 2 && first.mouse.delta.y == 3;
    ok = ok && first.mouse.wheel == 1;

    PostMessageA(hwnd, WM_KEYDOWN, 'A', 0);
    SkInput same_frame = sk_window_input(&window);
    ok = ok && !sk_input_key(&same_frame, 'A').pressed;
    sk_window_present(&window, &frame);
    SkInput second = sk_window_input(&window);
    ok = ok && sk_input_key(&second, 'A').down && sk_input_key(&second, 'A').pressed;
    ok = ok && !sk_input_key(&second, 'W').pressed;
    ok = ok && second.mouse.delta.x == 0 && second.mouse.wheel == 0;

    PostMessageA(hwnd, WM_KILLFOCUS, 0, 0);
    sk_window_present(&window, &frame);
    SkInput third = sk_window_input(&window);
    ok = ok && !sk_input_key(&third, 'A').down && sk_input_key(&third, 'A').released;

    sk_canvas_destroy(&frame);
    sk_window_destroy(&window);
    return ok;
}
"#,
    );
    let run = compile_and_run(compiler, &c);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "true");
}

#[cfg(windows)]
#[test]
fn win32_skadi_task_owns_canvas_and_retries_partial_present() {
    let Some(compiler) = find_c_compiler() else {
        return;
    };
    let program = semantic_ok(
        r#"
external fn verify_present() returns Bool
external fn remember_main_thread()
fn include_window_runtime() {
    Window window = windows.open("unused", 32, 24)
    window.close()
}
fn render_frame() returns Int {
    if verify_present() {
        return 1
    }
    return 0
}
remember_main_thread()
Task(Int) rendering = run render_frame()
new Int verified = wait rendering
output(verified == 1)
"#,
    );
    let c = transpile_program_to_c(&program);
    let seam = "static int64_t sk_window_present(SkWindow *window, SkCanvas *canvas) {";
    assert_eq!(c.matches(seam).count(), 1);
    let hook = r#"
static unsigned uploads;
static int upload_x, upload_y, upload_width, upload_height;
static int upload_stride_width, upload_band_height;
static uint32_t upload_pixel;
static bool fail_upload;

static int observe_upload(HDC dc, int x, int y, int width, int height,
        int sx, int sy, int sw, int sh, const void *pixels,
        const BITMAPINFO *band, UINT use, DWORD operation) {
    ++uploads;
    upload_x = x;
    upload_y = y;
    upload_width = width;
    upload_height = height;
    upload_stride_width = band->bmiHeader.biWidth;
    upload_band_height = band->bmiHeader.biHeight;
    upload_pixel = ((const uint32_t *)pixels)[sx];
    if (fail_upload) return GDI_ERROR;
    return StretchDIBits(dc, x, y, width, height, sx, sy, sw, sh,
                         pixels, band, use, operation);
}
#define StretchDIBits observe_upload
"#;
    let c = c.replacen(seam, &format!("{hook}{seam}"), 1);
    let suffix = r#"
static DWORD main_thread;

void remember_main_thread(void) {
    main_thread = GetCurrentThreadId();
}

bool verify_present(void) {
    if (!main_thread || GetCurrentThreadId() == main_thread) return false;
    SkWindow window = sk_window_open("Skadi present test", 32, 24);
    SkCanvas frame = sk_canvas_create(32, 24);
    SkColor background = {12, 25, 38, 255};
    SkColor foreground = {101, 147, 219, 255};
    sk_canvas_clear(&frame, background);
    bool ok = sk_window_present(&window, &frame) == 0 &&
        uploads == 1 && upload_width == 32 && upload_height == 24 &&
        frame.damage.right == 0;

    ok = sk_window_present(&window, &frame) == 0 && uploads == 1 && ok;
    sk_canvas_fill_rect(&frame, (SkRect){7, 9, 3, 2}, foreground);
    ok = sk_window_present(&window, &frame) == 0 &&
        uploads == 2 && upload_x == 7 && upload_y == 9 &&
        upload_width == 3 && upload_height == 2 &&
        upload_stride_width == 32 && upload_band_height == -2 &&
        upload_pixel == sk_color_pack(foreground) && frame.damage.right == 0 && ok;

    InvalidateRect(window.state->hwnd, NULL, FALSE);
    UpdateWindow(window.state->hwnd);
    ok = sk_window_present(&window, &frame) == 0 &&
        uploads == 3 && upload_x == 0 && upload_y == 0 &&
        upload_width == 32 && upload_height == 24 && ok;

    sk_canvas_fill_rect(&frame, (SkRect){18, 3, 2, 4}, foreground);
    fail_upload = true;
    ok = sk_window_present(&window, &frame) == 2 &&
        uploads == 4 && frame.damage.left == 18 && frame.damage.right == 20 && ok;
    fail_upload = false;
    ok = sk_window_present(&window, &frame) == 0 &&
        uploads == 5 && upload_x == 18 && upload_y == 3 &&
        upload_width == 2 && upload_height == 4 && frame.damage.right == 0 && ok;

    SkCanvas replacement = sk_canvas_create(32, 24);
    sk_canvas_fill_rect(&replacement, (SkRect){4, 6, 1, 1}, foreground);
    /* Model allocator address reuse without depending on the allocator. */
    window.state->presented_pixels = (uintptr_t)replacement.pixels;
    ok = sk_window_present(&window, &replacement) == 0 &&
        uploads == 6 && upload_width == 32 && upload_height == 24 && ok;

    /* The original Canvas also needs a full upload after the window switches back. */
    ok = sk_window_present(&window, &frame) == 0 &&
        uploads == 7 && upload_width == 32 && upload_height == 24 && ok;
    SkCanvas moved = sk_canvas_move(&frame);
    ok = sk_window_present(&window, &moved) == 0 && uploads == 7 && ok;

    SkInt checksum = sk_canvas_checksum(&moved);
    sk_canvas_fill_circle(&moved, (Vec2){-4, -4}, 5, foreground);
    ok = sk_canvas_checksum(&moved) == checksum &&
        sk_window_present(&window, &moved) == 0 && uploads == 7 && ok;
    sk_canvas_fill_circle(&moved, (Vec2){-3, -4}, 5, foreground);
    ok = sk_canvas_checksum(&moved) != checksum &&
        sk_window_present(&window, &moved) == 0 && uploads == 8 &&
        upload_x == 0 && upload_y == 0 && upload_width == 1 && upload_height == 1 && ok;

    checksum = sk_canvas_checksum(&moved);
    sk_canvas_line(&moved, (Vec2){-4, 1}, (Vec2){1, -4}, background);
    ok = sk_canvas_checksum(&moved) == checksum &&
        sk_window_present(&window, &moved) == 0 && uploads == 8 && ok;
    sk_canvas_line(&moved, (Vec2){4, -4}, (Vec2){-4, 4}, background);
    ok = sk_canvas_checksum(&moved) != checksum &&
        sk_window_present(&window, &moved) == 0 && uploads == 9 &&
        upload_x == 0 && upload_y == 0 && upload_width == 1 && upload_height == 1 && ok;

    const uint8_t texel[] = {51, 102, 153, 255};
    SkRgba8ImageView atlas = {texel, sizeof(texel), 4, 1, 1};
    const SkImageDrawCommand sprites[] = {
        {{0, 0, 1, 1}, {12, 8, 4, 4}, 0, {0, 0}, SK_IMAGE_NEAREST},
        {{0, 0, 1, 1}, {17, 10, 2, 2}, 0, {0, 0}, SK_IMAGE_LINEAR}
    };
    SkImageBatch batch;
    sk_image_batch_init(&batch, 1);
    ok = sk_canvas_draw_image_batch(&batch, &moved, atlas, sprites, 2) == SK_IMAGE_BATCH_OK &&
        batch.worker_count == 1 && batch.active_tile_count == 2 && batch.next_tile > 2 && ok;
    fail_upload = true;
    ok = sk_window_present(&window, &moved) == 2 && uploads == 10 &&
        upload_x == 12 && upload_y == 8 && upload_width == 7 && upload_height == 4 &&
        upload_stride_width == 32 && upload_band_height == -4 &&
        upload_pixel == UINT32_C(0xff336699) && moved.damage.right == 19 && ok;
    fail_upload = false;
    SkImageDrawCommand more[] = {sprites[0], sprites[1]};
    more[0].destination.y = 13;
    more[1].destination.x = 18;
    more[1].destination.y = 14;
    ok = sk_canvas_draw_image_batch(&batch, &moved, atlas, more, 2) == SK_IMAGE_BATCH_OK &&
        batch.active_tile_count > 1 && ok;
    ok = sk_window_present(&window, &moved) == 0 && uploads == 11 &&
        upload_x == 12 && upload_y == 8 && upload_width == 8 && upload_height == 9 &&
        upload_stride_width == 32 && upload_band_height == -9 &&
        upload_pixel == UINT32_C(0xff336699) && moved.damage.right == 0 && ok;
    ok = sk_window_present(&window, &moved) == 0 && uploads == 11 && ok;
    sk_image_batch_destroy(&batch);

    sk_canvas_destroy(&replacement);
    sk_canvas_destroy(&moved);
    sk_window_destroy(&window);
    return ok;
}
"#;
    let raster = include_str!("../src/codegen/canvas_image.c");
    let batch = include_str!("../src/codegen/canvas_image_batch.c");
    let run = compile_and_run(
        compiler,
        &format!(
            "{c}\n{raster}\n#define SK_IMAGE_TILE_WIDTH 4\n#define SK_IMAGE_TILE_HEIGHT 4\n{batch}\n{suffix}"
        ),
    );
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "true");
}

#[test]
fn canvas_frontend_accepts_palette_hex_and_shape_primitives() {
    let program = semantic_ok(HEADLESS_SCENE);
    let warnings = semantic_style_warnings(&program);
    assert!(
        warnings
            .iter()
            .all(|warning| !warning.contains("non-canonical type spelling")),
        "unexpected Canvas style warnings: {warnings:?}"
    );
    ensure_codegen_supported(&program).expect("Canvas should reach codegen");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("sk_color_hex(\"#1d1f21\", 255)"));
    assert!(c.contains("Color_terminal_bright_yellow"));
    assert!(c.contains("sk_canvas_fill_rect(&frame"));
    assert!(c.contains("sk_canvas_circle(&frame"));
    assert!(c.contains("sk_canvas_fill_circle(&frame"));
    assert!(c.contains("= (SkCanvas*)&frame;"));
    assert!(c.contains("sk_canvas_destroy(__sk_cleanup_"));
    assert!(!c.contains("StretchDIBits"));
    assert!(!c.contains("typedef struct {\n    bool open;"));
}

#[test]
fn window_backend_uses_explicit_canvas_borrow_and_win32_presenter() {
    let program = semantic_ok(WINDOW_SCENE);
    ensure_codegen_supported(&program).expect("Window scene should reach codegen");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("sk_window_open(\"Skadi Canvas\", 64, 48)"));
    assert!(c.contains("sk_window_present(&window, &frame)"));
    assert!(c.contains("StretchDIBits"));
    assert!(c.contains("= (SkWindow*)&window;"));
    assert!(c.contains("sk_window_destroy(__sk_cleanup_"));
}

#[test]
fn canvas_resources_require_explicit_borrows_and_cannot_be_copied() {
    let value_parameter = semantic_err(
        r#"
fn draw(Canvas frame) {
    pass
}
"#,
    );
    assert!(
        value_parameter.contains("must use 'edit'"),
        "{value_parameter}"
    );

    let copied = semantic_err(
        r#"
Canvas first = canvas(8, 8)
Canvas second = canvas(8, 8)
second = first
"#,
    );
    assert!(
        copied.contains("cannot be reassigned or copied"),
        "{copied}"
    );

    let present_without_borrow = semantic_err(
        r#"
Canvas frame = canvas(8, 8)
Window window = windows.open("Canvas", 8, 8)
window.present(frame)
"#,
    );
    assert!(
        present_without_borrow.contains("requires explicit 'edit <Canvas>'"),
        "{present_without_borrow}"
    );

    let view_mutation = semantic_err(
        r#"
fn erase(view Canvas frame) {
    frame.clear(Color.black)
}
"#,
    );
    assert!(
        view_mutation.contains("view parameter 'frame' cannot call mutating method 'clear'"),
        "{view_mutation}"
    );
}

#[test]
fn canvas_borrowed_functions_separate_mutation_from_observation() {
    let program = semantic_ok(
        r#"
fn paint(edit Canvas frame) {
    frame.clear(Color.terminal_black)
}

fn fingerprint(view Canvas frame) returns Int {
    return frame.checksum()
}

Canvas frame = canvas(8, 8)
paint(edit frame)
new Int checksum = fingerprint(view frame)
output(checksum)
"#,
    );
    let c = transpile_program_to_c(&program);
    assert!(c.contains("SkInt sk_user_fn_paint(SkCanvas * frame)"));
    assert!(c.contains("SkInt sk_user_fn_fingerprint(const SkCanvas * frame)"));
    assert!(c.contains("sk_canvas_clear(frame, Color_terminal_black)"));
    assert!(c.contains("sk_canvas_checksum(frame)"));
}

#[test]
fn move_transfers_canvas_ownership_and_rejects_the_old_name() {
    let moved = semantic_err(
        r#"
fn finish(move Canvas frame) {
    output(frame.checksum())
}

Canvas frame = canvas(8, 8)
finish(move frame)
output(frame.checksum())
"#,
    );
    assert!(moved.contains("resource 'frame' was moved"), "{moved}");
    assert!(moved.contains("no longer available"), "{moved}");

    let partial = semantic_err(
        r#"
fn finish(move Canvas frame) {
    output(frame.checksum())
}

Canvas frame = canvas(8, 8)
new Bool hand_off = true
if hand_off {
    finish(move frame)
}
output(frame.checksum())
"#,
    );
    assert!(
        partial.contains("available only on some control-flow paths"),
        "{partial}"
    );
}

#[test]
fn canvas_factory_returns_ownership_end_to_end() {
    let program = semantic_ok(
        r#"
fn make_frame(Int width, Int height) returns Canvas {
    Canvas frame = canvas(width, height)
    frame.clear(Color.terminal_blue)
    return move frame
}

Canvas frame = make_frame(8, 8)
output(frame.checksum())
"#,
    );
    let c = transpile_program_to_c(&program);
    assert!(c.contains("SkCanvas sk_user_fn_make_frame("), "{c}");
    assert!(c.contains("sk_canvas_move(&frame)"), "{c}");
    assert!(c.contains("= (SkCanvas*)&frame;"), "{c}");
    assert!(c.contains("sk_canvas_destroy(__sk_cleanup_"), "{c}");

    let Some(compiler) = find_c_compiler() else {
        return;
    };
    let run = compile_and_run(compiler, &c);
    assert!(
        run.status.success(),
        "Canvas move runtime failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(!String::from_utf8_lossy(&run.stdout).trim().is_empty());
}

#[test]
fn ownership_showcase_builds_and_runs() {
    let path = format!(
        "{}/examples/ownership/01_move_canvas_factory.skd",
        env!("CARGO_MANIFEST_DIR")
    );
    let source = fs::read_to_string(path).expect("read ownership showcase");
    let program = semantic_ok(&source);
    let c = transpile_program_to_c(&program);

    let Some(compiler) = find_c_compiler() else {
        return;
    };
    let run = compile_and_run(compiler, &c);
    assert!(
        run.status.success(),
        "ownership showcase failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(!String::from_utf8_lossy(&run.stdout).trim().is_empty());
}

#[test]
fn move_from_repeating_loop_is_rejected() {
    let error = semantic_err(
        r#"
fn finish(move Canvas frame) {
    output(frame.checksum())
}

Canvas frame = canvas(8, 8)
loop {
    finish(move frame)
    break
}
"#,
    );
    assert!(
        error.contains("cannot be moved from a repeating loop body"),
        "{error}"
    );
}

#[test]
fn move_requires_explicit_owning_boundaries() {
    let missing_call_marker = semantic_err(
        r#"
fn finish(move Canvas frame) {
    output(frame.checksum())
}

Canvas frame = canvas(8, 8)
finish(frame)
"#,
    );
    assert!(
        missing_call_marker.contains("requires explicit 'move <identifier>'"),
        "{missing_call_marker}"
    );

    let missing_return_marker = semantic_err(
        r#"
fn make_frame() returns Canvas {
    Canvas frame = canvas(8, 8)
    return frame
}
"#,
    );
    assert!(
        missing_return_marker.contains("requires explicit 'return move <identifier>'"),
        "{missing_return_marker}"
    );

    let value_move = semantic_err(
        r#"
new Int answer = 42
new Int copy = move answer
"#,
    );
    assert!(
        value_move.contains("ordinary values are copied"),
        "{value_move}"
    );
}

#[test]
fn window_lifecycle_requires_on_error_after_conditional_close() {
    let unhandled = semantic_err(
        r#"
Canvas frame = canvas(8, 8)
Window window = windows.open("Canvas", 8, 8)
new Bool should_close = true

if should_close {
    window.close()
}

window.present(edit frame)
"#,
    );
    assert!(
        unhandled.contains("resource 'window' may be closed"),
        "{unhandled}"
    );
    assert!(unhandled.contains("with 'on error'"), "{unhandled}");

    let handled = semantic_ok(
        r#"
Canvas frame = canvas(8, 8)
Window window = windows.open("Canvas", 8, 8)
new Bool should_close = true

if should_close {
    window.close()
}

window.present(edit frame) on error {
    pass
}
"#,
    );
    let c = transpile_program_to_c(&handled);
    assert!(
        c.contains("if (sk_window_present(&window, &frame) != 0)"),
        "{c}"
    );
}

#[test]
fn definitely_closed_window_operation_is_handled_and_warned() {
    let source = r#"
Canvas frame = canvas(8, 8)
Window window = windows.open("Canvas", 8, 8)
window.close()

window.present(edit frame) on error {
    pass
}
"#;
    let program = semantic_ok(source);
    let warnings = semantic_style_warnings(&program);
    assert!(
        warnings.iter().any(|warning| {
            warning.contains("resource 'window' is already closed")
                && warning.contains("guaranteed to enter its 'on error' handler")
        }),
        "{warnings:?}"
    );
}

#[test]
fn early_return_keeps_the_fallthrough_window_open() {
    semantic_ok(
        r#"
fn render(Bool should_close) returns Int {
    Canvas frame = canvas(8, 8)
    Window window = windows.open("Canvas", 8, 8)

    if should_close {
        window.close()
        return 0
    }

    window.present(edit frame)
    return 0
}
"#,
    );
}

#[test]
fn canvas_headless_scene_builds_runs_and_has_stable_checksum() {
    let Some(compiler) = find_c_compiler() else {
        eprintln!("Skipping Canvas runtime e2e: no C compiler in PATH.");
        return;
    };
    let program = semantic_ok(HEADLESS_SCENE);
    let c = transpile_program_to_c(&program);
    let run = compile_and_run(compiler, &c);
    assert!(
        run.status.success(),
        "Canvas binary failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    let checksum = String::from_utf8_lossy(&run.stdout)
        .trim()
        .parse::<u64>()
        .expect("numeric checksum");
    assert_ne!(checksum, 0);
    assert_eq!(checksum, 3_937_824_821_488_525_129 & i32::MAX as u64);
}
