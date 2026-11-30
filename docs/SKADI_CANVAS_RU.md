# Canvas и Visual Core

Статус: **experimental Canvas v0** в ветке `v1.2`.

Canvas v0 — небольшой immediate-mode 2D-слой:

```text
Canvas рисует в программный framebuffer; платформенный Window показывает кадр.
```

Это не UI framework и не игровой движок. Текущий слой нужен, чтобы проверить
синтаксис, модель ресурсов, базовый rasterizer и отделение платформенного
backend от кода рисования.

## Актуальная поверхность

На 2026-10-14 software drawing, bitmap text/measure_text и Window/Input
подключены к default Unicode CLI. Это исполняемое ядро, не future API.

| Платформа | Software Canvas и текст | Окно и живой ввод |
|---|---|---|
| Windows | Реализованы | Реализованы через Win32 |
| Linux | Реализованы | Синхронный SDL3 host через CLI, главный поток |
| Другие POSIX | Реализованы, headless | Отдельный оконный прогон требуется |
| macOS | Общий host rasterizer; отдельная native-проверка ещё нужна | Presenter пока не реализован |
| Embedded | Наличие общего C-кода не является поддержкой конкретного display | Отдельный display contract не реализован |

На Linux доступны `window.open(title, width, height) on error failure`
и `canvas_window.show(edit picture) on error failure`. Linux-релиз включает
статическую SDL3 и заголовки, которые установщик размещает рядом с CLI.
Для `skadi run` достаточно C-компилятора и обычной графической сессии Linux.
Комплект Canvas рассчитан на glibc 2.35 или новее.
При сборке CLI из исходников без комплекта runtime используется SDL3
версии 3.2 или новее через `pkg-config`.
Окно открывается и обслуживается в главном потоке.
Штатное закрытие при `show` даёт `ErrorReason.Closed`, отказ backend —
`IoError`, неверные размеры при открытии — `InvalidValue`.
Синхронный `show` возвращает управление после чтения пикселей, сохраняя
владение Canvas у приложения. Изменение размеров окна масштабирует
фиксированный Canvas с Nearest, сохраняя пропорции: содержимое вписывается
по меньшей стороне, поля заполняются чёрным, а координаты мыши
пересчитываются в координаты Canvas.

Пример [canvas-simple](../examples/canvas-simple/README.md) проверен
в X11 и Wayland под WSLg. Проверка на macOS отложена.

Для сложных сцен на Linux доступен
`window.run(title, width, height, draw_scene) on error failure`.
Функция `draw_scene(move Window canvas_window) returns Int` выполняется
в отдельной задаче Skadi. Через `canvas_window.get_framebuffer() on error`
она получает Canvas из пула двух буферов и передаёт готовый кадр через
`canvas_window.publish(move frame)`. Выход из области видимости возвращает
неопубликованный буфер в пул. При закрытии окна ожидающий запрос
пробуждается с `ErrorReason.Closed`. Host ждёт завершения задачи,
освобождает буферы и возвращает Int-результат функции рисования.
Пример и правила публикации описаны в [canvas-task](../examples/canvas-task/README.md).
В задаче рисования `canvas_window.presented_frames()` возвращает `i64` с числом
успешных показов host с открытия окна. Игровой полигон использует разницу
двух таких отсчётов для FPS. Замена ожидающего кадра счётчик не увеличивает.

## Быстрый пример

```skadi
Canvas frame = canvas(320, 200)
Window canvas_window = window.open("Skadi Canvas", 320, 200) on error { return 1 }

new Color background = color_hex("#1d1f21", 255)
new Rect panel = rect(24.0, 24.0, 272.0, 152.0)
new Vec2 center = {x = 160.0, y = 100.0}

frame.clear(background)
frame.fill_rect(panel, Color.terminal_blue)
frame.circle(center, 48.0, Color.terminal_bright_yellow)
frame.fill_circle(center, 12.0, color(213, 78, 83, 192))

while canvas_window.is_open() {
    canvas_window.show(edit frame)
    sleep(16ms)
}
```

`Canvas` и `Window` являются ресурсами: их нельзя копировать или передавать
обычным параметром по значению. Для изменения Canvas из функции используйте
`edit Canvas`, для чтения — `view Canvas`. Передача владения разрешена явно:
`Canvas next = move frame`, параметр `move Canvas` с вызовом `consume(move frame)`
и возврат `return move frame` из функции с `returns Canvas`. После передачи
старое имя недоступно. Подробнее — [владение ресурсами](ownership.md).

