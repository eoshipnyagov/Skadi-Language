# Embedded в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>esp32-idf</code>
  </div>
  <p class="skadi-hero__lead">Первый экспериментальный ESP32/ESP-IDF target. Обычная модель Skadi поверх FreeRTOS.</p>
</div>

<div class="skadi-meta">
  <span class="skadi-meta__status">Experimental · v1.3</span>
  <span class="skadi-meta__field"><b>Появилось</b> v1.3</span>
  <span class="skadi-meta__field"><b>Обновлено</b> <!--@updated--></span>
  <span class="skadi-meta__field"><b>Коммит</b> <!--@commit--></span>
</div>

## Сводка {#summary}

<table class="skadi-summary">
  <thead>
    <tr><th>Возможность</th><th>Кратко</th><th>Статус</th></tr>
  </thead>
  <tbody>
    <tr><td>Target <code>esp32-idf</code></td><td>32-битный Int, ESP-IDF entry</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td>Задачи/каналы</td><td>FreeRTOS tasks / bounded queues</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td>Прерывания</td><td>GPTimer + GPIO ISR, ISR-safe <code>try_send</code></td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td>Размещение</td><td>статическое через <code>[embedded]</code></td><td><span class="skadi-pill">Experimental</span></td></tr>
  </tbody>
</table>

## Зачем Embedded {#why}

Цель — не выставлять FreeRTOS отдельной фичей, а сделать обычную модель Skadi
применимой на MCU. RTOS остаётся backend-механизмом и не протекает в Skadi-код.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong>Один словарь языка.</strong> <code>Task</code>/<code>Channel</code>/<code>Duration</code>/<code>on interrupt</code> одинаковы на host и MCU.</li>
    <li><strong>Различия — в target-профиле.</strong> Не второй диалект, а capabilities и diagnostics.</li>
  </ul>
</div>

## Быстрый запуск ESP32-примера {#quick}

Нужны ESP-IDF 5.4+ и активированная среда (`idf.py`, `IDF_PATH`):

```powershell
cd examples/embedded-esp32-blink
skadi embedded prepare
skadi embedded build
skadi embedded flash --port COM7 --monitor
```

То же через общую команду: `skadi build --target esp32-idf`. `skadi run --target
esp32-idf` запрещён — firmware нельзя исполнить как host process.

## Вертикальный сценарий {#scenario}

1. hardware GPTimer входит через `on interrupt`;
2. handler выполняет только interrupt-safe `try_send` в bounded Channel;
3. обычная Task получает событие, переключает GPIO и пишет в serial output;
4. board-specific GPIO остаётся в небольшом declared C adapter.

```skadi
Channel(Int) events = channel(4)
Interrupt button = interrupts.gpio(4, InterruptEdge.Falling, GpioPull.Up)

on interrupt button {
    events.try_send(4)
}
```

`InterruptEdge`: `Rising/Falling/Change/Low/High`; `GpioPull`: `None/Up/Down`.

## Embedded-настройки проекта {#config}

```toml
[embedded]
chip = "esp32"
allocation = "static"
task_stack_bytes = 4096
task_priority = 2
task_core = "any"
```

При `allocation = "static"` ёмкость каждого `channel(N)` должна быть положительным
literal. Статическое размещение относится к управляющим объектам Task/Channel, а не
обещает отсутствие heap во всей программе. Повторное создание занятого слота —
`SC-RT-301` (Task) / `SC-RT-311` (Channel).

<details class="skadi-spoiler" markdown="1">
<summary>Текущая матрица и ограничения</summary>

Windows/Linux/macOS — release-tested desktop; ESP32/ESP-IDF — experimental (SDK
build in CI, локальные прогоны на ESP32 ETH01, полная HIL-матрица не закрыта).

Нет общего device API для ADC/PWM/UART/SPI/I2C; `[native].libraries`/`library_paths`
для ESP-IDF отклоняются (board adapter — ESP-IDF components). Нет hard real-time
гарантий, emulator/HIL matrix и embedded Canvas backend. Критерий завершения —
smoke на реальном устройстве + зафиксированная плата и pinout.
</details>
