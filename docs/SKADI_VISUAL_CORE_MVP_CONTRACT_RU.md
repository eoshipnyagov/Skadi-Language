# Skadi Visual Core: Canvas v0 Contract

Дата: 2026-07-30
Обновление: 2026-10-11 (актуализация реализации и первый bitmap text slice).
Статус: **accepted / experimental implementation**

## 1. Цель

Canvas v0 проверяет минимальный practical-first visual core без превращения
Skadi в graphics framework:

```text
portable software Canvas + separate platform presenter
```

Публичное API должно оставаться маленьким, предсказуемым и совместимым с
ресурсной моделью языка.

## 2. Типы

| Тип | Категория | Представление v0 |
|---|---|---|
| `Color` | value-safe | RGBA8 |
| `Rect` | value-safe | четыре C `float`: `x`, `y`, `width`, `height` |
| `Canvas` | linear resource | размеры и owning RGBA framebuffer |
| `Window` | linear resource | platform presentation handle |
| `Input` | value-safe | снимок клавиатуры и мыши за кадр |
| `MouseInput` | value-safe | позиция, движение, прокрутка и кнопки |
| `ButtonState` | value-safe | независимые `down`, `pressed`, `released` |
| `Key`, `MouseButton` | nominal values | платформенно-независимые имена клавиш и кнопок |

`Color` и `Rect` копируются по значению и разрешены в struct/List/Task/Channel.
`Canvas` и `Window` не являются task-safe или channel-safe.

Для `Canvas` и `Window` запрещены:

- копирование и повторное присваивание;
- хранение в `constant`;
- возврат без явного `return move`;
- обычный параметр по значению без `move`;
- передача через Task/Channel.

Заимствующий ресурсный параметр обязан быть `edit` или `view`. Изменяющие методы
Canvas требуют mutable receiver. `Window.present` принимает
`edit Canvas`, делая borrow явным в месте вызова.

Для заимствования параметр объявляется `edit` или `view`; для передачи владения
используются параметр `move Canvas`/`move Window` и явный `move` в месте вызова.
Ресурс можно передать новому имени через `Canvas next = move frame` или вернуть
из factory через `return move frame`. После move старый владелец недоступен;
cleanup выполняет новый владелец. Параметр с borrow не может отдать владение.

## 3. Конструкторы

```skadi
new Color rgba = color(129, 162, 190, 255)
new Color hex = color_hex("#81a2be", 255)
new Rect area = rect(8.0, 8.0, 64.0, 32.0)
Canvas frame = canvas(320, 200)
Window window = windows.open("Title", 320, 200)
```

Контракты:

- компоненты `color` и alpha имеют тип `Int` и runtime-диапазон `0..255`;
- `color_hex` принимает `rrggbb` или `#rrggbb`, ровно шесть hex-цифр;
- `rect` принимает numeric-аргументы; текущий C runtime хранит поля как `float`;
- размеры Canvas/Window имеют тип `Int` и должны быть положительными;
- ошибка visual runtime использует код `SC-RT-330`.

## 4. Цветовая палитра

Короткие алиасы `Color.black/red/green/yellow/blue/magenta/cyan/white` используют
мягкие оттенки терминальной палитры. Они намеренно не равны чистым
`#ff0000`, `#00ff00` и `#0000ff`.

Полный стабильный vocabulary Canvas v0:

```text
Color.terminal_black
Color.terminal_red
Color.terminal_green
Color.terminal_yellow
Color.terminal_blue
Color.terminal_magenta
Color.terminal_cyan
Color.terminal_white
Color.terminal_bright_black
Color.terminal_bright_red
Color.terminal_bright_green
Color.terminal_bright_yellow
Color.terminal_bright_blue
Color.terminal_bright_magenta
Color.terminal_bright_cyan
Color.terminal_bright_white
Color.transparent
```

Конкретные RGB-значения являются частью visual regression baseline v0, но могут
быть пересмотрены до объявления API stable.

## 5. Rasterizer

Canvas v0 реализует:

```text
clear
pixel
line
rect
fill_rect
circle
fill_circle
text
measure_text
checksum
```

Инварианты:

- software rendering и одинаковый алгоритм на host-платформах;
- source-over alpha blending;
- координаты `Vec2`/`Rect` округляются одинаковым half-away-from-zero правилом;
- drawing за границами безопасно клиппируется;
- отрицательный radius вызывает `SC-RT-330`;
- неположительный размер Rect является no-op;
- drawing operation не выполняет скрытых аллокаций;
- `checksum()` существует для deterministic headless/CI regression tests.

