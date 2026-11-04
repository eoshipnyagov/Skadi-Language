static struct {
    int calls, x, y, width, height, sx, sy, sw, sh, stride, rows;
    const uint32_t *pixels;
    int result;
} audit_transfer;

static int audit_stretch(HDC dc, int x, int y, int width, int height,
                         int sx, int sy, int sw, int sh, const void *pixels,
                         const BITMAPINFO *info, UINT usage, DWORD rop) {
    (void)dc; (void)usage; (void)rop;
    ++audit_transfer.calls;
    audit_transfer.x = x; audit_transfer.y = y;
    audit_transfer.width = width; audit_transfer.height = height;
    audit_transfer.sx = sx; audit_transfer.sy = sy;
    audit_transfer.sw = sw; audit_transfer.sh = sh;
    audit_transfer.stride = info->bmiHeader.biWidth;
    audit_transfer.rows = -info->bmiHeader.biHeight;
    audit_transfer.pixels = pixels;
    return audit_transfer.result;
}

#define StretchDIBits audit_stretch
