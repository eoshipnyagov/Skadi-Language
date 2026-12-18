mod support;

#[test]
fn moving_rectangle_on_linux_sdl() {
    if !cfg!(target_os = "linux") || std::env::var_os("SKADI_TEST_SDL3").is_none() {
        return;
    }
    let cc = support::compiler().expect("C compiler required");
    let source = include_str!("../examples/canvas-simple/src/main.skd").replace(
        "return 0",
        r#"canvas_window.show(edit picture) on error failure {
    output(failure.reason == ErrorReason.Closed)
}
return 0"#,
    );
    let program = v01::parser::parse_program(&v01::lexer::lex(&source).unwrap()).unwrap();
    let mut c =
        v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
            .unwrap()
            .c_code;
    c = c.replace(
        "static int64_t sk_window_present(",
        "static int64_t sk_window_present_actual(",
    );
    let wrapper = r#"
static int64_t sk_window_present(SkWindow *window, SkCanvas *canvas) {
    static int frames;
    assert(SDL_IsMainThread());
    int64_t status = sk_window_present_actual(window, canvas);
    if (status) return status;
    assert(SDL_RenderTexture(window->state->renderer, window->state->texture, NULL, NULL));
    SDL_Surface *image = SDL_RenderReadPixels(window->state->renderer, NULL);
    assert(image && image->w == 320 && image->h == 200);
    for (int y = 0; y < 200; ++y) {
        for (int x = 0; x < 320; ++x) {
            Uint8 r, g, b, a;
            assert(SDL_ReadSurfacePixel(image, x, y, &r, &g, &b, &a));
            bool white = y >= 60 && y < 120 && x >= frames && x < frames + 100;
            SkColor expected = white ? Color_white : Color_black;
            assert(r == expected.r && g == expected.g && b == expected.b);
        }
    }
    SDL_DestroySurface(image);
    if (++frames == 12) {
        SDL_Event close = {.type = SDL_EVENT_WINDOW_CLOSE_REQUESTED};
        close.window.windowID = window->state->id;
        assert(SDL_PushEvent(&close));
        assert(sk_window_present_actual(window, canvas) == 1);
        puts("12 SDL frames match");
    }
    return 0;
}
"#;
    c = c.replace(
        "static bool sk_window_is_open(",
        &format!("{wrapper}\nstatic bool sk_window_is_open("),
    );
    c.insert_str(0, "#include <assert.h>\n");
    let output = std::process::Command::new("pkg-config")
        .args(["--cflags", "--libs", "sdl3"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let flags_text = String::from_utf8(output.stdout).unwrap();
    let mut flags = vec!["-O2", "-DSKADI_USE_SDL3"];
    flags.extend(flags_text.split_whitespace());
    let workspace = support::Workspace::new();
    let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
    support::assert_lines(
        &support::execute(&exe, &workspace.0, &[], ""),
        &["12 SDL frames match", "true"],
    );
}

#[test]
fn open_and_show_use_the_existing_window_contract() {
    let source = include_str!("../examples/canvas-simple/src/main.skd");
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap();
    let c = v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
        .unwrap()
        .c_code;
    assert!(c.contains("sk_window_try_open("));
    assert!(c.contains("sk_window_present("));
    assert!(c.contains("#include <SDL3/SDL.h>"));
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
}

#[test]
fn invalid_window_size_is_recoverable() {
    let source = r#"
Window canvas_window = window.open("invalid", 0, 20) on error failure {
    output(failure.reason == ErrorReason.InvalidValue)
    return 0
}
return 1
"#;
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap();
    let c = v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
        .unwrap()
        .c_code;
    if let Some(cc) = support::compiler() {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &["-O2"]).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["true"]);
    }
}