## Типы и конструкторы

| Форма | Результат | Назначение |
|---|---|---|
| `color(r, g, b, a)` | `Color` | RGBA-компоненты `0..255` |
| `color_hex("#rrggbb", a)` | `Color` | Шесть hex-цифр и alpha `0..255` |
| `rect(x, y, width, height)` | `Rect` | Прямоугольник с `Float`-координатами |
| `canvas(width, height)` | `Canvas` | Программный RGBA framebuffer |
| `windows.open(title, width, height)` | `Window` | Win32-окно для показа Canvas |

`Color` и `Rect` — обычные копируемые значения. `Canvas` владеет выделенным
пиксельным буфером, а `Window` — платформенным окном. Компилятор освобождает оба
ресурса детерминированно.

## Рисование

| Метод Canvas | Действие |
|---|---|
| `clear(color)` | Заполнить весь кадр |
| `pixel(position, color)` | Нарисовать пиксель |
| `line(from, to, color)` | Нарисовать линию |
| `rect(area, color)` | Нарисовать рамку |
| `fill_rect(area, color)` | Заполнить прямоугольник |
| `circle(center, radius, color)` | Нарисовать окружность |
| `fill_circle(center, radius, color)` | Заполнить круг |
| `text(position, text, color[, scale])` | Нарисовать текст встроенным растровым шрифтом |
| `measure_text(text[, scale])` | Получить размер текстового блока как `Vec2` |
| `checksum()` | Получить контрольную сумму framebuffer как `Int` |

Контрольная сумма детерминирована для одинакового кадра и настройки
`[numeric] int`. Она находится в положительном диапазоне настроенного `Int`
(ноль также допустим), поэтому запись в `Int`, возврат из функции и передача
через `Task(Int)` не меняют результат. При смене ширины `Int` число может
измениться: это инструмент проверки кадров, не криптографический hash и не
межплатформенный формат хранения контрольных сумм.

Методы используют source-over alpha blending. Координаты округляются
детерминированно, а пиксели за границами Canvas безопасно отсекаются.
Отрицательный радиус является runtime-ошибкой; прямоугольник с неположительным
размером ничего не рисует.

Координаты растеризации, конечные точки прямоугольника и радиус должны быть
конечными и находиться в диапазоне `-2147483647..2147483647` до округления.
Недопустимое значение завершает программу с `SC-RT-330`, а не вызывает
переполнение или некорректное преобразование. Округление половины идёт от нуля.
Один контур смешивает каждый покрытый пиксель только один раз, включая углы
и окружность нулевого радиуса. Фигуры отсекаются до обхода невидимых участков;
объём работы ограничен размером Canvas, а не огромными размерами фигуры.

## Вывод текста

Статус на 2026-10-11: реализован первый experimental bitmap text slice.

```skadi
Canvas frame = canvas(320, 80)
frame.clear(Color.black)
frame.text({x = 8.0, y = 8.0}, "Привет, Skadi!", Color.white, 2)
new Vec2 size = frame.measure_text("Привет, Skadi!", 2)
output(size.x, " x ", size.y)
```

Встроенный моноширинный шрифт имеет глифы 5×7 в ячейке 6×8 пикселей. Он включает
печатный ASCII и русскую кириллицу с `Ё/ё`. `position` — верхний левый угол
первой ячейки. `scale` — целый множитель `1..268435455`, по умолчанию 1;
масштабирование сохраняет четкие пиксели без сглаживания. Недопустимые координаты,
масштаб, переполнение размеров или ошибочный UTF-8 завершаются с `SC-RT-330`.

`measure_text` возвращает размер блока в пикселях: `Vec2.x` — ширина, `Vec2.y` —
высота. Это размеры ячеек с промежутками, включая промежуток после последнего
глифа, а не границы закрашенных пикселей. Измерение не рисует и разрешено через
`view Canvas`; рисование требует mutable Canvas/`edit Canvas`.

- Пустой текст имеет размер 0×0.
- LF, CR и CRLF начинают новую строку; CRLF считается одним переносом.
  Завершающий перенос добавляет пустую строку высотой одной ячейки.
- Tab переходит к следующей позиции, кратной четырем ячейкам от начала строки.
- Неподдерживаемый Unicode scalar value занимает одну ячейку с глифом-заглушкой.
  Это относится и к U+0000, прочим управляющим символам и combining marks.
  Нормализация, grapheme layout, bidi и shaping пока не выполняются.

