
#if defined(__linux__) && defined(SKADI_USE_SDL3)
static SkWindowState *sk_sdl_windows;

static bool sk_sdl_main_thread(void) {
    return syscall(SYS_gettid) == (long)getpid();
}

static void sk_sdl_window_destroy_native(SkWindowState *state) {
    if (state->texture) SDL_DestroyTexture(state->texture);
    if (state->renderer) SDL_DestroyRenderer(state->renderer);
    if (state->native) SDL_DestroyWindow(state->native);
    state->native = NULL;
    SDL_QuitSubSystem(SDL_INIT_VIDEO);
}

static int64_t sk_sdl_window_open(SkWindowState *state, const char *title) {
    if (!sk_sdl_main_thread() || state->width > INT_MAX / 4) return 3;
    if (!SDL_InitSubSystem(SDL_INIT_VIDEO)) return 2;
    if (!SDL_CreateWindowAndRenderer(title ? title : "Skadi Canvas",
                                     (int)state->width, (int)state->height,
                                     SDL_WINDOW_RESIZABLE, &state->native, &state->renderer) ||
        !(state->texture = SDL_CreateTexture(state->renderer, SDL_PIXELFORMAT_ARGB8888,
                                            SDL_TEXTUREACCESS_STREAMING,
                                            (int)state->width, (int)state->height)) ||
        !SDL_SetTextureBlendMode(state->texture, SDL_BLENDMODE_NONE) ||
        !SDL_SetTextureScaleMode(state->texture, SDL_SCALEMODE_NEAREST)) {
        sk_sdl_window_destroy_native(state);
        return 2;
    }
    state->id = SDL_GetWindowID(state->native);
    state->next = sk_sdl_windows;
    sk_sdl_windows = state;
    return 0;
}

static void sk_sdl_window_release(SkWindowState *state) {
    if (!state->native) return;
    if (!sk_sdl_main_thread()) sk_visual_panic("Linux Window must be closed on the main thread");
    SkWindowState **link = &sk_sdl_windows;
    while (*link != state) link = &(*link)->next;
    *link = state->next;
    sk_sdl_window_destroy_native(state);
}

static int sk_sdl_key(SDL_Keycode key) {
    if (key >= SDLK_A && key <= SDLK_Z) return 'A' + (int)(key - SDLK_A);
    if (key >= SDLK_0 && key <= SDLK_9) return '0' + (int)(key - SDLK_0);
    if (key >= SDLK_F1 && key <= SDLK_F12) return 0x70 + (int)(key - SDLK_F1);
    switch (key) {
        case SDLK_SPACE: return 0x20;
        case SDLK_ESCAPE: return 0x1b;
        case SDLK_RETURN: return 0x0d;
        case SDLK_TAB: return 0x09;
        case SDLK_BACKSPACE: return 0x08;
        case SDLK_LEFT: return 0x25;
        case SDLK_UP: return 0x26;
        case SDLK_RIGHT: return 0x27;
        case SDLK_DOWN: return 0x28;
        default: return -1;
    }
}

static void sk_sdl_mouse(SkWindowState *state, float x, float y) {
    int width, height;
    if (!SDL_GetWindowSize(state->native, &width, &height) || width <= 0 || height <= 0) return;
    x *= (float)state->width / width;
    y *= (float)state->height / height;
    SkMouseInput *mouse = &state->pending.mouse;
    if (state->mouse_position_valid) {
        mouse->delta.x += x - mouse->position.x;
        mouse->delta.y += y - mouse->position.y;
    }
    mouse->position = (Vec2){x, y};
    state->mouse_position_valid = true;
}