## 6. Backend

Canvas не знает об окне. `Window` показывает уже готовый framebuffer:

```skadi
window.present(edit frame)
```

Первый backend:

- Win32 window creation;
- 32-bit software framebuffer presentation через GDI;
- обработка минимальной очереди сообщений в `present`/`is_open`;
- явные `is_open()` и `close()`;
- deterministic cleanup при выходе из scope.

Headless Canvas не должен включать или линковать Window backend. Официальный CLI
добавляет `gdi32` и `user32` только для Windows toolchain; будущие backend-библиотеки должны
подключаться аналогично.

На не-Windows target вызов `windows.open` пока завершается `SC-RT-330`.

### 6.1. Win32 Input slice

`Window` хранит живое состояние ввода, а `window.input` отдаёт копируемый
`Input` текущего кадра. В пользовательском цикле нет отдельного `poll`:
`is_open()` и `present()` обслуживают Win32 messages. Переходы клавиш и
кнопок накапливаются между кадрами; первое чтение после `present()` публикует
их как один снимок. Повторное чтение в том же кадре не стирает edge flags.

`input.key(Key.W)` и `mouse.button(MouseButton.Left)` возвращают
`ButtonState`. `down` отражает последнее состояние, `pressed` и `released`
независимо фиксируют хотя бы один переход за кадр. Нажатие и отпускание
между кадрами выставляет оба edge flags. `MouseInput` содержит `position`,
`delta` и `wheel`; координаты относятся к клиентской области Window, начало
слева сверху. Потеря фокуса снимает удерживаемые состояния.

Win32 WndProc хранит указатель на heap-allocated `SkWindowState`: возвращение
или `move` значения `Window` не меняет адрес состояния, а owner cleanup
освобождает его после уничтожения HWND. `Canvas` не зависит от Input.

## 7. Символьный текст: первый bitmap slice

Статус на 2026-10-11: реализован experimental bitmap text slice в основном
C lowering и новом Unicode backend. Методы доступны в CLI; завершение остальных
поверхностей миграции Text остается отдельной работой.

### 7.1. Связь с Text/Symbol

Canvas text опирается на Unicode-фундамент
[новый контракт Text/Symbol](TEXT_UNICODE_CONTRACT_DRAFT_RU.md), находящийся
в основе default backend. CLI использует Unicode carrier. Сам Canvas обходит Unicode scalar value через общий
`sk_utf8_decode`, принимает `(data, bytes)` и не использует `Char` или байтовую
индексацию для выбора глифа. Адаптеры `SkTextArgument` и `SkUnicodeTextArgument`
отделены от растеризатора; последний сохраняет явную длину нового carrier.

- Вход — `Text` с корректным UTF-8 и явной длиной, включая допустимый U+0000.
- Обход последовательный, по Unicode scalar value (`Symbol`), без создания
  промежуточного Symbol List и без повторного индексирования строки.
- Кодировка и ее проверка используют общий Text/Symbol codec. Новый Text уже
  валидирован; декодирование Canvas не создает индексную таблицу и не выполняет
  дополнительный предварительный проход. Legacy invalid UTF-8 вызывает `SC-RT-330`.
- Один scalar value не обязан быть одной графемой или одним глифом. Полное
  shaping, нормализация, bidi и grapheme layout не входят в первый шаг.
- Корректный символ без глифа занимает одну ячейку с replacement box;
  ошибочный UTF-8 завершает программу, а не превращается в replacement box.

Unicode lowering передает guarded `SkUnicodeTextArgument` и сохраняет длину
bindings/fields/lists/temporaries, включая NUL. Ресурсы Canvas/Window используют
тот же linear move/borrow ABI с cleanup при return, break и failure.
Window/Input snapshots подключены к default source lowering; POSIX GUI presenter
остаётся отдельным future backend, не ограничением snapshot API.

Прежний Text lowering передает metadata bindings/fields/lists, защищая чтение
compiler temporary guard. Прямые литералы используют `sizeof(literal)-1`,
точные временные concat/slice — размер их allocation. Операции legacy Text,
уже обрезавшие содержимое по NUL, не восстанавливаются этим адаптером.
Индексация и срезы самого Text этим Canvas slice не меняются.

### 7.2. Реализованное API и метрики

Встроенный моноширинный bitmap-шрифт рисует непосредственно в software
framebuffer. Глифы 5×7 размещены в ячейке 6×8. Покрытие: printable ASCII
U+0020..U+007E, русские буквы U+0410..U+044F и `Ё/ё` U+0401/U+0451.
Таблица глифов оригинальная, встроена в runtime и не требует внешних font assets.