Растеризатор обходит UTF-8 по Unicode scalar value через общий декодер Text/Symbol
и использует явную длину. Отрисовка и измерение работают без окна и без аллокаций
внутри операции; создание или копирование входного Text может аллоцировать.
Действуют существующие alpha blending и clipping Canvas.

CLI использует новый Unicode Text carrier; Canvas получает его явную длину
и сохраняет U+0000 в литералах, bindings, полях и временных значениях. Также
сохранен адаптер прежнего C lowering для существующих compiler tests; если
legacy Text producer уже обрезал данные по NUL, этот адаптер их не восстановит.
Индексы и срезы самого Text этим расширением не меняются.

Оконный пример: `examples/canvas-text/`. Технический контракт —
[Canvas contract](../internal/visual-core-mvp.md).
Текстовый ввод с клавиатуры остается отдельным расширением.
Window/Input snapshots подключены к default Unicode backend, включая
keyboard/mouse queries и value-safe List/Task/Channel. Оконный presenter доступен
на Windows и Linux с SDL3; другие POSIX-цели поддерживают headless Canvas.

## Изображения

`Image` владеет загруженными пикселями. `images.load_rgba8(path, width, height)`
принимает `Text` или `Path` и положительные размеры `Int`. Файл содержит ровно
`width × height × 4` байт в порядке R, G, B, A, без заголовка и отступов между
строками. Alpha хранится без предварительного умножения. Ошибки загрузки
обрабатываются через `on error`; пиксели освобождаются при выходе из scope.

```skadi
new Image ship = images.load_rgba8("assets/ship.rgba", 19, 13) on error {
    return 1
}
Canvas frame = canvas(320, 180)
frame.draw_image(view ship, rect(20.0, 30.0, 76.0, 52.0))
frame.draw_image(view ship, rect(280.0, 30.0, 76.0, 52.0), 22.5deg, {x = 0.5, y = 0.5}, ImageFilter.Linear)
```

Формы `draw_image` (сигнатуры в краткой записи):

```text
draw_image(view image, destination)
draw_image(view image, destination, filter)
draw_image(view image, destination, angle, pivot[, filter])
draw_image(view image, source, destination, angle, pivot, filter)
```

`source` — область атласа (`Rect` с целыми границами); без неё используется всё
изображение. `destination` — прямоугольник до поворота, его границы округляются
как координаты Canvas. Положительный `Angle` вращает по часовой стрелке. `pivot`
задаётся как `Vec2` в долях ширины и высоты `[0, 1]`; `(0.5, 0.5)` — центр.
Некорректные размеры, область или pivot дают `SC-RT-330`.

По умолчанию используется `ImageFilter.Nearest`. `ImageFilter.Linear` смешивает
соседние пиксели с учётом alpha, не выбирая отсчёты за пределами области атласа.
Canvas отсекает рисунок по своим краям. Изображение читается через `view`, без
копирования или промежуточного буфера в отрисовке. `Image` можно передать через
`move`; копирование ресурса не допускается.

API доступен в desktop Unicode backend, в том числе без окна. Пример
`examples/canvas-image/` на Win32 показывает 90° и 22.5°, отсечение и смену
фильтра клавишами `N` / `L`.

## Цвета

Короткие имена `Color.red`, `Color.green`, `Color.blue` и другие используют
мягкие, пригодные для интерфейсов оттенки, а не чистые RGB-крайности.

Полная 16-цветная палитра:

| Базовые | Яркие |
|---|---|
| `Color.terminal_black` | `Color.terminal_bright_black` |
| `Color.terminal_red` | `Color.terminal_bright_red` |
| `Color.terminal_green` | `Color.terminal_bright_green` |
| `Color.terminal_yellow` | `Color.terminal_bright_yellow` |
| `Color.terminal_blue` | `Color.terminal_bright_blue` |
| `Color.terminal_magenta` | `Color.terminal_bright_magenta` |
| `Color.terminal_cyan` | `Color.terminal_bright_cyan` |
| `Color.terminal_white` | `Color.terminal_bright_white` |

Дополнительно доступен `Color.transparent`.

Поля `r`, `g`, `b`, `a` значения `Color` имеют тип `Int` в диапазоне `0..255`.
Чтение возвращает байт канала; присваивание проверяет диапазон и при выходе за
него завершает программу с `SC-RT-330`, как `color()`. Поэтому цвет можно
осветлить, смешать с другим или изменить канал, не собирая его заново через
`color(...)`:

```skadi
new Color c = color(10, 20, 30, 255)
c.r = 200
new Int brightness = c.r + c.g + c.b
output(c.r, " ", brightness)
```

