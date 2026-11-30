/* Original 5x7 bitmap glyphs in a 6x8 cell. No platform font dependencies.
 * The rasterizer consumes explicit-length UTF-8 views, independent of Text ownership.
 * Bit 4 is the leftmost column. Tables are sorted by Unicode scalar value. */
typedef struct { uint32_t scalar; uint8_t rows[7]; } SkCanvasGlyph;
static const SkCanvasGlyph sk_canvas_font[] = {
    {32,{0,0,0,0,0,0,0}},
    {33,{4,4,4,4,4,0,4}},
    {34,{10,10,10,0,0,0,0}},
    {35,{10,31,10,10,31,10,0}},
    {36,{4,15,20,14,5,30,4}},
    {37,{25,25,2,4,8,19,19}},
    {38,{12,18,20,8,21,18,13}},
    {39,{4,4,8,0,0,0,0}},
    {40,{2,4,8,8,8,4,2}},
    {41,{8,4,2,2,2,4,8}},
    {42,{0,21,14,31,14,21,0}},
    {43,{0,4,4,31,4,4,0}},
    {44,{0,0,0,0,0,4,8}},
    {45,{0,0,0,31,0,0,0}},
    {46,{0,0,0,0,0,0,4}},
    {47,{1,2,2,4,8,8,16}},
    {48,{14,17,19,21,25,17,14}},
    {49,{4,12,4,4,4,4,14}},
    {50,{14,17,1,2,4,8,31}},
    {51,{30,1,1,14,1,1,30}},
    {52,{2,6,10,18,31,2,2}},
    {53,{31,16,16,30,1,1,30}},
    {54,{14,16,16,30,17,17,14}},
    {55,{31,1,2,4,8,8,8}},
    {56,{14,17,17,14,17,17,14}},
    {57,{14,17,17,15,1,1,14}},
    {58,{0,4,0,0,4,0,0}},
    {59,{0,4,0,0,4,4,8}},
    {60,{1,2,4,8,4,2,1}},
    {61,{0,0,31,0,31,0,0}},
    {62,{16,8,4,2,4,8,16}},
    {63,{14,17,1,2,4,0,4}},
    {64,{14,17,23,21,23,16,14}},
    {65,{14,17,17,31,17,17,17}},
    {66,{30,17,17,30,17,17,30}},
    {67,{14,17,16,16,16,17,14}},
    {68,{30,17,17,17,17,17,30}},
    {69,{31,16,16,30,16,16,31}},
    {70,{31,16,16,30,16,16,16}},
    {71,{14,17,16,23,17,17,15}},
    {72,{17,17,17,31,17,17,17}},
    {73,{14,4,4,4,4,4,14}},
    {74,{7,2,2,2,2,18,12}},
    {75,{17,18,20,24,20,18,17}},
    {76,{16,16,16,16,16,16,31}},
    {77,{17,27,21,21,17,17,17}},
    {78,{17,25,21,19,17,17,17}},
    {79,{14,17,17,17,17,17,14}},
    {80,{30,17,17,30,16,16,16}},
    {81,{14,17,17,17,21,18,13}},
    {82,{30,17,17,30,20,18,17}},
    {83,{15,16,16,14,1,1,30}},
    {84,{31,4,4,4,4,4,4}},
    {85,{17,17,17,17,17,17,14}},
    {86,{17,17,17,17,17,10,4}},
    {87,{17,17,17,21,21,21,10}},
    {88,{17,17,10,4,10,17,17}},
    {89,{17,17,10,4,4,4,4}},
    {90,{31,1,2,4,8,16,31}},
    {91,{14,8,8,8,8,8,14}},
    {92,{16,8,8,4,2,2,1}},
    {93,{14,2,2,2,2,2,14}},
    {94,{4,10,17,0,0,0,0}},
    {95,{0,0,0,0,0,0,31}},
    {96,{8,4,2,0,0,0,0}},
    {97,{0,0,14,1,15,17,15}},
    {98,{16,16,30,17,17,17,30}},
    {99,{0,0,14,17,16,17,14}},
    {100,{1,1,15,17,17,17,15}},
    {101,{0,0,14,17,31,16,14}},
    {102,{6,9,8,28,8,8,8}},
    {103,{0,14,17,17,15,1,14}},
    {104,{16,16,30,17,17,17,17}},
    {105,{4,0,12,4,4,4,14}},
    {106,{2,0,6,2,2,18,12}},
    {107,{16,16,18,20,24,20,18}},
    {108,{12,4,4,4,4,4,14}},
    {109,{0,0,26,21,21,21,21}},
    {110,{0,0,30,17,17,17,17}},
    {111,{0,0,14,17,17,17,14}},
    {112,{0,0,30,17,17,30,16}},
    {113,{0,0,15,17,17,15,1}},
    {114,{0,0,22,25,16,16,16}},
    {115,{0,0,15,16,14,1,30}},
    {116,{8,8,28,8,8,9,6}},
    {117,{0,0,17,17,17,19,13}},
    {118,{0,0,17,17,17,10,4}},
    {119,{0,0,17,17,21,21,10}},
    {120,{0,0,17,10,4,10,17}},
    {121,{0,0,17,17,15,1,14}},
    {122,{0,0,31,2,4,8,31}},
    {123,{2,4,4,8,4,4,2}},
    {124,{4,4,4,4,4,4,4}},
    {125,{8,4,4,2,4,4,8}},
    {126,{0,0,9,22,0,0,0}},
    /* Russian Cyrillic, including Yo. */
    {0x401,{10,31,16,30,16,16,31}},
    {0x410,{14,17,17,31,17,17,17}},
    {0x411,{31,16,16,30,17,17,30}},
    {0x412,{30,17,17,30,17,17,30}},
    {0x413,{31,16,16,16,16,16,16}},
    {0x414,{6,10,10,10,10,31,17}},
    {0x415,{31,16,16,30,16,16,31}},
    {0x416,{21,21,14,4,14,21,21}},
    {0x417,{14,17,1,6,1,17,14}},
    {0x418,{17,17,19,21,25,17,17}},
    {0x419,{10,4,17,19,21,25,17}},
    {0x41a,{17,18,20,24,20,18,17}},
    {0x41b,{7,9,9,9,9,9,17}},
    {0x41c,{17,27,21,21,17,17,17}},
    {0x41d,{17,17,17,31,17,17,17}},
    {0x41e,{14,17,17,17,17,17,14}},
    {0x41f,{31,17,17,17,17,17,17}},
    {0x420,{30,17,17,30,16,16,16}},
    {0x421,{14,17,16,16,16,17,14}},
    {0x422,{31,4,4,4,4,4,4}},
    {0x423,{17,17,17,15,1,17,14}},
    {0x424,{4,14,21,21,21,14,4}},
    {0x425,{17,17,10,4,10,17,17}},
    {0x426,{18,18,18,18,18,31,1}},
    {0x427,{17,17,17,15,1,1,1}},
    {0x428,{21,21,21,21,21,21,31}},
    {0x429,{21,21,21,21,21,31,1}},
    {0x42a,{24,8,8,14,9,9,14}},
    {0x42b,{17,17,17,29,21,21,29}},
    {0x42c,{16,16,16,30,17,17,30}},
    {0x42d,{14,17,1,7,1,17,14}},
    {0x42e,{18,21,21,29,21,21,18}},
    {0x42f,{15,17,17,15,5,9,17}},
    {0x430,{0,0,14,1,15,17,15}},
    {0x431,{3,12,16,30,17,17,14}},
    {0x432,{0,0,30,17,30,17,30}},
    {0x433,{0,0,31,16,16,16,16}},
    {0x434,{0,0,6,10,10,31,17}},
    {0x435,{0,0,14,17,31,16,14}},
    {0x436,{0,0,21,14,4,14,21}},
    {0x437,{0,0,14,17,6,17,14}},
    {0x438,{0,0,17,19,21,25,17}},
    {0x439,{10,4,17,19,21,25,17}},
    {0x43a,{0,0,17,18,28,18,17}},
    {0x43b,{0,0,7,9,9,9,17}},
    {0x43c,{0,0,17,27,21,17,17}},
    {0x43d,{0,0,17,17,31,17,17}},
    {0x43e,{0,0,14,17,17,17,14}},
    {0x43f,{0,0,31,17,17,17,17}},
    {0x440,{0,0,30,17,17,30,16}},
    {0x441,{0,0,14,17,16,17,14}},
    {0x442,{0,0,31,4,4,4,4}},
    {0x443,{0,0,17,17,15,1,14}},
    {0x444,{0,0,14,21,21,14,4}},
    {0x445,{0,0,17,10,4,10,17}},
    {0x446,{0,0,18,18,18,31,1}},
    {0x447,{0,0,17,17,15,1,1}},
    {0x448,{0,0,21,21,21,21,31}},
    {0x449,{0,0,21,21,21,31,1}},
    {0x44a,{0,0,24,8,14,9,14}},
    {0x44b,{0,0,17,17,29,21,29}},
    {0x44c,{0,0,16,16,30,17,30}},
    {0x44d,{0,0,14,17,7,17,14}},
    {0x44e,{0,0,18,21,29,21,18}},
    {0x44f,{0,0,15,17,15,9,17}},
    {0x451,{10,0,14,17,31,16,14}}
};
static const uint8_t sk_canvas_missing_glyph[7] = {31,17,21,21,21,17,31};
static const uint8_t *sk_canvas_glyph(uint32_t scalar) {
    size_t start = 0, end = sizeof(sk_canvas_font) / sizeof(sk_canvas_font[0]);
    while (start < end) {
        size_t mid = start + (end - start) / 2;
        if (sk_canvas_font[mid].scalar < scalar) start = mid + 1;
        else end = mid;
    }
    return start < sizeof(sk_canvas_font) / sizeof(sk_canvas_font[0])
        && sk_canvas_font[start].scalar == scalar ? sk_canvas_font[start].rows : sk_canvas_missing_glyph;
}

