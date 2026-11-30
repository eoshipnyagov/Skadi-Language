#include <stdint.h>
#include <stdio.h>
#include "esp_rom_uart.h"
#include "esp_timer.h"
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"

int32_t board_read_byte(int32_t timeout_ms) {
    int64_t deadline = esp_timer_get_time() + (int64_t)timeout_ms * 1000;
    do {
        uint8_t value;
        if (esp_rom_output_rx_one_char(&value) == 0) return value;
        if (esp_timer_get_time() >= deadline) return -1;
        vTaskDelay(1);
    } while (1);
}

// Format into a bounded buffer, transmit directly through ROM UART TX.
// This bypasses Skadi output, FILE buffering and the VFS write path.
int32_t board_write_record(int32_t mode, int32_t id, int32_t sequence) {
    char line[128];
    int length = snprintf(line, sizeof(line),
        "DIAG_ROW mode=%ld id=%ld seq=%ld text=Я中🙂 check=%ld\n",
        (long)mode, (long)id, (long)sequence, (long)(id * 10000 + sequence));
    if (length < 0 || length >= sizeof(line)) return -1;
    for (int i = 0; i < length; ++i) {
        if (esp_rom_output_tx_one_char((uint8_t)line[i]) != 0) return -1;
    }
    return length;
}
