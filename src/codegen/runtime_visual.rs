//! Shared software Canvas, input snapshots and desktop window presenter runtime.

pub(super) fn emit_visual_runtime(out: &mut String, needs_window_runtime: bool) {
    if needs_window_runtime {
        out.push_str("#if defined(_WIN32)\n#define SK_WIN32_CANVAS_DAMAGE\n#endif\n");
    }
    out.push_str(
        r##"typedef struct { uint8_t r; uint8_t g; uint8_t b; uint8_t a; } SkColor;
typedef struct { float x; float y; float width; float height; } SkRect;
typedef struct { bool down; bool pressed; bool released; } SkButtonState;
typedef struct {
    Vec2 position;
    Vec2 delta;
    float wheel;
    SkButtonState buttons[3];
} SkMouseInput;
typedef struct {
    SkButtonState keys[256];
    SkMouseInput mouse;
} SkInput;

static SkButtonState sk_input_key(const SkInput *input, int64_t key) {
    SkButtonState empty = {0};
    return input && key >= 0 && key < 256 ? input->keys[key] : empty;
}

static SkButtonState sk_mouse_button(const SkMouseInput *mouse, int64_t button) {
    SkButtonState empty = {0};
    return mouse && button >= 0 && button < 3 ? mouse->buttons[button] : empty;
}

#if defined(SK_WIN32_CANVAS_DAMAGE)
typedef struct { int64_t left, top, right, bottom; } SkCanvasDamage;
#endif

typedef struct {
    int64_t width;
    int64_t height;
    uint32_t *pixels;
#if defined(SK_WIN32_CANVAS_DAMAGE)
    SkCanvasDamage damage;
    uintptr_t presented_window;
#endif
} SkCanvas;

static void sk_visual_panic(const char *message) {
    fprintf(stderr, "Runtime error: [SC-RT-330] %s\n", message);
    exit(1);
}

static SkColor sk_color(int64_t r, int64_t g, int64_t b, int64_t a) {
    if (r < 0 || r > 255 || g < 0 || g > 255 || b < 0 || b > 255 || a < 0 || a > 255) {
        sk_visual_panic("color components must be in 0..255");
    }
    return (SkColor){(uint8_t)r, (uint8_t)g, (uint8_t)b, (uint8_t)a};
}

static int sk_hex_digit(char value) {
    if (value >= '0' && value <= '9') return value - '0';
    if (value >= 'a' && value <= 'f') return value - 'a' + 10;
    if (value >= 'A' && value <= 'F') return value - 'A' + 10;
    return -1;
}

static SkColor sk_color_hex(const char *text, int64_t alpha) {
    if (!text) sk_visual_panic("color_hex expects rrggbb or #rrggbb text");
    if (text[0] == '#') text += 1;
    if (strlen(text) != 6) sk_visual_panic("color_hex expects exactly six hexadecimal digits");
    int digits[6];
    for (int index = 0; index < 6; ++index) {
        digits[index] = sk_hex_digit(text[index]);
        if (digits[index] < 0) sk_visual_panic("color_hex contains a non-hexadecimal digit");
    }
    return sk_color(
        digits[0] * 16 + digits[1],
        digits[2] * 16 + digits[3],
        digits[4] * 16 + digits[5],
        alpha
    );
}

#define Color_terminal_black ((SkColor){29, 31, 33, 255})
#define Color_terminal_red ((SkColor){204, 102, 102, 255})
#define Color_terminal_green ((SkColor){181, 189, 104, 255})
#define Color_terminal_yellow ((SkColor){240, 198, 116, 255})
#define Color_terminal_blue ((SkColor){129, 162, 190, 255})
#define Color_terminal_magenta ((SkColor){178, 148, 187, 255})
#define Color_terminal_cyan ((SkColor){138, 190, 183, 255})
#define Color_terminal_white ((SkColor){197, 200, 198, 255})
#define Color_terminal_bright_black ((SkColor){102, 102, 102, 255})
#define Color_terminal_bright_red ((SkColor){213, 78, 83, 255})
#define Color_terminal_bright_green ((SkColor){185, 202, 74, 255})
#define Color_terminal_bright_yellow ((SkColor){231, 197, 71, 255})
#define Color_terminal_bright_blue ((SkColor){122, 166, 218, 255})
#define Color_terminal_bright_magenta ((SkColor){195, 151, 216, 255})
#define Color_terminal_bright_cyan ((SkColor){112, 192, 177, 255})
#define Color_terminal_bright_white ((SkColor){234, 234, 234, 255})
#define Color_black Color_terminal_black
#define Color_red Color_terminal_red
#define Color_green Color_terminal_green
#define Color_yellow Color_terminal_yellow
#define Color_blue Color_terminal_blue
#define Color_magenta Color_terminal_magenta
#define Color_cyan Color_terminal_cyan
#define Color_white Color_terminal_bright_white
#define Color_transparent ((SkColor){0, 0, 0, 0})

static SkRect sk_rect(float x, float y, float width, float height) {
    return (SkRect){x, y, width, height};
}

static int64_t sk_visual_round(double value) {
    // Bounds keep endpoint differences and sums of two squared radii in int64_t.
    if (!(value >= -2147483647.0 && value <= 2147483647.0))
        sk_visual_panic("rounded geometry must be in -2147483647..2147483647");
    return (int64_t)(value >= 0.0 ? value + 0.5 : value - 0.5);
}

static uint32_t sk_color_pack(SkColor color) {
    return ((uint32_t)color.a << 24) | ((uint32_t)color.r << 16)
        | ((uint32_t)color.g << 8) | (uint32_t)color.b;
}

static SkColor sk_color_unpack(uint32_t value) {
    return (SkColor){
        (uint8_t)((value >> 16) & 255),
        (uint8_t)((value >> 8) & 255),
        (uint8_t)(value & 255),
        (uint8_t)((value >> 24) & 255)
    };
}

static SkCanvas sk_canvas_create(int64_t width, int64_t height) {
    if (width <= 0 || height <= 0 || (uint64_t)width > SIZE_MAX / sizeof(uint32_t)
        || (uint64_t)height > SIZE_MAX / ((size_t)width * sizeof(uint32_t))) {
        sk_visual_panic("canvas dimensions must be positive and fit addressable memory");
    }
    SkCanvas canvas = {.width = width, .height = height};
    canvas.pixels = (uint32_t*)calloc((size_t)width * (size_t)height, sizeof(uint32_t));
    if (!canvas.pixels) sk_visual_panic("canvas framebuffer allocation failed");
    return canvas;
}

static void sk_canvas_destroy(SkCanvas *canvas) {
    if (!canvas) return;
    free(canvas->pixels);
    *canvas = (SkCanvas){0};
}

static SkCanvas sk_canvas_move(SkCanvas *source) {
    if (!source) {
        SkCanvas empty = {0};
        return empty;
    }
    SkCanvas result = *source;
    *source = (SkCanvas){0};
    return result;
}

#if defined(SK_WIN32_CANVAS_DAMAGE)
/* Conservative half-open bounds. Call once per shape, not in its pixel loop. */
static void sk_canvas_damage(SkCanvas *canvas, int64_t left, int64_t top,
                             int64_t right, int64_t bottom, SkColor color) {
    if (!color.a || !canvas || !canvas->pixels) return;
    SkCanvasDamage *area = &canvas->damage;
    if (!left && !top && right == canvas->width && bottom == canvas->height) {
        *area = (SkCanvasDamage){left, top, right, bottom};
        return;
    }
    if (!area->left && !area->top && area->right == canvas->width &&
        area->bottom == canvas->height) return;
    if (left < 0) left = 0;
    if (top < 0) top = 0;
    if (right > canvas->width) right = canvas->width;
    if (bottom > canvas->height) bottom = canvas->height;
    if (left >= right || top >= bottom) return;
    if (area->right == 0) {
        *area = (SkCanvasDamage){left, top, right, bottom};
    } else {
        if (left < area->left) area->left = left;
        if (top < area->top) area->top = top;
        if (right > area->right) area->right = right;
        if (bottom > area->bottom) area->bottom = bottom;
    }
}
#else
#define sk_canvas_damage(...) ((void)0)
#endif

static void sk_canvas_blend_pixel(SkCanvas *canvas, int64_t x, int64_t y, SkColor source) {
    if (!canvas || !canvas->pixels || x < 0 || y < 0 || x >= canvas->width || y >= canvas->height) return;
    size_t index = (size_t)y * (size_t)canvas->width + (size_t)x;
    if (source.a == 255) {
        canvas->pixels[index] = sk_color_pack(source);
        return;
    }
    if (source.a == 0) return;
    SkColor target = sk_color_unpack(canvas->pixels[index]);
    uint32_t alpha = source.a;
    uint32_t inverse = 255 - alpha;
    SkColor blended = {
        (uint8_t)((source.r * alpha + target.r * inverse + 127) / 255),
        (uint8_t)((source.g * alpha + target.g * inverse + 127) / 255),
        (uint8_t)((source.b * alpha + target.b * inverse + 127) / 255),
        (uint8_t)(alpha + (target.a * inverse + 127) / 255)
    };
    canvas->pixels[index] = sk_color_pack(blended);
}

static int64_t sk_canvas_clear(SkCanvas *canvas, SkColor color) {
    if (!canvas || !canvas->pixels) sk_visual_panic("clear requires a live Canvas");
    uint32_t packed = sk_color_pack(color);
    size_t count = (size_t)canvas->width * (size_t)canvas->height;
    for (size_t index = 0; index < count; ++index) canvas->pixels[index] = packed;
#if defined(SK_WIN32_CANVAS_DAMAGE)
    canvas->damage = (SkCanvasDamage){0, 0, canvas->width, canvas->height};
#endif
    return 0;
}

static int64_t sk_canvas_pixel(SkCanvas *canvas, Vec2 position, SkColor color) {
    int64_t x = sk_visual_round(position.x), y = sk_visual_round(position.y);
    sk_canvas_damage(canvas, x, y, x + 1, y + 1, color);
    sk_canvas_blend_pixel(canvas, x, y, color);
    return 0;
}

static int64_t sk_canvas_line(SkCanvas *canvas, Vec2 from, Vec2 to, SkColor color) {
    int64_t x0 = sk_visual_round(from.x), y0 = sk_visual_round(from.y);
    int64_t x1 = sk_visual_round(to.x), y1 = sk_visual_round(to.y);
    int64_t dx = x1 >= x0 ? x1 - x0 : x0 - x1;
    int64_t sx = x0 < x1 ? 1 : -1;
    int64_t dy = y1 >= y0 ? y1 - y0 : y0 - y1;
    int64_t sy = y0 < y1 ? 1 : -1;
    if ((x0 < 0 && x1 < 0) || (y0 < 0 && y1 < 0)
        || (x0 >= canvas->width && x1 >= canvas->width)
        || (y0 >= canvas->height && y1 >= canvas->height)) return 0;
    sk_canvas_damage(canvas, x0 < x1 ? x0 : x1, y0 < y1 ? y0 : y1,
                     (x0 > x1 ? x0 : x1) + 1, (y0 > y1 ? y0 : y1) + 1, color);
    bool horizontal = dx >= dy;
    int64_t major = horizontal ? dx : dy, minor = horizontal ? dy : dx;
    int64_t origin = horizontal ? x0 : y0, direction = horizontal ? sx : sy;
    int64_t limit = horizontal ? canvas->width : canvas->height;
    if (major == 0) { sk_canvas_blend_pixel(canvas, x0, y0, color); return 0; }
    int64_t begin = direction > 0 ? -origin : origin - (limit - 1);
    int64_t end = direction > 0 ? limit - 1 - origin : origin;
    if (begin < 0) begin = 0;
    if (end > major) end = major;
    if (begin > end) return 0;
    // Keep the original Bresenham phase instead of restarting at a clipped endpoint.
    uint64_t numerator = (uint64_t)minor * (uint64_t)begin + (uint64_t)major / 2;
    uint64_t offset = numerator / (uint64_t)major, remainder = numerator % (uint64_t)major;
    for (int64_t step = begin; step <= end; ++step) {
        int64_t x = x0 + sx * (horizontal ? step : (int64_t)offset);
        int64_t y = y0 + sy * (horizontal ? (int64_t)offset : step);
        sk_canvas_blend_pixel(canvas, x, y, color);
        remainder += (uint64_t)minor;
        if (remainder >= (uint64_t)major) { remainder -= (uint64_t)major; ++offset; }
    }
    return 0;
}

static int64_t sk_canvas_fill_rect(SkCanvas *canvas, SkRect area, SkColor color) {
    if (area.width <= 0.0 || area.height <= 0.0) return 0;
    int64_t left = sk_visual_round(area.x);
    int64_t top = sk_visual_round(area.y);
    int64_t right = sk_visual_round(area.x + area.width) - 1;
    int64_t bottom = sk_visual_round(area.y + area.height) - 1;
    if (left < 0) left = 0;
    if (top < 0) top = 0;
    if (right >= canvas->width) right = canvas->width - 1;
    if (bottom >= canvas->height) bottom = canvas->height - 1;
    if (right < left || bottom < top) return 0;
    sk_canvas_damage(canvas, left, top, right + 1, bottom + 1, color);
    for (int64_t y = top; y <= bottom; ++y)
        for (int64_t x = left; x <= right; ++x)
            sk_canvas_blend_pixel(canvas, x, y, color);
    return 0;
}

static int64_t sk_canvas_rect(SkCanvas *canvas, SkRect area, SkColor color) {
    if (area.width <= 0.0 || area.height <= 0.0) return 0;
    int64_t left = sk_visual_round(area.x);
    int64_t top = sk_visual_round(area.y);
    int64_t right = sk_visual_round(area.x + area.width) - 1;
    int64_t bottom = sk_visual_round(area.y + area.height) - 1;
    if (right < left || bottom < top) return 0;
    sk_canvas_damage(canvas, left, top, right + 1, bottom + 1, color);
    int64_t start_x = left < 0 ? 0 : left;
    int64_t end_x = right >= canvas->width ? canvas->width - 1 : right;
    if ((top >= 0 && top < canvas->height) || (bottom >= 0 && bottom < canvas->height))
        for (int64_t x = start_x; x <= end_x; ++x) {
            if (top >= 0 && top < canvas->height) sk_canvas_blend_pixel(canvas, x, top, color);
            if (bottom != top && bottom >= 0 && bottom < canvas->height)
                sk_canvas_blend_pixel(canvas, x, bottom, color);
        }
    int64_t start_y = top + 1 < 0 ? 0 : top + 1;
    int64_t end_y = bottom - 1 >= canvas->height ? canvas->height - 1 : bottom - 1;
    if ((left >= 0 && left < canvas->width) || (right >= 0 && right < canvas->width))
        for (int64_t y = start_y; y <= end_y; ++y) {
            if (left >= 0 && left < canvas->width) sk_canvas_blend_pixel(canvas, left, y, color);
            if (right != left && right >= 0 && right < canvas->width)
                sk_canvas_blend_pixel(canvas, right, y, color);
    }
    return 0;
}

static void sk_canvas_circle_octants(SkCanvas *canvas, int64_t cx, int64_t cy, int64_t x, int64_t y, SkColor color) {
    sk_canvas_blend_pixel(canvas, cx + x, cy + y, color);
    if (x != 0) sk_canvas_blend_pixel(canvas, cx - x, cy + y, color);
    if (y != 0) sk_canvas_blend_pixel(canvas, cx + x, cy - y, color);
    if (x != 0 && y != 0) sk_canvas_blend_pixel(canvas, cx - x, cy - y, color);
    if (x == y) return;
    sk_canvas_blend_pixel(canvas, cx + y, cy + x, color);
    if (y != 0) sk_canvas_blend_pixel(canvas, cx - y, cy + x, color);
    if (x != 0) sk_canvas_blend_pixel(canvas, cx + y, cy - x, color);
    if (x != 0 && y != 0) sk_canvas_blend_pixel(canvas, cx - y, cy - x, color);
}

static int64_t sk_canvas_circle_x(int64_t radius, int64_t y) {
    int64_t target = radius * radius - y * y;
    int64_t low = 0, high = radius;
    while (low < high) {
        int64_t middle = low + (high - low + 1) / 2;
        if (middle * middle <= target) low = middle;
        else high = middle - 1;
    }
    return low + (target > low * low + low);
}

static int64_t sk_canvas_circle(SkCanvas *canvas, Vec2 center, float radius, SkColor color) {
    if (radius < 0.0) sk_visual_panic("circle radius cannot be negative");
    int64_t cx = sk_visual_round(center.x), cy = sk_visual_round(center.y);
    int64_t x = sk_visual_round(radius), y = 0, error = 1 - x;
    if (cx + x < 0 || cy + x < 0 || cx - x >= canvas->width || cy - x >= canvas->height) return 0;
    sk_canvas_damage(canvas, cx - x, cy - x, cx + x + 1, cy + x + 1, color);
    if (x > canvas->width && x > canvas->height) {
        int64_t starts[4] = {-cx, cx - (canvas->width - 1), -cy, cy - (canvas->height - 1)};
        int64_t ends[4] = {canvas->width - 1 - cx, cx, canvas->height - 1 - cy, cy};
        for (int i = 0; i < 4; ++i) {
            if (starts[i] < 0) starts[i] = 0;
            if (ends[i] > x) ends[i] = x;
            for (int j = i; j > 0 && starts[j] < starts[j - 1]; --j) {
                int64_t swap = starts[j]; starts[j] = starts[j - 1]; starts[j - 1] = swap;
                swap = ends[j]; ends[j] = ends[j - 1]; ends[j - 1] = swap;
            }
        }
        int64_t previous = -1;
        // Only minor-axis offsets of potentially visible octants are visited.
        for (int i = 0; i < 4; ++i) {
            int64_t begin = starts[i] > previous ? starts[i] : previous + 1;
            for (y = begin; y <= ends[i]; ++y) {
                int64_t horizontal = sk_canvas_circle_x(x, y);
                if (horizontal < y) return 0;
                sk_canvas_circle_octants(canvas, cx, cy, horizontal, y, color);
            }
            if (ends[i] > previous) previous = ends[i];
        }
        return 0;
    }
    while (x >= y) {
        sk_canvas_circle_octants(canvas, cx, cy, x, y, color);
        ++y;
        if (error < 0) error += 2 * y + 1;
        else { --x; error += 2 * (y - x) + 1; }
    }
    return 0;
}

static int64_t sk_canvas_fill_circle(SkCanvas *canvas, Vec2 center, float radius, SkColor color) {
    if (radius < 0.0) sk_visual_panic("fill_circle radius cannot be negative");
    int64_t cx = sk_visual_round(center.x), cy = sk_visual_round(center.y);
    int64_t r = sk_visual_round(radius);
    int64_t radius_squared = r * r;
    if (cx + r < 0 || cy + r < 0 || cx - r >= canvas->width || cy - r >= canvas->height) return 0;
    int64_t left = cx - r < 0 ? -cx : -r;
    int64_t right = cx + r >= canvas->width ? canvas->width - 1 - cx : r;
    int64_t top = cy - r < 0 ? -cy : -r;
    int64_t bottom = cy + r >= canvas->height ? canvas->height - 1 - cy : r;
    sk_canvas_damage(canvas, cx + left, cy + top, cx + right + 1, cy + bottom + 1, color);
    for (int64_t y = top; y <= bottom; ++y) {
        int64_t row_squared = radius_squared - y * y;
        for (int64_t x = left; x <= right; ++x)
            if (x * x <= row_squared)
                sk_canvas_blend_pixel(canvas, cx + x, cy + y, color);
    }
    return 0;
}

static SkInt sk_canvas_checksum(const SkCanvas *canvas) {
    if (!canvas || !canvas->pixels) sk_visual_panic("checksum requires a live Canvas");
    uint64_t hash = 1469598103934665603ULL;
    size_t bytes = (size_t)canvas->width * (size_t)canvas->height * sizeof(uint32_t);
    const unsigned char *data = (const unsigned char*)canvas->pixels;
    for (size_t index = 0; index < bytes; ++index) {
        hash ^= data[index];
        hash *= 1099511628211ULL;
    }
    // The public result is Int, including when its configured width is smaller.
    uint64_t mask = (UINT64_C(1) << (sizeof(SkInt) * 8 - 1)) - 1;
    return (SkInt)(hash & mask);
}

"##,
    );
    if !needs_window_runtime {
        return;
    }
    out.push_str(
        r##"typedef struct SkWindowState {
    bool open;
    int64_t width;
    int64_t height;
    bool needs_snapshot;
    SkInput pending;
    SkInput current;
    bool mouse_position_valid;
#if defined(_WIN32)
    HWND hwnd;
    BITMAPINFO bitmap;
    uintptr_t presented_pixels;
    bool needs_repaint;
#endif
} SkWindowState;
typedef struct { SkWindowState *state; } SkWindow;

static void sk_window_publish_input(SkWindowState *state) {
    if (!state || !state->needs_snapshot) return;
    state->current = state->pending;
    for (int key = 0; key < 256; key++) {
        state->pending.keys[key].pressed = false;
        state->pending.keys[key].released = false;
    }
    for (int button = 0; button < 3; button++) {
        state->pending.mouse.buttons[button].pressed = false;
        state->pending.mouse.buttons[button].released = false;
    }
    state->pending.mouse.delta = (Vec2){0};
    state->pending.mouse.wheel = 0.0f;
    state->needs_snapshot = false;
}

#if defined(_WIN32)
static void sk_window_button(SkButtonState *button, bool down) {
    if (down && !button->down) button->pressed = true;
    if (!down && button->down) button->released = true;
    button->down = down;
}

static void sk_window_mouse_position(SkWindowState *state, LPARAM lparam) {
    float x = (float)(short)LOWORD(lparam);
    float y = (float)(short)HIWORD(lparam);
    if (state->mouse_position_valid) {
        state->pending.mouse.delta.x += x - state->pending.mouse.position.x;
        state->pending.mouse.delta.y += y - state->pending.mouse.position.y;
    }
    state->pending.mouse.position = (Vec2){x, y};
    state->mouse_position_valid = true;
}

static LRESULT CALLBACK sk_window_proc(HWND hwnd, UINT message, WPARAM wparam, LPARAM lparam) {
    SkWindowState *state = (SkWindowState*)GetWindowLongPtrW(hwnd, GWLP_USERDATA);
    if (message == WM_NCCREATE) {
        CREATESTRUCTW *create = (CREATESTRUCTW*)lparam;
        state = (SkWindowState*)create->lpCreateParams;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, (LONG_PTR)state);
        state->hwnd = hwnd;
    }
    if (message == WM_CLOSE) {
        if (state) state->open = false;
        DestroyWindow(hwnd);
        return 0;
    }
    if (message == WM_DESTROY) {
        if (state) { state->open = false; state->hwnd = NULL; }
        return 0;
    }
    // The next explicit present can repair the surface without retaining a Canvas borrow.
    if (state && (message == WM_PAINT || message == WM_SIZE ||
                  message == WM_WINDOWPOSCHANGED || message == WM_DISPLAYCHANGE))
        state->needs_repaint = true;
    if (state && message == WM_KILLFOCUS) {
        for (int key = 0; key < 256; key++) sk_window_button(&state->pending.keys[key], false);
        for (int button = 0; button < 3; button++) sk_window_button(&state->pending.mouse.buttons[button], false);
        state->mouse_position_valid = false;
    }
    if (state && (message == WM_KEYDOWN || message == WM_SYSKEYDOWN || message == WM_KEYUP || message == WM_SYSKEYUP)) {
        if (wparam < 256) sk_window_button(&state->pending.keys[wparam], message == WM_KEYDOWN || message == WM_SYSKEYDOWN);
    }
    if (state && message == WM_MOUSEMOVE) sk_window_mouse_position(state, lparam);
    if (state && (message == WM_LBUTTONDOWN || message == WM_LBUTTONUP || message == WM_MBUTTONDOWN || message == WM_MBUTTONUP || message == WM_RBUTTONDOWN || message == WM_RBUTTONUP)) {
        sk_window_mouse_position(state, lparam);
        int button = (message == WM_LBUTTONDOWN || message == WM_LBUTTONUP) ? 0 :
            (message == WM_MBUTTONDOWN || message == WM_MBUTTONUP) ? 1 : 2;
        bool down = message == WM_LBUTTONDOWN || message == WM_MBUTTONDOWN || message == WM_RBUTTONDOWN;
        sk_window_button(&state->pending.mouse.buttons[button], down);
        if (down) SetCapture(hwnd);
        else if (!state->pending.mouse.buttons[0].down && !state->pending.mouse.buttons[1].down && !state->pending.mouse.buttons[2].down && GetCapture() == hwnd) ReleaseCapture();
    }
    if (state && message == WM_MOUSEWHEEL) {
        state->pending.mouse.wheel += (float)(short)HIWORD(wparam) / (float)WHEEL_DELTA;
    }
    return DefWindowProcW(hwnd, message, wparam, lparam);
}

