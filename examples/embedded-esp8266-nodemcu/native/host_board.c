#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>

void board_init(void) { puts("smoke start"); }
void board_set_led(bool enabled) { printf("led=%d\n", enabled ? 1 : 0); }
void board_wait_ms(int32_t milliseconds) { (void)milliseconds; }
void board_report(int32_t step, int32_t checksum) {
    printf("step=%ld checksum=%ld\n", (long)step, (long)checksum);
}
