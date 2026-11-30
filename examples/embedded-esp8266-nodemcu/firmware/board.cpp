#include <Arduino.h>
#include <stdint.h>

extern "C" int skadi_program_main(void);

extern "C" void board_init(void) {
    Serial.begin(115200);
    pinMode(LED_BUILTIN, OUTPUT);
    digitalWrite(LED_BUILTIN, HIGH);
    delay(200);
    Serial.println("Skadi ESP8266 smoke start");
}

extern "C" void board_set_led(bool enabled) {
    digitalWrite(LED_BUILTIN, enabled ? LOW : HIGH);
}

extern "C" void board_wait_ms(int32_t milliseconds) {
    delay(milliseconds);
}

extern "C" void board_report(int32_t step, int32_t checksum) {
    Serial.printf("step=%ld checksum=%ld\r\n", (long)step, (long)checksum);
}

void setup() {
    skadi_program_main();
}

void loop() {
    delay(1000);
}
