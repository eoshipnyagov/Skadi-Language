mod support;

fn generate(source: &str) -> Result<String, String> {
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap())?;
    v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
        .map(|result| result.c_code)
}

#[test]
fn drawing_task_api_validates_callback_and_ownership() {
    let source = include_str!("../examples/canvas-task/src/main.skd");
    let c = generate(source).unwrap();
    if let Some(cc) = support::compiler()
        && support::canvas_window_supported()
    {
        let workspace = support::Workspace::new();
        let flags = if cfg!(windows) {
            vec!["-O2", "-lgdi32", "-luser32"]
        } else {
            vec!["-O2"]
        };
        support::build(&cc, &c, &workspace.0, &flags).unwrap();
    }
    for invalid in [
        source.replace("publish(move frame)", "publish(frame)"),
        source.replace(
            "publish(move frame)",
            "publish(move frame)\nframe.clear(Color.black)",
        ),
        source.replace(
            "draw_scene(move Window canvas_window)",
            "draw_scene(view Window canvas_window)",
        ),
    ] {
        assert!(generate(&invalid).is_err());
    }
}

#[test]
fn linux_window_run_returns_buffers_and_wakes_on_close() {
    if !cfg!(target_os = "linux") || std::env::var_os("SKADI_TEST_SDL3").is_none() {
        return;
    }
    let source = r#"
fn check_duplicate(edit Window canvas_window) returns Int {
    Canvas duplicate = canvas_window.get_framebuffer() on error failure {
        if failure.reason == ErrorReason.InvalidValue {
            output("duplicate rejected")
            return 0
        }
        return 2
    }
    return 3
}
fn draw_scene(move Window canvas_window) returns Int {
    iterate range(8) as index {
        Canvas frame = canvas_window.get_framebuffer() on error failure {
            if failure.reason == ErrorReason.Closed {
                output("closed")
                return 0
            }
            return 1
        }
        if index == 0 { continue }
        if index == 1 {
            if check_duplicate(edit canvas_window) != 0 { return 2 }
        }
        Canvas drawing = move frame
        drawing.clear(color(20, 40, 60, 255))
        drawing.fill_rect(rect(3, 4, 7, 8), color(220, 180, 140, 255))
        canvas_window.publish(move drawing)
    }
    return 3
}
new Int status = window.run("Skadi task contract", 32, 24, draw_scene) on error failure {
    output(failure)
    return 4
}
return status
"#;
    let mut c = generate(source).unwrap();
    c.insert_str(
        0,
        "#include <assert.h>\nstatic int test_waiting, test_published;\n",
    );
    c = c.replace(
        "pool->pending = slot;",
        r#"
pool->pending = slot;
if (test_published++ == 0) {
    sk_frame_notify(pool);
    while (pool->reading == -1 && !pool->closed)
        if (pthread_cond_wait(&pool->changed, &pool->lock)) abort();
}
"#,
    );
    c = c.replace(
        "pool.reading = slot;",
        "pool.reading = slot; sk_frame_notify(&pool);",
    );
    c = c.replace(
        "while (!pool->closed && !pool->available[0] && !pool->available[1]) {",
        "while (!pool->closed && !pool->available[0] && !pool->available[1]) { test_waiting = 1; sk_frame_notify(pool);",
    );
    let helper = r#"
static int64_t sk_test_host_show(SkFramePool *pool, int slot) {
    sk_frame_lock(pool);
    while (pool->pending == -1 || !test_waiting) {
        if (pthread_cond_wait(&pool->changed, &pool->lock)) abort();
    }
    assert(pool->leased == -1 && !pool->available[0] && !pool->available[1]);
    assert(pool->reading == slot);
    sk_frame_unlock(pool);
    SkCanvas *frame = &pool->buffers[slot];
    uint32_t saved[32 * 24];
    memcpy(saved, frame->pixels, sizeof(saved));
    int64_t status = sk_sdl_window_show(pool->window.state, frame);
    assert(status == 0);
    assert(SDL_RenderTexture(pool->window.state->renderer, pool->window.state->texture, NULL, NULL));
    SDL_Surface *surface = SDL_RenderReadPixels(pool->window.state->renderer, NULL);
    assert(surface && surface->w == 32 && surface->h == 24);
    for (int y = 0; y < 24; ++y) {
        for (int x = 0; x < 32; ++x) {
            Uint8 r, g, b, a;
            assert(SDL_ReadSurfacePixel(surface, x, y, &r, &g, &b, &a));
            bool rect = x >= 3 && x < 10 && y >= 4 && y < 12;
            assert(r == (rect ? 220 : 20) && g == (rect ? 180 : 40) && b == (rect ? 140 : 60));
        }
    }
    SDL_DestroySurface(surface);
    SDL_Event close = {.type = SDL_EVENT_WINDOW_CLOSE_REQUESTED};
    close.window.windowID = pool->window.state->id;
    assert(SDL_PushEvent(&close));
    sk_frame_lock(pool);
    sk_window_pump();
    assert(!pool->window.state->open);
    sk_frame_close(pool);
    while (!pool->done) {
        if (pthread_cond_wait(&pool->changed, &pool->lock)) abort();
    }
    assert(pool->leased == -1 && pool->pending == -1);
    assert(memcmp(saved, frame->pixels, sizeof(saved)) == 0);
    sk_frame_unlock(pool);
    return status;
}
"#;
    c = c.replacen(
        "static int64_t sk_window_run(const char *title",
        &format!("{helper}\nstatic int64_t sk_window_run(const char *title"),
        1,
    );
    c = c.replace(
        "status = sk_sdl_window_show(window.state, &pool.buffers[slot]);",
        "status = sk_test_host_show(&pool, slot);",
    );
    c = c.replace(
        "sk_task_join(&pool.task);",
        "sk_task_join(&pool.task); assert(pool.available[0] && pool.available[1]);",
    );
    run_linux(&c, &["duplicate rejected", "closed"]);
}

