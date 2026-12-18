#define CHECK(expr) do { \
    if (!(expr)) { fprintf(stderr, "present contract failed at %d: %s\n", __LINE__, #expr); return false; } \
} while (0)

static bool audit_rect(SkWindow *window, SkCanvas *canvas, int x, int y, int w, int h) {
    audit_transfer.calls = 0;
    CHECK(sk_window_present(window, canvas) == 0);
    if (!w) { CHECK(audit_transfer.calls == 0); return true; }
    CHECK(audit_transfer.calls == 1);
    CHECK(audit_transfer.x == x && audit_transfer.y == y);
    CHECK(audit_transfer.width == w && audit_transfer.height == h);
    CHECK(audit_transfer.sx == x && audit_transfer.sy == 0);
    CHECK(audit_transfer.sw == w && audit_transfer.sh == h);
    CHECK(audit_transfer.stride == canvas->width && audit_transfer.rows == h);
    CHECK(audit_transfer.pixels == canvas->pixels + y * canvas->width);
    return true;
}

bool audit_present(void) {
    SkCanvas a = sk_canvas_create(64, 64), b = sk_canvas_create(64, 64);
    SkWindow first = sk_window_open("Skadi damage contract", 64, 64);
    SkWindow second = sk_window_open("Skadi damage contract 2", 64, 64);
    HWND hwnd = first.state->hwnd;
    audit_transfer.result = 1;
    CHECK(audit_rect(&first, &a, 0, 0, 64, 64));
    CHECK(audit_rect(&first, &a, 0, 0, 0, 0));
    sk_canvas_pixel(&a, (Vec2){-1, 3}, Color_white);
    sk_canvas_fill_rect(&a, sk_rect(1, 2, 3, 4), Color_transparent);
    CHECK(audit_rect(&first, &a, 0, 0, 0, 0));

    sk_canvas_fill_rect(&a, sk_rect(-2, 4, 4, 3), Color_red);
    sk_canvas_pixel(&a, (Vec2){4, 8}, Color_white);
    audit_transfer.result = 0;
    CHECK(audit_rect(&first, &a, 0, 4, 5, 5));
    audit_transfer.result = 1;
    CHECK(audit_rect(&first, &a, 0, 4, 5, 5));
    CHECK(audit_rect(&first, &a, 0, 0, 0, 0));

    SendMessageW(hwnd, WM_PAINT, 0, 0);
    CHECK(audit_rect(&first, &a, 0, 0, 64, 64));
    SendMessageW(hwnd, WM_SIZE, SIZE_RESTORED, MAKELPARAM(64, 64));
    CHECK(audit_rect(&first, &a, 0, 0, 64, 64));

    CHECK(audit_rect(&first, &b, 0, 0, 64, 64));
    CHECK(audit_rect(&first, &a, 0, 0, 64, 64));
    sk_canvas_pixel(&a, (Vec2){3, 4}, Color_white);
    CHECK(audit_rect(&second, &a, 0, 0, 64, 64));
    CHECK(audit_rect(&first, &a, 0, 0, 64, 64));
    SkCanvas moved = sk_canvas_move(&a);
    CHECK(!a.pixels && !a.presented_window && !a.damage.right);
    CHECK(audit_rect(&first, &moved, 0, 0, 0, 0));

    CHECK(PostMessageW(hwnd, WM_KEYDOWN, 'W', 0));
    CHECK(PostMessageW(hwnd, WM_KEYUP, 'W', 0));
    CHECK(audit_rect(&first, &moved, 0, 0, 0, 0));
    SkInput input = sk_window_input(&first);
    CHECK(!input.keys['W'].down && input.keys['W'].pressed && input.keys['W'].released);
    CHECK(audit_rect(&first, &moved, 0, 0, 0, 0));
    input = sk_window_input(&first);
    CHECK(!input.keys['W'].pressed && !input.keys['W'].released);

    sk_canvas_line(&moved, (Vec2){-2, 8}, (Vec2){4, 10}, Color_white);
    CHECK(audit_rect(&first, &moved, 0, 9, 5, 2));
    sk_canvas_rect(&moved, sk_rect(3, 4, 7, 9), Color_white);
    CHECK(audit_rect(&first, &moved, 3, 4, 7, 9));
    sk_canvas_circle(&moved, (Vec2){12, 15}, 4, Color_white);
    CHECK(audit_rect(&first, &moved, 8, 11, 9, 9));
    sk_canvas_fill_circle(&moved, (Vec2){62, 62}, 5, Color_white);
    CHECK(audit_rect(&first, &moved, 57, 57, 7, 7));
    sk_canvas_text(&moved, (Vec2){-1, 11}, (SkCanvasTextView){(const unsigned char*)"A", 1}, Color_white, 2);
    CHECK(audit_rect(&first, &moved, 0, 11, 9, 14));
    sk_canvas_clear(&moved, Color_transparent);
    CHECK(audit_rect(&first, &moved, 0, 0, 64, 64));

    CHECK(PostMessageW(hwnd, WM_CLOSE, 0, 0));
    audit_transfer.calls = 0;
    CHECK(sk_window_present(&first, &moved) == 1 && audit_transfer.calls == 0);
    sk_window_destroy(&first);
    sk_window_destroy(&second);
    sk_canvas_destroy(&moved);
    sk_canvas_destroy(&b);
    return true;
}
