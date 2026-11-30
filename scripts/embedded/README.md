# ESP32 через UART BeagleBone Black

## Рабочие файлы на BeagleBone — в RAM

Для дальнейших тестов использовать каталог `/dev/shm/skadi-hardware/<тест>`:
он находится в tmpfs. Скопировать туда скрипты и небольшие firmware-пакеты,
там же создавать UART/JSON/console журналы. После проверки переносить результаты
на компьютер; содержимое tmpfs пропадает при перезапуске BeagleBone.
`/tmp` на текущем образе не следует считать RAM-каталогом.
Операционная система при этом продолжает загружаться с SD.

Проверка задержек и RAM с записью только в tmpfs:

```sh
sudo chrt -f 20 python3 /dev/shm/skadi-bbb-health/bbb_health_probe.py --seconds 120
```

Скрипт `bbb_health_probe.py` находится в этом каталоге репозитория;
сначала его нужно скопировать на BeagleBone.

Проверенная конфигурация: Windows + WSL Ubuntu с ESP-IDF v5.4.3,
BeagleBone Black Debian 11 по USB (`192.168.7.2`), ESP32 ETH01 с 8 MB flash.
На BeagleBone нужны Python 3, pyserial и esptool. Скрипт записи принимает
также путь к отдельному `esptool.py` версии 3.0, использованному в этом тесте.

## Сборка на Windows

Из корня репозитория:

```powershell
./scripts/embedded/build_esp32_wsl.ps1 `
  -ProjectPath ./examples/embedded-esp32-pi-interrupt `
  -IdfPath /home/eos/.cache/skadi-idf-release/esp-idf-v5.4.3
```

Скрипт выполняет `skadi embedded prepare`, собирает проект в Linux-каталоге
`~/.cache/skadi/<имя примера>` и копирует пакет в `build/firmware` примера.
При изменении `sdkconfig.defaults` пересоздаёт конфигурацию этого кеша.
Готовый пакет содержит три bin, ELF, `sdkconfig` и `flasher_args.json`.

## Подключение и запись

- P9_24 BeagleBone (TX) → RX ESP32.
- P9_26 BeagleBone (RX) ← TX ESP32.
- Общая земля; UART 3.3 V, порт `/dev/ttyS1`.
- В этой схеме отсутствует управление EN/BOOT с BeagleBone.
  Режим загрузки переключается вручную.

На BeagleBone после перезагрузки:

```sh
config-pin P9_24 uart
config-pin P9_26 uart
```

Скопировать содержимое пакета и оба Python-скрипта в отдельный каталог
BeagleBone. Остановить UART-монитор перед записью. Соединить IO0 с GND,
отключить питание ESP32 минимум на 5 секунд и включить снова.
Затем в каталоге пакета:

```sh
python3 flash_esp32_uart.py . --esptool /tmp/skadi-esptool.py
python3 -u esp32_uart_monitor.py --scenario pi --seconds 180 --log pi-uart.log
```

После `UART READY` освободить IO0 и переподключить питание ESP32.
Монитор проверяет маркеры сценария, ошибки и перезапуски после начала теста;
после финального маркера слушает ещё 5 секунд. Код завершения 0 означает PASS.
Запись использует параметры и адреса из манифеста ESP-IDF, затем esptool
проверяет записанные данные. `no_reset` оставляет переключение режима оператору.

## Резервная копия исходного flash

До первой записи прочитаны все 8 MB. Резервная копия сохранена:

- На Windows: `D:\YandexDisk\Skadi\.codex\hardware\esp32-eth01\esp32-eth01-before-skadi-20261014.bin`.
- На BeagleBone: `/home/debian/skadi-hardware/esp32-backups/esp32-eth01-before-skadi-20261014.bin`.

SHA256: `ed64168ed359ce933fb38e2a1b04b794321bc9b0aa61884edcb679cdb5251623`.
Для восстановления перевести ESP32 в загрузчик, остановить монитор и выполнить:

```sh
python3 /tmp/skadi-esptool.py --chip esp32 --port /dev/ttyS1 --baud 460800 \
  --before no_reset --after no_reset write_flash --flash_size keep \
  0x0 /home/debian/skadi-hardware/esp32-backups/esp32-eth01-before-skadi-20261014.bin
```

После успешной проверки хеша освободить IO0 и переподключить питание.
Исходная прошивка в ходе теста не восстанавливалась; на плате оставлен тест π.