static void sk_window_pump(void) {
    MSG message;
    while (PeekMessageW(&message, NULL, 0, 0, PM_REMOVE)) {
        TranslateMessage(&message);
        DispatchMessageW(&message);
    }
}
#endif

static SkWindow sk_window_open(const char *title, int64_t width, int64_t height) {
    if (width <= 0 || height <= 0) sk_visual_panic("window dimensions must be positive");
    SkWindowState *state = (SkWindowState*)calloc(1, sizeof(SkWindowState));
    if (!state) sk_visual_panic("window state allocation failed");
    state->open = true;
    state->width = width;
    state->height = height;
    state->needs_snapshot = true;
#if defined(_WIN32)
    static SK_THREAD_LOCAL bool class_registered = false;
    const wchar_t *class_name = L"SkadiCanvasWindow";
    HINSTANCE instance = GetModuleHandleW(NULL);
    if (!class_registered) {
        WNDCLASSW klass = {0};
        klass.lpfnWndProc = sk_window_proc;
        klass.hInstance = instance;
        klass.lpszClassName = class_name;
        klass.hCursor = LoadCursor(NULL, IDC_ARROW);
        if (!RegisterClassW(&klass) && GetLastError() != ERROR_CLASS_ALREADY_EXISTS) {
            free(state);
            sk_visual_panic("Win32 window class registration failed");
        }
        class_registered = true;
    }
    RECT bounds = {0, 0, (LONG)width, (LONG)height};
    AdjustWindowRect(&bounds, WS_OVERLAPPEDWINDOW, FALSE);
    const char *utf8_title = title ? title : "Skadi Canvas";
    int title_length = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, utf8_title, -1, NULL, 0);
    if (!title_length) { free(state); sk_visual_panic("invalid UTF-8 window title"); }
    wchar_t *wide_title = (wchar_t*)malloc((size_t)title_length * sizeof(*wide_title));
    if (!wide_title) { free(state); sk_visual_panic("window title allocation failed"); }
    if (!MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, utf8_title, -1, wide_title, title_length)) {
        free(wide_title); free(state); sk_visual_panic("window title conversion failed");
    }
    HWND hwnd = CreateWindowExW(
        0, class_name, wide_title, WS_OVERLAPPEDWINDOW,
        CW_USEDEFAULT, CW_USEDEFAULT, bounds.right - bounds.left, bounds.bottom - bounds.top,
        NULL, NULL, instance, state
    );
    free(wide_title);
    if (!hwnd) {
        free(state);
        sk_visual_panic("Win32 window creation failed");
    }
    state->hwnd = hwnd;
    state->bitmap.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
    state->bitmap.bmiHeader.biWidth = (LONG)width;
    state->bitmap.bmiHeader.biHeight = -(LONG)height;
    state->bitmap.bmiHeader.biPlanes = 1;
    state->bitmap.bmiHeader.biBitCount = 32;
    state->bitmap.bmiHeader.biCompression = BI_RGB;
    ShowWindow(hwnd, SW_SHOW);
    UpdateWindow(hwnd);