## Window backend

```skadi
while window.is_open() {
    window.present(edit frame)
    sleep(16ms)
}
```

Для новых примеров используются `window.open` и `show`. Прежние имена
`windows.open` и `present` доступны как совместимые вызовы. Headless Canvas,
рисование и `checksum()` не зависят от оконной системы и работают на текущих
host-целях. Размеры Window и Canvas при `present` должны совпадать.

`present()` и `is_open()` обрабатывают очередь сообщений Win32. Поэтому
длительную работу нельзя помещать между двумя итерациями presentation loop:
иначе операционная система справедливо сочтёт окно не отвечающим.

Win32 может передать только изменённую область Canvas или вовсе пропустить
передачу пикселей, если кадр не менялся. Продолжайте вызывать `present()`:
он по-прежнему обслуживает события и восстанавливает кадр по запросу
перерисовки окна. `clear()` помечает весь кадр изменённым.

## Ввод с клавиатуры и мыши

`Window` на Win32 собирает ввод вместе с обработкой сообщений окна. Отдельная
команда опроса не нужна: `is_open()` принимает сообщения перед кадром,
`present()` обслуживает окно после рисования. `window.input` возвращает
копируемый снимок для текущего кадра. Для него используется обычное объявление
значения с `new`:

```skadi
while window.is_open() {
    new Input controls = window.input
    new ButtonState forward = controls.key(Key.W)
    new MouseInput mouse = controls.mouse
    new ButtonState click = mouse.button(MouseButton.Left)

    if forward.down {
        player.y = player.y - 4.0
    }
    if click.pressed {
        player = mouse.position
    }

    frame.clear(Color.black)
    frame.fill_circle(player, 12.0, Color.terminal_cyan)
    window.present(edit frame)
}
```

| Тип | Роль |
|---|---|
| `Window` | Владеет окном и его живым состоянием ввода; не копируется |
| `Input` | Копируемый снимок ввода данного окна за кадр |
| `Key` | Именованные клавиши: `A`–`Z`, `Digit0`–`Digit9`, `F1`–`F12`, `Space`, `Escape`, `Enter`, `Tab`, `Backspace`, стрелки, `Shift`, `Control`, `Alt` |
| `ButtonState` | `down` сейчас, `pressed` и `released` с прошлого кадра |
| `MouseInput` | `position`, `delta` в координатах окна, `wheel` в шагах прокрутки, `button(...)` |
| `MouseButton` | `Left`, `Middle`, `Right` |

`Key` и `MouseButton` — типы Canvas API, а не ключевые слова или новые формы
синтаксиса Skadi. В текущей реализации компилятор знает их именованные
значения; `Key.W` обозначает клавишу, а не текстовый символ: текстовый ввод
имеет другую семантику. `pressed` и `released` могут одновременно быть `true`, если кнопку
успели нажать и отпустить между кадрами; `down` тогда будет `false`. Снимок
сохраняется до следующего `present()`, а новые переходы публикуются при первом
`is_open()` или чтении `window.input` в следующем кадре. Повторное чтение внутри
кадра не сбрасывает признаки. Первое движение мыши задаёт позицию без скачка
`delta`; потеря фокуса отпускает удерживаемые клавиши и кнопки.

`Input` относится к конкретному `Window`, не является глобальным состоянием и
не связан со стандартной функцией `input()` для чтения текста из консоли.
Полный пример: `examples/canvas-input/` (`skadi check`, `build`, `run`).

После условного `window.close()` вызов `present()` требует обработчик.
Этот же обработчик может принять ошибку Win32 при передаче кадра.
При такой ошибке Canvas сохраняет область изменений для следующего `present()`.

```skadi
window.present(edit frame) on error {
    pass
}
```

Закрытое окно остаётся безопасным sentinel-handle до автоматического cleanup;
handler не обращается к уже освобождённому Win32 handle.

## Что пока не входит

- упорядоченный поток событий и текстовый ввод с учётом раскладки;
- touchscreen и gamepad;
- непрерывный application loop и frame timing;
- загрузка шрифтов и сложное формирование текста;
- декодеры форматов изображений (PNG и другие);
- transforms, clipping regions и `Matrix2D`;
- resize и масштабирование с сохранением логического размера;
- Linux/macOS/embedded display backends;
- GPU API, scene graph, retained UI и layout engine.

Технические решения и дальнейшие ограничения зафиксированы во
[внутреннем Canvas v0 contract](../internal/visual-core-mvp.md).
