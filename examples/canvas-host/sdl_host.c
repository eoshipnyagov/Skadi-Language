#include <SDL3/SDL.h>

enum { frame_width = 320, frame_height = 180 };
static SDL_Window *window;
static SDL_Renderer *renderer;
static SDL_Texture *texture;
static bool alternate_color, waiting_for_buffer;
static const char *verify;
static unsigned draw_limit = 1;

static void destroy_window(void) {
    if (texture) SDL_DestroyTexture(texture);
    if (renderer) SDL_DestroyRenderer(renderer);
    if (window) SDL_DestroyWindow(window);
    SDL_Quit();
}

bool sdl_host_init(void) {
    verify = getenv("SKADI_CANVAS_HOST_VERIFY");
    if (verify && strcmp(verify, "escape") && strcmp(verify, "close")) {
        fprintf(stderr, "SKADI_CANVAS_HOST_VERIFY expects escape or close\n");
        return false;
    }
    record_host_thread();
    if (!SDL_Init(SDL_INIT_VIDEO) ||
        !SDL_CreateWindowAndRenderer("Skadi Canvas Host", 640, 360,
                                     SDL_WINDOW_RESIZABLE, &window, &renderer) ||
        !(texture = SDL_CreateTexture(renderer, SDL_PIXELFORMAT_ARGB8888,
                                       SDL_TEXTUREACCESS_STREAMING, frame_width, frame_height)) ||
        !SDL_SetTextureBlendMode(texture, SDL_BLENDMODE_NONE) ||
        !SDL_SetTextureScaleMode(texture, SDL_SCALEMODE_NEAREST)) {
        fprintf(stderr, "SDL host startup: %s\n", SDL_GetError());
        destroy_window();
        return false;
    }
    for (int slot = 0; slot < 2; ++slot)
        buffers[slot] = sk_canvas_create(frame_width, frame_height);
    printf("Canvas host driver: %s\n", SDL_GetCurrentVideoDriver());
    return true;
}

bool sdl_host_draw(void) {
    assert(!is_host_thread());
    lock_frames();
    int slot = no_frame;
    while (!closed) {
        slot = free_frame();
        bool paused = verify && published >= draw_limit;
        if (!paused && slot != no_frame) break;
        waiting_for_buffer = !paused && slot == no_frame;
        wait_for_change();
    }
    waiting_for_buffer = false;
    if (closed) {
        unlock_frames();
        return false;
    }
    bool alternate = alternate_color;
    unsigned number = published;
    unlock_frames();

    SkCanvas *canvas = &buffers[slot];
    sk_canvas_clear(canvas, (SkColor){17, 26, 42, 255});
    sk_canvas_fill_rect(canvas, (SkRect){0, 0, 100, 40}, (SkColor){255, 0, 0, 255});
    sk_canvas_fill_rect(canvas, (SkRect){100, 0, 100, 40}, (SkColor){0, 255, 0, 255});
    sk_canvas_fill_rect(canvas, (SkRect){200, 0, 120, 40}, (SkColor){0, 0, 255, 255});
    sk_canvas_fill_rect(canvas, (SkRect){0, 140, 320, 40},
                        alternate ? (SkColor){245, 185, 41, 255} : (SkColor){33, 173, 205, 255});
    sk_canvas_fill_rect(canvas, (SkRect){(float)(number % 280), 80, 40, 25},
                        (SkColor){245, 245, 245, 255});
    lock_frames();
    publish_frame(slot);
    unlock_frames();
    return true;
}

static bool upload_frame(int slot) {
    void *pixels;
    int pitch;
    if (!SDL_LockTexture(texture, NULL, &pixels, &pitch)) return false;
    size_t row_bytes = frame_width * sizeof(uint32_t);
    for (int y = 0; y < frame_height; ++y)
        memcpy((uint8_t *)pixels + (size_t)y * pitch, buffers[slot].pixels + y * frame_width, row_bytes);
    SDL_UnlockTexture(texture);
    return true;
}

static bool check_pixel(SDL_Surface *surface, int x, int y, SkColor expected) {
    uint8_t r, g, b, a;
    return SDL_ReadSurfacePixel(surface, x * surface->w / frame_width,
                                y * surface->h / frame_height, &r, &g, &b, &a) &&
           r == expected.r && g == expected.g && b == expected.b;
}

