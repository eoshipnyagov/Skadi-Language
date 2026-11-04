static bool audit_pixel(HWND hwnd, int x, int y, COLORREF expected) {
    HDC dc = GetDC(hwnd);
    if (!dc) return false;
    COLORREF actual = GetPixel(dc, x, y);
    ReleaseDC(hwnd, dc);
    if (actual != expected)
        fprintf(stderr, "pixel (%d,%d): got %lx, expected %lx\n", x, y,
                (unsigned long)actual, (unsigned long)expected);
    return actual == expected;
}

static void audit_draw(SkCanvas *canvas, int scene, int frame) {
    SkColor blue = {20, 40, 100, 255}, red = {230, 20, 20, 255};
    if (scene == 2) {
        sk_canvas_clear(canvas, frame % 2 ? blue : red);
    } else if (scene == 1) {
        int x = frame % 2;
        sk_canvas_fill_rect(canvas, sk_rect(20, 31, 17, 16), blue);
        sk_canvas_fill_rect(canvas, sk_rect((float)(20 + x), 31, 16, 16), red);
    }
}

bool audit_present(void) {
    LARGE_INTEGER frequency;
    if (!QueryPerformanceFrequency(&frequency)) return false;
    const int sizes[][2] = {{320, 240}, {800, 600}, {1280, 720}};
    const char *names[] = {"static", "small", "full"};
    const int frames = 160;
    printf("width,height,scene,run,draw_ns,present_ns,pump_ns,blit_ns,blits,pixels,flush_ns\n");
    for (size_t size = 0; size < sizeof(sizes) / sizeof(*sizes); ++size) {
        int width = sizes[size][0], height = sizes[size][1];
        SkWindow window = sk_window_open("Skadi present audit", width, height);
        SkCanvas canvas = sk_canvas_create(width, height);
        HWND hwnd = window.state->hwnd;
        SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
        for (int scene = 0; scene < 3; ++scene) {
            sk_canvas_clear(&canvas, (SkColor){20, 40, 100, 255});
            for (int i = 0; i < 16; ++i) {
                audit_draw(&canvas, scene, i);
                if (sk_window_present(&window, &canvas)) return false;
                GdiFlush();
            }
            for (int run = 0; run < 5; ++run) {
                uint64_t draw = 0, present = 0, flush = 0;
                audit_pump_ticks = audit_blit_ticks = audit_blit_calls = audit_pixels = 0;
                audit_sample = true;
                for (int frame = 0; frame < frames; ++frame) {
                    uint64_t start = audit_tick();
                    audit_draw(&canvas, scene, frame);
                    uint64_t drawn = audit_tick();
                    if (sk_window_present(&window, &canvas)) return false;
                    uint64_t submitted = audit_tick();
                    GdiFlush();
                    uint64_t done = audit_tick();
                    draw += drawn - start;
                    present += submitted - drawn;
                    flush += done - submitted;
                }
                audit_sample = false;
                double ns = 1e9 / ((double)frequency.QuadPart * frames);
                printf("%d,%d,%s,%d,%.0f,%.0f,%.0f,%.0f,%llu,%llu,%.0f\n",
                       width, height, names[scene], run,
                       draw * ns, present * ns, audit_pump_ticks * ns, audit_blit_ticks * ns,
                       (unsigned long long)audit_blit_calls, (unsigned long long)audit_pixels,
                       flush * ns);
            }
            if (!audit_pixel(hwnd, 23, 35, scene == 1 ? RGB(230, 20, 20) : RGB(20, 40, 100)))
                return false;
            if (!audit_pixel(hwnd, 20, 35, RGB(20, 40, 100))) return false;
        }
        sk_canvas_pixel(&canvas, (Vec2){37, 65}, (SkColor){230, 20, 20, 255});
        sk_canvas_pixel(&canvas, (Vec2){38, 66}, (SkColor){20, 230, 20, 255});
        if (sk_window_present(&window, &canvas)) return false;
        GdiFlush();
        if (!audit_pixel(hwnd, 37, 65, RGB(230, 20, 20)) ||
            !audit_pixel(hwnd, 38, 66, RGB(20, 230, 20)) ||
            !audit_pixel(hwnd, 38, 65, RGB(20, 40, 100))) return false;

        // Force a damaged client surface without changing the Canvas.
        HDC dc = GetDC(hwnd);
        if (!dc) return false;
        COLORREF applied = SetPixel(dc, 23, 35, RGB(255, 0, 255));
        ReleaseDC(hwnd, dc);
        if (applied == CLR_INVALID || !audit_pixel(hwnd, 23, 35, RGB(255, 0, 255))) return false;
        if (!InvalidateRect(hwnd, NULL, FALSE)) return false;
        if (!sk_window_is_open(&window) || sk_window_present(&window, &canvas)) return false;
        GdiFlush();
        if (!audit_pixel(hwnd, 23, 35, RGB(20, 40, 100))) return false;
        sk_canvas_destroy(&canvas);
        sk_window_destroy(&window);
    }
    return true;
}
