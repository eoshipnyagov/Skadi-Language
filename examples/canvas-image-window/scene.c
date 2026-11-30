/* This scene is appended to the internal software Canvas/Win32 runtime. */
enum { demo_width = 820, demo_height = 550, sprite_width = 19, sprite_height = 13 };

static void demo_label(SkCanvas *canvas, int x, int y, const char *text, SkColor color, int scale) {
    sk_canvas_text(canvas, (Vec2){(float)x, (float)y},
        (SkCanvasTextView){(const unsigned char*)text, strlen(text)}, color, scale);
}

static void demo_sprite_pixels(uint8_t pixels[sprite_height * sprite_width * 4]) {
    /* An asymmetric ship, pointing right, with a bright marker on the upper wing. */
    static const char shape[sprite_height][sprite_width + 1] = {
        "...................",
        ".......BB..........",
        "......BHHB.........",
        ".....BBHOBB........",
        "....BBHHHBBBB......",
        "..FBBHHGGHHHBBB....",
        ".FFBHHHGGGHHHHHBBB.",
        "..FBBHHGGHHHBBB....",
        "....BBHHHBBBB......",
        ".....BBHBBB........",
        "......BHHB.........",
        ".......BB..........",
        "..................."
    };
    for (int y = 0; y < sprite_height; ++y) {
        for (int x = 0; x < sprite_width; ++x) {
            SkColor color;
            switch (shape[y][x]) {
                case 'B': color = (SkColor){46, 99, 178, 255}; break;
                case 'H': color = (SkColor){107, 201, 242, 255}; break;
                case 'G': color = (SkColor){225, 246, 251, 255}; break;
                case 'O': color = (SkColor){255, 181, 76, 255}; break;
                case 'F': color = (SkColor){255, 115, 81, 190}; break;
                default:  color = (SkColor){0, 0, 0, 0}; break;
            }
            uint8_t *pixel = pixels + (y * sprite_width + x) * 4;
            pixel[0] = color.r; pixel[1] = color.g;
            pixel[2] = color.b; pixel[3] = color.a;
        }
    }
}

static bool demo_draw_ship(SkCanvas *canvas, SkRgba8ImageView sprite, int x, int y, double angle,
                           SkImageFilter filter) {
    const int width = sprite_width * 10, height = sprite_height * 10;
    if (!sk_canvas_blit_rgba8_transformed(canvas, sprite,
            (SkImagePixelRect){0, 0, sprite_width, sprite_height},
            (SkImagePixelRect){x - width/2, y - height/2, width, height}, angle, 0.5, 0.5, filter)) {
        return false;
    }
    const SkColor pivot = {255, 208, 124, 255};
    sk_canvas_line(canvas, (Vec2){(float)x - 4, (float)y}, (Vec2){(float)x + 4, (float)y}, pivot);
    sk_canvas_line(canvas, (Vec2){(float)x, (float)y - 4}, (Vec2){(float)x, (float)y + 4}, pivot);
    return true;
}

static bool demo_draw(SkCanvas *canvas, SkImageFilter filter) {
    uint8_t pixels[sprite_height * sprite_width * 4];
    demo_sprite_pixels(pixels);
    SkRgba8ImageView sprite = {pixels, sizeof(pixels), sprite_width * 4, sprite_width, sprite_height};
    const SkColor background = {14, 22, 34, 255}, panel = {23, 36, 54, 255};
    const SkColor bright = {224, 241, 248, 255}, muted = {143, 175, 195, 255};
    sk_canvas_clear(canvas, background);
    sk_canvas_fill_rect(canvas, sk_rect(12, 58, 394, 212), panel);
    sk_canvas_fill_rect(canvas, sk_rect(414, 58, 406, 212), panel);
    sk_canvas_fill_rect(canvas, sk_rect(12, 280, 394, 226), panel);
    sk_canvas_fill_rect(canvas, sk_rect(414, 280, 406, 226), panel);
    demo_label(canvas, 18, 14, "SKADI / SPRITE ROTATION", bright, 3);
    demo_label(canvas, 18, 42, filter == SK_IMAGE_LINEAR
        ? "Linear sampling / clockwise rotation" : "Nearest sampling / clockwise rotation", muted, 1);
    demo_label(canvas, 28, 70, "90 deg / full", bright, 2);
    demo_label(canvas, 430, 70, "90 deg / Canvas edge", bright, 2);
    demo_label(canvas, 28, 292, "22.5 deg / full", bright, 2);
    demo_label(canvas, 430, 292, "22.5 deg / Canvas edge", bright, 2);
    demo_label(canvas, 18, 523, "Amber cross: pivot. N: Nearest. L: Linear. Esc: close.", muted, 1);
    return demo_draw_ship(canvas, sprite, 209, 180, 90.0, filter)
        && demo_draw_ship(canvas, sprite, 797, 180, 90.0, filter)
        && demo_draw_ship(canvas, sprite, 209, 408, 22.5, filter)
        && demo_draw_ship(canvas, sprite, 797, 408, 22.5, filter);
}

/* Render exactly the window scene to a file without opening a native window. */
static bool demo_preview(const SkCanvas *canvas, const char *path) {
    FILE *file = fopen(path, "wb");
    if (!file) return false;
    bool ok = fprintf(file, "P6\n%d %d\n255\n", demo_width, demo_height) >= 0;
    for (size_t i = 0; ok && i < (size_t)demo_width * demo_height; ++i) {
        SkColor color = sk_color_unpack(canvas->pixels[i]);
        const uint8_t rgb[] = {color.r, color.g, color.b};
        ok = fwrite(rgb, 1, sizeof(rgb), file) == sizeof(rgb);
    }
    return fclose(file) == 0 && ok;
}

int main(int argc, char **argv) {
    bool preview = (argc == 3 || argc == 4) && strcmp(argv[1], "--preview") == 0;
    if ((argc != 1 && !preview) || (argc == 4 && strcmp(argv[3], "linear") != 0)) {
        fprintf(stderr, "usage: canvas-image-window [--preview output.ppm [linear]]\n");
        return 2;
    }
    SkCanvas canvas = sk_canvas_create(demo_width, demo_height);
    SkImageFilter filter = argc == 4 ? SK_IMAGE_LINEAR : SK_IMAGE_NEAREST;
    bool ok = demo_draw(&canvas, filter);
    if (ok && preview) {
        ok = demo_preview(&canvas, argv[2]);
    } else if (ok) {
        SkWindow window = sk_window_open("Skadi Canvas - 90 and 22.5 degree sprite rotation", demo_width, demo_height);
        while (sk_window_is_open(&window)) {
            SkInput input = sk_window_input(&window);
            if (sk_input_key(&input, VK_ESCAPE).down) break;
            SkImageFilter next = filter;
            if (sk_input_key(&input, 'N').down) next = SK_IMAGE_NEAREST;
            else if (sk_input_key(&input, 'L').down) next = SK_IMAGE_LINEAR;
            if (next != filter) {
                filter = next;
                ok = demo_draw(&canvas, filter);
                if (!ok) break;
            }
            if (sk_window_present(&window, &canvas) != 0) break;
            Sleep(16);
        }
        sk_window_destroy(&window);
    }
    sk_canvas_destroy(&canvas);
    if (!ok) fprintf(stderr, "could not render the demo or write the preview\n");
    return ok ? 0 : 1;
}