static bool check_presented_colors(bool alternate) {
    SDL_Surface *surface = SDL_RenderReadPixels(renderer, NULL);
    if (!surface) return false;
    bool ok = check_pixel(surface, 50, 20, (SkColor){255, 0, 0, 255}) &&
              check_pixel(surface, 150, 20, (SkColor){0, 255, 0, 255}) &&
              check_pixel(surface, 250, 20, (SkColor){0, 0, 255, 255}) &&
              check_pixel(surface, 160, 160, alternate ? (SkColor){245, 185, 41, 255} :
                                                        (SkColor){33, 173, 205, 255});
    SDL_DestroySurface(surface);
    if (!ok) SDL_SetError("Canvas frame colors or orientation differ");
    return ok;
}

static bool push_test_event(Uint32 type, SDL_Keycode key) {
    SDL_Event event = {.type = type};
    if (type == SDL_EVENT_KEY_DOWN) {
        event.key.windowID = SDL_GetWindowID(window);
        event.key.key = key;
    } else {
        event.window.windowID = SDL_GetWindowID(window);
    }
    return SDL_PushEvent(&event);
}

static void handle_event(const SDL_Event *event, bool *running, bool *repaint) {
    if (event->type == SDL_EVENT_QUIT || event->type == SDL_EVENT_WINDOW_CLOSE_REQUESTED ||
        (event->type == SDL_EVENT_KEY_DOWN && event->key.key == SDLK_ESCAPE)) {
        *running = false;
    } else if (event->type == SDL_EVENT_KEY_DOWN && event->key.key == SDLK_SPACE && !event->key.repeat) {
        lock_frames();
        alternate_color = !alternate_color;
        if (verify && draw_limit == 1) draw_limit = 2;
        notify_frames();
        unlock_frames();
    } else if (event->type == SDL_EVENT_WINDOW_EXPOSED || event->type == SDL_EVENT_WINDOW_PIXEL_SIZE_CHANGED) {
        *repaint = true;
    }
}

bool sdl_host_consume(void) {
    assert(is_host_thread() && SDL_IsMainThread());
    bool running = true, ok = true, have_texture = false, repaint = false;
    bool checked_input = false, sent_close = false;
    Uint64 deadline = SDL_GetTicks() + 5000;
    while (running && ok) {
        SDL_Event event;
        if (SDL_WaitEventTimeout(&event, 16)) {
            do {
                handle_event(&event, &running, &repaint);
            } while (running && SDL_PollEvent(&event));
        }
        if (!running) break;

        lock_frames();
        int slot = reading == no_frame ? take_frame() : no_frame;
        bool full = waiting_for_buffer && pending != no_frame && reading != no_frame;
        unlock_frames();
        if (slot != no_frame) {
            bool first = !have_texture;
            ok = upload_frame(slot);
            have_texture = ok;
            repaint = true;
            lock_frames();
            /* Retain the second frame during verification to force both slots busy. */
            if (!verify || first || !ok) {
                release_frame();
            } else {
                draw_limit = 4;
                notify_frames();
            }
            unlock_frames();
            if (ok && verify) {
                ok = SDL_RenderTexture(renderer, texture, NULL, NULL) &&
                     check_presented_colors(!first) && SDL_RenderPresent(renderer);
                repaint = false;
                if (ok && first) ok = push_test_event(SDL_EVENT_KEY_DOWN, SDLK_SPACE);
                else if (ok) checked_input = true;
            }
        }
        if (ok && have_texture && repaint) {
            ok = SDL_RenderTexture(renderer, texture, NULL, NULL) && SDL_RenderPresent(renderer);
            repaint = false;
        }
        if (ok && verify && checked_input && full && !sent_close) {
            ok = !strcmp(verify, "escape") ? push_test_event(SDL_EVENT_KEY_DOWN, SDLK_ESCAPE) :
                                             push_test_event(SDL_EVENT_WINDOW_CLOSE_REQUESTED, 0);
            sent_close = ok;
        }
        if (verify && SDL_GetTicks() >= deadline) ok = SDL_SetError("Canvas host verification timed out");
    }
    lock_frames();
    close_frames();
    if (reading != no_frame) release_frame();
    unlock_frames();
    if (ok && verify && !sent_close) ok = SDL_SetError("Window closed before verification completed");
    if (!ok) fprintf(stderr, "SDL host: %s\n", SDL_GetError());
    return ok;
}

void sdl_host_destroy(void) {
    assert(is_host_thread());
    destroy_frames();
    destroy_window();
    if (verify) puts("Canvas host drawing task joined");
}