#else
    (void)title;
    sk_visual_panic("windows.open is available only on the Win32 backend");
#endif
    return (SkWindow){state};
}

static int64_t sk_window_present(SkWindow *window, SkCanvas *canvas) {
    if (!window || !window->state || !canvas || !canvas->pixels) sk_visual_panic("present requires live Window and Canvas");
    SkWindowState *state = window->state;
    if (state->width != canvas->width || state->height != canvas->height)
        sk_visual_panic("Window and Canvas dimensions must match");
#if defined(_WIN32)
    sk_window_pump();
    if (!state->open || !state->hwnd) return 1;
    // Both ends must agree: the Canvas has one damage history, not one per Window.
    uintptr_t window_id = (uintptr_t)state, pixels_id = (uintptr_t)canvas->pixels;
    bool same_pair = canvas->presented_window == window_id && state->presented_pixels == pixels_id;
    SkCanvasDamage area = canvas->damage;
    if (!same_pair || state->needs_repaint)
        area = (SkCanvasDamage){0, 0, canvas->width, canvas->height};
    if (area.right > area.left) {
        HDC dc = GetDC(state->hwnd);
        if (!dc) sk_visual_panic("Win32 device context acquisition failed");
        int width = (int)(area.right - area.left), height = (int)(area.bottom - area.top);
        BITMAPINFO band = state->bitmap;
        // Keep the original row stride; expose only the changed scanline band to GDI.
        band.bmiHeader.biHeight = -height;
        const uint32_t *pixels = canvas->pixels + (size_t)area.top * (size_t)canvas->width;
        int lines = StretchDIBits(
            dc, (int)area.left, (int)area.top, width, height,
            (int)area.left, 0, width, height,
            pixels, &band, DIB_RGB_COLORS, SRCCOPY
        );
        ReleaseDC(state->hwnd, dc);
        if (lines > 0) {
            state->presented_pixels = pixels_id;
            state->needs_repaint = false;
            canvas->presented_window = window_id;
            canvas->damage = (SkCanvasDamage){0};
        }
    }
#endif
    state->needs_snapshot = true;
    return 0;
}

static bool sk_window_is_open(const SkWindow *window) {
    if (!window || !window->state) return false;
#if defined(_WIN32)
    sk_window_pump();
#endif
    sk_window_publish_input(window->state);
    return window->state->open;
}

static SkInput sk_window_input(const SkWindow *window) {
    SkInput empty = {0};
    if (!window || !window->state) return empty;
#if defined(_WIN32)
    sk_window_pump();
#endif
    sk_window_publish_input(window->state);
    return window->state->current;
}

static int64_t sk_window_close(SkWindow *window) {
    if (!window || !window->state || !window->state->open) return 1;
    window->state->open = false;
#if defined(_WIN32)
    if (window->state->hwnd) DestroyWindow(window->state->hwnd);
    window->state->hwnd = NULL;
#endif
    return 0;
}

static void sk_window_destroy(SkWindow *window) {
    if (!window || !window->state) return;
    sk_window_close(window);
    free(window->state);
    window->state = NULL;
}

static SkWindow sk_window_move(SkWindow *source) {
    if (!source) {
        SkWindow empty = {0};
        return empty;
    }
    SkWindow result = *source;
    memset(source, 0, sizeof(*source));
    return result;
}

"##,
    );
}
