enum { frame_width = 32, frame_height = 18 };
/* Test barriers allow the host to choose when publishing can advance. */
static unsigned draw_limit = 1;
static bool producer_waiting_for_buffer, producer_stopped;

void host_probe_init(void) {
    record_host_thread();
    for (int slot = 0; slot < 2; ++slot)
        buffers[slot] = sk_canvas_create(frame_width, frame_height);
}

static SkColor frame_color(unsigned number) {
    return (SkColor){(uint8_t)(40 + 20 * number), 90, 155, 255};
}

bool host_probe_draw(void) {
    assert(!is_host_thread());
    lock_frames();
    while (!closed) {
        bool no_free_buffer = free_frame() == no_frame;
        if (published < draw_limit && !no_free_buffer) break;
        producer_waiting_for_buffer = published < draw_limit && no_free_buffer;
        if (producer_waiting_for_buffer) notify_frames();
        wait_for_change();
    }
    producer_waiting_for_buffer = false;
    if (closed) {
        producer_stopped = true;
        notify_frames();
        unlock_frames();
        return false;
    }
    int slot = free_frame();
    unsigned number = published;
    unlock_frames();

    sk_canvas_clear(&buffers[slot], frame_color(number));
    sk_canvas_fill_rect(&buffers[slot], (SkRect){(float)number, 1, 2, 2},
                        (SkColor){250, 220, 140, 255});

    lock_frames();
    publish_frame(slot);
    unlock_frames();
    return true;
}

static void check_pixels(const SkCanvas *canvas, unsigned number) {
    uint32_t background = sk_color_pack(frame_color(number));
    uint32_t mark = sk_color_pack((SkColor){250, 220, 140, 255});
    for (unsigned y = 0; y < frame_height; ++y)
        for (unsigned x = 0; x < frame_width; ++x)
            assert(canvas->pixels[y * frame_width + x] ==
                   (y >= 1 && y < 3 && x >= number && x < number + 2 ? mark : background));
}

void host_probe_consume(void) {
    assert(is_host_thread());
    lock_frames();
    while (published < 1) wait_for_change();
    int first = take_frame();
    assert(first != no_frame && frame_number[first] == 0);
    draw_limit = 3;
    notify_frames();
    while (!producer_waiting_for_buffer) wait_for_change();
    assert(published == 2 && pending != no_frame && frame_number[pending] == 1);
    unlock_frames();
    check_pixels(&buffers[first], 0);

    lock_frames();
    release_frame();
    while (published < 3) wait_for_change();
    assert(replaced == 1);
    int last = take_frame();
    assert(last != no_frame && frame_number[last] == 2);
    draw_limit = 5;
    notify_frames();
    while (!producer_waiting_for_buffer) wait_for_change();
    assert(published == 4 && pending != no_frame && frame_number[pending] == 3);

    close_frames();
    /* The producer must wake and stop even while the host holds a frame. */
    while (!producer_stopped) wait_for_change();
    unlock_frames();
    check_pixels(&buffers[last], 2);

    lock_frames();
    release_frame();
    unlock_frames();
}

void host_probe_destroy(void) {
    assert(producer_stopped);
    destroy_frames();
    puts("canvas host probe passed");
}
