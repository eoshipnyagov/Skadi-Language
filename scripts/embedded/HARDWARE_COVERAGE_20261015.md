# Skadi на ESP32: непроверенные функции, 2026-10-15

Аудит текущего дерева исходников. Область: реально выполнявшиеся образы на
ESP32 ETH01 (ESP32-D0WD-V3, ESP-IDF v5.4.3), а не все микроконтроллеры.
Программа, которая только сгенерировалась/собралась или существует как пример,
не считается аппаратно проверенной.

Источники: `src/builtins.rs`, ограничения `src/codegen/c.rs`, runtime/lowering,
host-тесты и исходники/отчёты реально запущенных примеров:

- [PI и GPTimer](../../examples/embedded-esp32-pi-interrupt/README.md).
- [Модули и 10-минутный тест](../../examples/embedded-esp32-modules/README.md).
- [Полный UART IO, включая серии с паузами](../../examples/embedded-esp32-uart-io/README.md).
- [Сравнение путей UART output](../../examples/embedded-esp32-uart-diagnostic/README.md).

Встроенный input не считается проверенным: проверен UART native-адаптер.
Принятие пользователем текущего этапа проверки Skadi не расширяет покрытие
на функции, отсутствующие в этих программах.

## Приоритетные пробелы аппаратного покрытия

| Группа | Что ещё не прогоняли на плате |
|---|---|
| Управление Task | `stop`, `stopping`, остановка вычисляющей задачи и задачи, заблокированной на Channel; `wait ... for ... on error`, успех/timeout/последующий join; worker `return error` |
| Channel | `send_for`, положительный deadline у `receive_for` с измерением времени; закрытие канала при заблокированных send/receive; несколько consumers; гонки stop/close/timeout |
| Динамические Task/Channel | `allocation="dynamic"`, одновременно живые объекты из одного места создания; owned Text/Path/List/struct payloads в dynamic Channel, отказы выделения памяти |
| Memory | `memory.static`, `memory.child`, `allow grow`, вложенные placement, исчерпание ненулевого бюджета и восстановление, cleanup при break/continue/return/error |
| Данные/владение | `view`/`edit` списков и struct; методы `my`, вложенные struct, `label`/`tag`/`when`, вложенные List, списки nominal/managed struct и глубоко вложенные snapshots |
| C ABI | `external danger fn` с ошибкой/out-результатом, `external struct`, `view/edit Buffer(T)`, opaque `external resource` с view/edit/move и factory/close |
| Прерывания | Физический `interrupts.gpio`: фронты, уровни, pull; переполнение Channel из ISR и обработка отказа try_send; несколько одновременных GPTimer, повторное создание/удаление |
| Настройки RTOS | Явная affinity 0/1, разные приоритеты, динамическая policy, отказы/лимиты создания, диагностика недостаточного stack; проверены только выбранные static stack/priority/core=any профили |
| Числовые аварии | Переполнение/деление на ноль/ошибка индекса с ожидаемой диагностикой на MCU, NaN/Infinity, все fixed-width края, экстремальные Duration/ByteSize |
| Периферия | Реальное переключение/чтение GPIO native-адаптером, устройства ADC/PWM/I2C/SPI, Ethernet/Wi-Fi; наличие ESP32 ETH01 само по себе не проверяет сеть |

### Что уже есть внутри этих групп

Не следует повторно объявлять всю группу непроверенной:

- Обычные run/wait, три перекрывающихся вычисления и использование обоих ядер — проверены.
- Повторное использование static slots, List/ByteSize Task/Channel, копии списков,
  structs с scalar полями, producer FIFO, заполненный try_send, дочитывание после close — проверены.
- `receive_for(0ns)` закрытого канала проверен; это не проверка живого deadline.
- GPTimer ISR → try_send → Task, прекращение таймера при выходе из scope — проверены.
- Простая Memory, place in, clear и отказ при нулевой capacity — проверены.
- Int/ByteSize/Angle/Duration/Vec3/Text списки использовались; это не покрывает все типы и методы списков.
- Базовые sin/cos/atan2, нормализация угла, Vec2 normalize/length и немного Vec3/Vec4 арифметики — проверены.
- Fixed-width числовая FFI и UART native RX/TX — проверены; это не весь C ABI.

## Отсутствующие вызовы builtin

