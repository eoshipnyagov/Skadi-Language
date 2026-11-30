#include <stdint.h>
#include "esp_rom_uart.h"
#include "esp_timer.h"
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"

// UART0 console RX, non-echoing. -1 is a timeout. No UART driver ownership changes.
int32_t board_read_byte(int32_t timeout_ms) {
    int64_t deadline = esp_timer_get_time() + (int64_t)timeout_ms * 1000;
    do {
        uint8_t value;
        if (esp_rom_output_rx_one_char(&value) == 0) return value;
        if (esp_timer_get_time() >= deadline) return -1;
        vTaskDelay(1);
    } while (1);
}