fn run_linux(c: &str, expected: &[&str]) {
    let output = std::process::Command::new("pkg-config")
        .args(["--cflags", "--libs", "sdl3"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let flags_text = String::from_utf8(output.stdout).unwrap();
    let cc = support::compiler().unwrap();
    for optimization in ["-O0", "-O2"] {
        let mut flags = vec![optimization, "-DSKADI_USE_SDL3"];
        flags.extend(flags_text.split_whitespace());
        let workspace = support::Workspace::new();
        let driver_check = r#"
    const char *test_driver = getenv("SDL_VIDEO_DRIVER");
    if (test_driver && strcmp(test_driver, SDL_GetCurrentVideoDriver()) != 0) abort();
"#;
        let c = c.replace(
            "    SkFramePool pool =",
            &format!("{driver_check}    SkFramePool pool ="),
        );
        let c = support::check_heap_allocations_at_exit(&c);
        let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
    }
}

#[test]
fn linux_presentation_count_excludes_replaced_frames() {
    if !cfg!(target_os = "linux") || std::env::var_os("SKADI_TEST_SDL3").is_none() {
        return;
    }
    let source = r#"
fn draw_scene(move Window canvas_window) returns Int {
    iterate range(3) as index {
        Canvas frame = canvas_window.get_framebuffer() on error { return 1 }
        frame.clear(color(index, 0, 0, 255))
        canvas_window.publish(move frame)
    }
    new i64 shown = canvas_window.presented_frames()
    while shown == 0 {
        sleep(1ms)
        shown = canvas_window.presented_frames()
    }
    output(shown)
    return 0
}
new Int status = window.run("Presentation counter", 32, 24, draw_scene) on error { return 2 }
return status
"#;
    let mut c = generate(source).unwrap();
    c.insert_str(0, "#include <assert.h>\nstatic int test_published;\n");
    c = c.replace(
        "pool->pending = slot;",
        "pool->pending = slot; ++test_published;",
    );
    c = c.replace(
        "    for (;;) {\n        sk_frame_lock(&pool);\n        sk_window_pump();",
        r#"
    sk_frame_lock(&pool);
    while (test_published < 3) {
        if (pthread_cond_wait(&pool.changed, &pool.lock)) abort();
    }
    assert(pool.pending != -1 && pool.presented_frames == 0);
    assert(pool.buffers[pool.pending].pixels[0] == UINT32_C(0xff020000));
    sk_frame_unlock(&pool);
    for (;;) {
        sk_frame_lock(&pool);
        sk_window_pump();"#,
    );
    run_linux(&c, &["1"]);
}

#[test]
fn linux_host_loop_processes_close_while_drawing() {
    if !cfg!(target_os = "linux") || std::env::var_os("SKADI_TEST_SDL3").is_none() {
        return;
    }
    let source = r#"
fn draw_scene(move Window canvas_window) returns Int {
    Canvas frame = canvas_window.get_framebuffer() on error { return 1 }
    while canvas_window.is_open() {
        sleep(1ms)
    }
    canvas_window.publish(move frame)
    Canvas next_frame = canvas_window.get_framebuffer() on error failure {
        if failure.reason == ErrorReason.Closed { return 7 }
        return 2
    }
    return 3
}
new Int result = window.run("Host close", 32, 24, draw_scene) on error { return 4 }
output(result)
"#;
    let mut c = generate(source).unwrap();
    c.insert_str(0, "#include <assert.h>\n");
    // Queue the close event from the drawing thread. The real host loop must
    // dispatch it even though the task still owns a buffer.
    c = c.replace(
        "pool->leased = slot;",
        r#"
    pool->leased = slot;
    SDL_Event close = {.type = SDL_EVENT_WINDOW_CLOSE_REQUESTED};
    close.window.windowID = window->state->id;
    assert(SDL_PushEvent(&close));
"#,
    );
    c = c.replace(
        "sk_task_join(&pool.task);",
        "sk_task_join(&pool.task); assert(pool.available[0] && pool.available[1]);",
    );
    run_linux(&c, &["7"]);
}

#[test]
fn linux_close_during_drawing_returns_published_and_abandoned_buffers() {
    if !cfg!(target_os = "linux") || std::env::var_os("SKADI_TEST_SDL3").is_none() {
        return;
    }
    for finish in ["canvas_window.publish(move held)", "pass"] {
        let source = format!(
            r#"
fn draw_scene(move Window canvas_window) returns Int {{
    Canvas frame = canvas_window.get_framebuffer() on error {{ return 1 }}
    frame.clear(Color.white)
    canvas_window.publish(move frame)
    Canvas held = canvas_window.get_framebuffer() on error {{ return 2 }}
    held.clear(Color.black)
    {finish}
    return 7
}}
new Int result = window.run("Close while drawing", 32, 24, draw_scene) on error failure {{
    output(failure)
    return 3
}}
output(result)
"#
        );
        let mut c = generate(&source).unwrap();
        c.insert_str(0, "#include <assert.h>\nstatic int test_acquired;\n");
        c = c.replace(
            "pool->pending = slot;",
            r#"
pool->pending = slot;
if (test_acquired == 1) {
    sk_frame_notify(pool);
    while (pool->reading == -1 && !pool->closed) {
        if (pthread_cond_wait(&pool->changed, &pool->lock)) abort();
    }
}

"#,
        );
        c = c.replace(
            "*out = sk_canvas_move(&pool->buffers[slot]);",
            r#"
*out = sk_canvas_move(&pool->buffers[slot]);
if (++test_acquired == 2) {
    sk_frame_notify(pool);
    while (!pool->closed) {
        if (pthread_cond_wait(&pool->changed, &pool->lock)) abort();
    }
}
"#,
        );
        c = c.replace(
            "pool.reading = slot;",
            "pool.reading = slot; sk_frame_notify(&pool);",
        );
        c = c.replace(
            "status = sk_sdl_window_show(window.state, &pool.buffers[slot]);",
            r#"
sk_frame_lock(&pool);
while (test_acquired < 2) {
    if (pthread_cond_wait(&pool.changed, &pool.lock)) abort();
}
assert(pool.leased != -1 && pool.reading == slot);
SDL_Event close = {.type = SDL_EVENT_WINDOW_CLOSE_REQUESTED};
close.window.windowID = window.state->id;
assert(SDL_PushEvent(&close));
sk_window_pump();
assert(!window.state->open);
sk_frame_close(&pool);
sk_frame_unlock(&pool);
status = 0;
"#,
        );
        c = c.replace(
            "sk_task_join(&pool.task);",
            "sk_task_join(&pool.task); assert(pool.available[0] && pool.available[1]);",
        );
        run_linux(&c, &["7"]);
    }
}

#[test]
fn linux_run_propagates_host_errors_and_rejects_foreign_canvases() {
    if !cfg!(target_os = "linux") || std::env::var_os("SKADI_TEST_SDL3").is_none() {
        return;
    }
    let source = r#"
fn draw_scene(move Window canvas_window) returns Int {
    Canvas wrong = canvas(32, 24)
    canvas_window.publish(move wrong) on error failure {
        if failure.reason != ErrorReason.InvalidValue { return 1 }
        output("foreign rejected")
    }
    while true {
        Canvas frame = canvas_window.get_framebuffer() on error failure {
            if failure.reason == ErrorReason.Closed { return 0 }
            return 2
        }
        frame.clear(Color.white)
        canvas_window.publish(move frame)
    }
    return 3
}
new Int result = window.run("Failed show", 32, 24, draw_scene) on error failure {
    output(failure.reason == ErrorReason.IoError)
    return 0
}
return 4
"#;
    let mut c = generate(source).unwrap();
    c.insert_str(0, "#include <assert.h>\n");
    c = c.replace(
        "status = sk_sdl_window_show(window.state, &pool.buffers[slot]);",
        "status = 2;",
    );
    c = c.replace(
        "sk_task_join(&pool.task);",
        "sk_task_join(&pool.task); assert(pool.available[0] && pool.available[1]);",
    );
    run_linux(&c, &["foreign rejected", "true"]);
}