```text
Canvas.text(Vec2 position, Text text, Color color[, Int scale]) returns Int
Canvas.measure_text(Text text[, Int scale]) returns Vec2
```

`text` возвращает 0 по соглашению остальных drawing methods. `position` задает
верхний левый угол первой ячейки. Масштаб целочисленный `1..268435455`, default 1.
Ошибочный масштаб и размеры блока выше 2147483647 вызывают `SC-RT-330`.
`measure_text` доступен через `view Canvas`, не рисует и возвращает ширину в `x`,
высоту в `y`; результат хранится как C `float`, как остальные Vec2 значения.
Метрики включают все ячейки и промежутки, включая последний межглифовый промежуток.

- Empty Text: 0×0.
- LF/CR начинают новую строку; CRLF — один перенос. Завершающий перенос учитывает
  дополнительную пустую строку; ширина — максимальная ширина среди строк.
- Tab переходит к следующему четырехъячеечному stop относительно начала строки.
- U+0000, остальные controls, combining marks и неподдерживаемые scalars рисуются
  replacement box с обычным advance. Normalization и shaping отсутствуют.

Рисующий метод требует mutable Canvas/`edit Canvas`, читает Text только на время
вызова и не сохраняет ссылку на него. Он использует существующие правила
округления, диапазона координат, отсечения и alpha blending. Рисование работает
headless, без platform font API, загрузки файлов и аллокаций внутри операции.
Невидимые участки глифов отсекаются до растеризации; стоимость включает проход
по входному тексту и обработку видимых участков, а не обход огромной невидимой
площади при масштабировании.

Рисование и измерение должны использовать одинаковые правила прохода и метрики.
Оба используют `sk_canvas_text_layout` в `src/codegen/canvas_text.c`.
Широкий Visual Core draft остается future reference: overload без явного Color,
`Size`, text_style и загружаемые fonts этим slice не добавлены.

### 7.3. Проверки расширения

- frontend: типы и арность, inline Vec2, запрет рисования через `view Canvas`;
- runtime: эталонные пиксели глифов, кириллица и `Ё/ё`, пустой Text, управляющие
  и неподдерживаемые символы согласно выбранной политике;
- явная длина: Text с U+0000 не обрезает остаток строки;
- координаты: частичное/полное отсечение, масштаб и переполнение;
- alpha: каждый покрытый пиксель глифа смешивается один раз;
- метрики: совпадение измерения и рисования для переносов и fallback;
- headless generated C: отсутствие оконных зависимостей и аллокаций рисования;
- интеграция с новым Text carrier, заимствованиями и временем жизни временных Text.

Native/frontend checks: `tests/canvas_text.rs`, O0/O2. Проверены literal NUL,
новый carrier с NUL/кириллицей/emoji fallback, отсутствие аллокаций при рисовании
и измерении, clipped alpha pixels по отдельному oracle, размеры, пустые строки,
CRLF/tab, неправильные scale/UTF-8/координаты, huge offscreen scaling,
borrowed/temporary/field/list inputs. Оконный пример: `examples/canvas-text/`.

Текстовый ввод с учетом раскладки остается самостоятельным расширением Window/Input.

## 8. Отложено

Архитектурное направление следующего расширения: [платформенный host, задача
Canvas и явная публикация кадров](internal/CANVAS_PLATFORM_HOST_PLAN_RU.md).
План включает thread affinity, владение буферами, Android и embedded display
adapters; он не добавляет реализованные методы или task-safe Canvas в v0.

- ordered event stream, layout-aware text input, touchscreen и gamepad;
- resize, scaling и DPI policy;
- загружаемые fonts, shaping и codecs изображений (готовый RGBA8 уже поддерживается);
- transforms, clipping stack и `Matrix2D`;
- Linux/macOS оконные backend;
- embedded display adapters;
- GPU acceleration;
- scene graph, UI layout и retained-mode abstractions.

Эти пункты расширяют backend и visual vocabulary, но не должны менять базовую
формулу: Canvas рисует, backend показывает.

## 9. Release gate Canvas v0

Canvas v0 считается пригодным для текущей experimental-линии, если:

- frontend проверяет типы, методы и resource/borrow правила;
- generated C компилируется для headless Canvas;
- Win32 lowering содержит отдельный presenter и правильные link flags;
- deterministic scene закреплена контрольной суммой;
- showcase использует `color_hex`, палитру, Rect и Circle;
- пользовательская RU/EN документация синхронизирована с реализацией.