typedef struct { const unsigned char *data; size_t bytes; } SkCanvasTextView;
static void sk_canvas_draw_glyph(SkCanvas *canvas, int64_t x, int64_t y,
                                 const uint8_t *rows, SkColor color, int64_t scale) {
    if (!color.a || x >= canvas->width || y >= canvas->height ||
        x + 5*scale <= 0 || y + 7*scale <= 0) return;
#if defined(SK_WIN32_CANVAS_DAMAGE)
    int64_t dirty_left = canvas->width, dirty_top = canvas->height;
    int64_t dirty_right = 0, dirty_bottom = 0;
#endif
    for (int row = 0; row < 7; ++row) {
        int64_t top = y + row*scale, bottom = top + scale;
        if (top < 0) top = 0;
        if (bottom > canvas->height) bottom = canvas->height;
        if (top >= bottom) continue;
        for (int col = 0; col < 5; ++col) {
            if (!(rows[row] & (1u << (4-col)))) continue;
            int64_t left = x + col*scale, right = left + scale;
            if (left < 0) left = 0;
            if (right > canvas->width) right = canvas->width;
            if (left >= right) continue;
#if defined(SK_WIN32_CANVAS_DAMAGE)
            if (left < dirty_left) dirty_left = left;
            if (right > dirty_right) dirty_right = right;
            if (top < dirty_top) dirty_top = top;
            if (bottom > dirty_bottom) dirty_bottom = bottom;
#endif
            for (int64_t py = top; py < bottom; ++py)
                for (int64_t px = left; px < right; ++px)
                    sk_canvas_blend_pixel(canvas, px, py, color);
        }
    }
#if defined(SK_WIN32_CANVAS_DAMAGE)
    if (dirty_left < dirty_right)
        sk_canvas_damage(canvas, dirty_left, dirty_top, dirty_right, dirty_bottom, color);
#endif
}