static void sk_window_pump(void) {
    if (!sk_sdl_main_thread()) sk_visual_panic("Linux Window events require the main thread");
    if (!sk_sdl_windows) return;
    SDL_Event event;
    while (SDL_PollEvent(&event)) {
        if (event.type == SDL_EVENT_QUIT) {
            for (SkWindowState *state = sk_sdl_windows; state; state = state->next) state->open = false;
            continue;
        }
        SDL_WindowID id;
        switch (event.type) {
            case SDL_EVENT_WINDOW_CLOSE_REQUESTED:
            case SDL_EVENT_WINDOW_FOCUS_LOST:
            case SDL_EVENT_WINDOW_RESIZED: id = event.window.windowID; break;
            case SDL_EVENT_KEY_DOWN:
            case SDL_EVENT_KEY_UP: id = event.key.windowID; break;
            case SDL_EVENT_MOUSE_MOTION: id = event.motion.windowID; break;
            case SDL_EVENT_MOUSE_BUTTON_DOWN:
            case SDL_EVENT_MOUSE_BUTTON_UP: id = event.button.windowID; break;
            case SDL_EVENT_MOUSE_WHEEL: id = event.wheel.windowID; break;
            default: continue;
        }
        SkWindowState *state = sk_sdl_windows;
        while (state && state->id != id) state = state->next;
        if (!state || !state->open) continue;
        switch (event.type) {
            case SDL_EVENT_WINDOW_CLOSE_REQUESTED:
                state->open = false;
                SDL_HideWindow(state->native);
                break;
            case SDL_EVENT_WINDOW_FOCUS_LOST:
                for (int key = 0; key < 256; ++key) sk_window_button(&state->pending.keys[key], false);
                for (int button = 0; button < 3; ++button)
                    sk_window_button(&state->pending.mouse.buttons[button], false);
                state->mouse_position_valid = false;
                break;
            case SDL_EVENT_WINDOW_RESIZED:
                state->mouse_position_valid = false;
                break;
            case SDL_EVENT_KEY_DOWN:
            case SDL_EVENT_KEY_UP: {
                int key = sk_sdl_key(event.key.key);
                if (key >= 0) sk_window_button(&state->pending.keys[key], event.type == SDL_EVENT_KEY_DOWN);
                sk_window_button(&state->pending.keys[0x10], (event.key.mod & SDL_KMOD_SHIFT) != 0);
                sk_window_button(&state->pending.keys[0x11], (event.key.mod & SDL_KMOD_CTRL) != 0);
                sk_window_button(&state->pending.keys[0x12], (event.key.mod & SDL_KMOD_ALT) != 0);
                break;
            }
            case SDL_EVENT_MOUSE_MOTION:
                sk_sdl_mouse(state, event.motion.x, event.motion.y);
                break;
            case SDL_EVENT_MOUSE_BUTTON_DOWN:
            case SDL_EVENT_MOUSE_BUTTON_UP: {
                sk_sdl_mouse(state, event.button.x, event.button.y);
                int button = event.button.button;
                if (button >= SDL_BUTTON_LEFT && button <= SDL_BUTTON_RIGHT)
                    sk_window_button(&state->pending.mouse.buttons[button - SDL_BUTTON_LEFT],
                                     event.type == SDL_EVENT_MOUSE_BUTTON_DOWN);
                break;
            }
            case SDL_EVENT_MOUSE_WHEEL:
                state->pending.mouse.wheel += event.wheel.direction == SDL_MOUSEWHEEL_FLIPPED ?
                    -event.wheel.y : event.wheel.y;
                break;
        }
    }
}

static int64_t sk_sdl_window_show(SkWindowState *state, const SkCanvas *canvas) {
    void *pixels;
    int pitch;
    if (!SDL_LockTexture(state->texture, NULL, &pixels, &pitch)) return 2;
    size_t row_bytes = (size_t)canvas->width * sizeof(uint32_t);
    for (size_t y = 0; y < (size_t)canvas->height; ++y)
        memcpy((uint8_t *)pixels + y * (size_t)pitch, canvas->pixels + y * (size_t)canvas->width, row_bytes);
    SDL_UnlockTexture(state->texture);
    return SDL_RenderTexture(state->renderer, state->texture, NULL, NULL) &&
           SDL_RenderPresent(state->renderer) ? 0 : 2;
}
#endif
