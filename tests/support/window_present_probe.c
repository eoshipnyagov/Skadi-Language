static uint64_t audit_pump_ticks, audit_blit_ticks, audit_blit_calls, audit_pixels;
static bool audit_sample;

static uint64_t audit_tick(void) {
    LARGE_INTEGER value;
    QueryPerformanceCounter(&value);
    return (uint64_t)value.QuadPart;
}

static void sk_window_pump(void) {
    if (!audit_sample) { audit_pump_impl(); return; }
    uint64_t start = audit_tick();
    audit_pump_impl();
    audit_pump_ticks += audit_tick() - start;
}

static int audit_stretch(HDC dc, int x, int y, int width, int height,
                         int sx, int sy, int sw, int sh, const void *pixels,
                         const BITMAPINFO *info, UINT usage, DWORD rop) {
    if (!audit_sample)
        return StretchDIBits(dc, x, y, width, height, sx, sy, sw, sh, pixels, info, usage, rop);
    uint64_t start = audit_tick();
    int result = StretchDIBits(dc, x, y, width, height, sx, sy, sw, sh, pixels, info, usage, rop);
    audit_blit_ticks += audit_tick() - start;
    ++audit_blit_calls;
    audit_pixels += (uint64_t)sw * (uint64_t)sh;
    return result;
}

#define StretchDIBits audit_stretch