В `src/builtins.rs` сейчас 102 зарегистрированных имени. В четырёх запущенных
семействах firmware встречаются 27 из них. Оставшиеся 75 разбиты ниже на
64 кандидата для проверки и 11 имён, относящихся к ограниченным ESP32 группам.
Это счётчик присутствия вызовов в исходниках, не процент полного тестового
покрытия: один вызов не проверяет все типы, значения и error paths.
Методы, операторы, Task/Channel/Memory/Interrupt и FFI в эти 102 имени не входят.

### Text, Symbol и форматирование

`to_text`, `replace`, `join`, `byte_len`, `contains`, `find`, `slice`, `text_bytes`,
`symbol_text`, `symbol_from_text`, `symbol_code`, `symbol_from_code`, `fs.join`.

Дополнительно: embedded NUL, Unicode scalar indexing, пустые разделители,
невалидный Symbol, Path без файлового I/O, Text/Path snapshots между задачами.
Split/concat/text_from_utf8 уже проверены на выбранных кейсах.

### Математика

`min`, `max`, `clamp`, `floor`, `ceil`, `round`, `sign`, `trunc`, `fract`,
`lerp`, `inverse_lerp`, `remap`, `smoothstep`, `sqrt`, `root`,
`is_nan`, `is_finite`, `is_infinite`.

### Angle и векторы

`tan`, `asin`, `acos`, `atan`, `as_degrees`, `angle_delta`, `lerp_angle`,
`rotate`, `dot`, `length_sq`, `distance`, `distance_sq`, `cross`.

`Angle` как отдельный Task-result/Channel payload тоже не проверялся;
Angle-поле struct в Channel и Angle List проверялись.

### Время

`delay`, `duration_from_seconds`.

Непроверенные ветви уже используемых функций: sleep(0/negative), большие
интервалы, точность/нагрузка разных периодов, floating Duration conversions.

### Числа и биты

`as_i8`, `as_i16`, `as_i64`, `as_u16`, `as_u32`, `as_u64`, `as_f32`,
`wrapping_add`, `wrapping_sub`, `wrapping_mul`, `wrapping_neg`,
`bit_and`, `bit_or`, `bit_xor`, `bit_not`, `bit_shift_left`, `bit_shift_right`, `bit_write`.

`as_i32`, `as_u8`, `as_f64`, bit_set/clear/toggle/is_set уже вызывались,
но не на всех ширинах и крайних значениях.

### Новые относительно выполненного набора функции

Текущий каталог включает `to_text`, `as_degrees`, `angle_delta`, `lerp_angle`,
`rotate`, `duration_from_seconds`. В прошедших аппаратных программах они не
вызывались. Новое форматирование прямого output(Angle/Duration/ByteSize) также
требует аппаратной проверки: раньше выводились извлечённые числовые величины.

## Пока не поддерживается профилем ESP32

Это не просто пропущенные аппаратные тесты:

- `input`, `args`, `read`, `write`, `fs.open`, `fs.list`, `fs.is_dir`:
  frontend/codegen отклоняет встроенный OS I/O с SC-CG-303.
- `color`, `color_hex`, `rect`, `canvas` и visual-типы Color/Rect/Canvas/Window/Input:
  текущая проверка visual runtime отклоняет нормальное использование на ESP-IDF.
- Общего device API для ADC/PWM/I2C/SPI/UART нет; это будущая реализация
  либо отдельные native adapters, а не вызов готовой языковой функции.
- `try_receive` и `select` у Channel пока отсутствуют вообще.
- Другие chip/board/архитектуры не покрыты нашими ESP32 прогонами.

`fs.join` намеренно вынесен в кандидаты: это операция над путями, она не входит
в список запрещённого ESP I/O в `expression_uses_esp_unsupported_io`.
Статические Channel с Text/Path (в том числе внутри payload) отдельно запрещены;
для их аппаратного теста нужен dynamic профиль.

## Предлагаемые следующие пакеты

1. **Task lifecycle / deadlines:** stop/stopping, blocked send/receive, timed wait,
   close и timeout; самый значимый ещё не проверенный runtime-контракт.
2. **Memory / dynamic payloads:** static/child/grow, бюджет/OOM/recovery, dynamic
   Task/Channel, Text и вложенные snapshots.
3. **Builtin sweep:** все 64 оставшихся имени без GPIO; компактные assertions,
   вывод только коротких итогов сериями с паузами, приёмник/журналы в RAM BBB.
4. **Native ABI:** buffers, records, resources и ошибки адаптеров.
5. **GPIO ISR:** после выбора свободных пинов и внешнего источника сигнала.

Этот аудит сам по себе не добавляет аппаратного покрытия: новых прошивок
в рамках проверки списка не записывалось.