/* Drawing and measurement share the same sequential scalar walk and cell metrics.
 * A NULL drawing target measures; public entry points still require a live Canvas. */
static Vec2 sk_canvas_text_layout(SkCanvas *drawing, int64_t origin_x, int64_t origin_y,
                                  SkCanvasTextView text, SkColor color, int64_t scale) {
    if (scale <= 0 || scale > 2147483647 / 8)
        sk_visual_panic("text scale must be in 1..268435455");
    int64_t advance = 6*scale, line_height = 8*scale;
    int64_t width = 0, height = text.bytes ? line_height : 0, x = 0, y = 0;
    size_t cursor = 0;
    bool previous_cr = false;
    while (cursor < text.bytes) {
        uint32_t scalar; SkUtf8Error error;
        if (!sk_utf8_decode(text.data, text.bytes, &cursor, &scalar, &error))
            sk_visual_panic("Canvas text requires valid UTF-8");
        if (scalar == 10 && previous_cr) { previous_cr = false; continue; }
        previous_cr = scalar == 13;
        if (scalar == 10 || scalar == 13) {
            x = 0; y += line_height; height += line_height;
            if (height > 2147483647) sk_visual_panic("text height exceeds coordinate range");
            continue;
        }
        int64_t next_x = scalar == 9 ? (x/(4*advance) + 1)*(4*advance) : x + advance;
        if (next_x > 2147483647) sk_visual_panic("text width exceeds coordinate range");
        if (drawing && scalar != 9) {
            int64_t gx = origin_x + x, gy = origin_y + y;
            if (gx > 2147483647 || gy > 2147483647)
                sk_visual_panic("text position exceeds coordinate range");
            if (scalar != ' ')
                sk_canvas_draw_glyph(drawing, gx, gy, sk_canvas_glyph(scalar), color, scale);
        }
        x = next_x;
        if (x > width) width = x;
    }
    return (Vec2){(float)width, (float)height};
}
static int64_t sk_canvas_text(SkCanvas *canvas, Vec2 position, SkCanvasTextView text,
                             SkColor color, int64_t scale) {
    if (!canvas || !canvas->pixels) sk_visual_panic("text requires a live Canvas");
    int64_t x = sk_visual_round(position.x), y = sk_visual_round(position.y);
    sk_canvas_text_layout(canvas, x, y, text, color, scale);
    return 0;
}
static Vec2 sk_canvas_measure_text(const SkCanvas *canvas, SkCanvasTextView text, int64_t scale) {
    if (!canvas || !canvas->pixels) sk_visual_panic("measure_text requires a live Canvas");
    return sk_canvas_text_layout(NULL, 0, 0, text, (SkColor){0}, scale);
}
