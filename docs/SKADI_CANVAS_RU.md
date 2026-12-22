# Canvas в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>Canvas</code><code>Window</code>
  </div>
  <p class="skadi-hero__lead">Небольшой immediate-mode 2D-слой: Canvas рисует в программный framebuffer, Window показывает кадр.</p>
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
    <tr><td><code>Canvas</code></td><td>программный RGBA framebuffer (ресурс)</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td><code>Window</code></td><td>окно Win32/SDL3 (ресурс)</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td>Рисование</td><td><code>clear</code>, <code>pixel</code>, <code>line</code>, <code>rect</code>, <code>circle</code>, <code>text</code>…</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td>Ввод</td><td><code>window.input</code>, <code>Key</code>/<code>MouseButton</code></td><td><span class="skadi-pill">Experimental</span></td></tr>
  </tbody>
</table>

## Зачем Canvas {#why}

Это не UI framework и не игровой движок. Слой нужен, чтобы проверить синтаксис,
модель ресурсов, базовый rasterizer и отделение платформенного backend от кода
рисования.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong>Ресурсы детерминированно освобождаются.</strong> Canvas/Window нельзя копировать; доступ через <code>view</code>/<code>edit</code>, передача — <code>move</code>.</li>
    <li><strong>Headless рисование.</strong> <code>checksum()</code> работает без окна — для тестов и проверки кадров.</li>
  </ul>
</div>

## Быстрый пример {#quick}

```skadi
Canvas frame = canvas(320, 200)
Window canvas_window = window.open("Skadi Canvas", 320, 200) on error { return 1 }

new Color background = color_hex("#1d1f21", 255)
new Rect panel = rect(24.0, 24.0, 272.0, 152.0)
new Vec2 center = {x = 160.0, y = 100.0}

frame.clear(background)
frame.fill_rect(panel, Color.terminal_blue)
frame.circle(center, 48.0, Color.terminal_bright_yellow)

while canvas_window.is_open() {
    canvas_window.show(edit frame)
    sleep(16ms)
}
```

## Типы и конструкторы {#types}

| Форма | Результат | Назначение |
|---|---|---|
| `color(r, g, b, a)` | `Color` | RGBA `0..255` |
| `color_hex("#rrggbb", a)` | `Color` | hex + alpha |
| `rect(x, y, w, h)` | `Rect` | прямоугольник |
| `canvas(width, height)` | `Canvas` | framebuffer |
| `window.open(title, w, h)` | `Window` | окно |

`Color` и `Rect` — копируемые значения; `Canvas`/`Window` — ресурсы.

## Рисование {#draw}

| Метод | Действие |
|---|---|
| `clear(color)` | заполнить кадр |
| `pixel(position, color)` | пиксель |
| `line(from, to, color)` | линия |
| `rect(area, color)` | рамка |
| `fill_rect(area, color)` | заливка прямоугольника |
| `circle(center, radius, color)` | окружность |
| `fill_circle(center, radius, color)` | круг |
| `text(position, text, color[, scale])` | растровый текст |
| `measure_text(text[, scale])` | размер блока как `Vec2` |
| `checksum()` | контрольная сумма framebuffer |

Методы используют source-over alpha blending; пиксели за границами отсекаются.
Недопустимые координаты/радиус — `SC-RT-330`.

## Вывод текста {#text}

Встроенный моноширинный шрифт 5×7 в ячейке 6×8, включает ASCII и кириллицу с
`Ё/ё`. `scale` — целый множитель `1..268435455`. `measure_text` возвращает размер
блока; пустой текст — 0×0. Нормализация, grapheme layout и bidi не выполняются.

## Изображения {#images}

```skadi
new Image ship = images.load_png("assets/ship.png") on error {
    return 1
}
Canvas frame = canvas(320, 180)
frame.draw_image(view ship, rect(20.0, 30.0, 76.0, 52.0))
```

`images.load_png(path)` декодирует PNG, включая альфа-канал, и берёт размеры
из заголовка файла. Для низкоуровневого варианта без декодирования остаётся
`images.load_rgba8(path, width, height)`: файл должен содержать ровно
`width × height × 4` байт RGBA без заголовка.

`ImageFilter.Nearest` по умолчанию, `ImageFilter.Linear` — сглаживание.
Изображение читается через `view`; копирование ресурса не допускается.

## Цвета {#colors}

`Color.red/green/blue` — мягкие оттенки; полная 16-цветная палитра `Color.terminal_*`.
Поля `r/g/b/a` — `Int` `0..255`, присваивание проверяет диапазон (`SC-RT-330`).

## Ввод {#input}

```skadi
while window.is_open() {
    new Input controls = window.input
    new ButtonState forward = controls.key(Key.W)
    new MouseInput mouse = controls.mouse

    if forward.down {
        player.y = player.y - 4.0
    }
    window.present(edit frame)
}
```

`Input` — копируемый снимок кадра; `ButtonState` — `down`/`pressed`/`released`;
`MouseInput` — `position`, `delta`, `wheel`, `button(...)`. Полный пример:
`examples/canvas-input/`.

<details class="skadi-spoiler" markdown="1">
<summary>Что пока не входит</summary>

Упорядоченный поток событий, текстовый ввод с раскладкой, touchscreen/gamepad,
загрузка шрифтов, декодеры форматов изображений, transforms/`Matrix2D`, GPU API,
scene graph и layout engine. Технический контракт — [Canvas v0](../internal/visual-core-mvp.md).
</details>
