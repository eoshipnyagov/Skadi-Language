# Canvas and Visual Core

Status: **experimental Canvas v0** in the `v1.2` line.

Canvas v0 is a small immediate-mode 2D layer:

```text
Canvas draws into a software framebuffer; a platform Window presents the frame.
```

It is not a UI framework or a game engine. The current slice validates the
syntax, resource model, basic rasterizer, and separation between portable
drawing code and the platform backend.

## Quick example

```skadi
Canvas frame = canvas(320, 200)
Window window = windows.open("Skadi Canvas", 320, 200)

new Color background = color_hex("#1d1f21", 255)
new Rect panel = rect(24.0, 24.0, 272.0, 152.0)
new Vec2 center = {x = 160.0, y = 100.0}

frame.clear(background)
frame.fill_rect(panel, Color.terminal_blue)
frame.circle(center, 48.0, Color.terminal_bright_yellow)
frame.fill_circle(center, 12.0, color(213, 78, 83, 192))

while window.is_open() {
    window.present(edit frame)
    sleep(16ms)
}
```

`Canvas` and `Window` are resources. They cannot be copied or passed as ordinary
value parameters. Use `edit Canvas` for mutable function access and `view Canvas`
for read-only access. Explicit ownership transfer is supported:
`Canvas next = move frame`, a `move Canvas` parameter called with
`consume(move frame)`, and `return move frame` from a function with
`returns Canvas`. The old name becomes unavailable after transfer.
See [resource ownership](ownership.md).

## Current implementation

As of 2026-10-14, software drawing, bitmap text/measure_text and Window/Input
use the default Unicode CLI. They are executable core features, not future APIs.

| Platform | Software Canvas and text | Window and live input |
|---|---|---|
| Windows | Implemented | Win32 presenter implemented |
| Linux/POSIX | Implemented, headless | Presenter not implemented yet |
| macOS | Shared host rasterizer; separate native validation still required | Presenter not implemented yet |
| Embedded | Shared C code does not establish display support | No device display contract yet |

Basic Linux/macOS presenters are the next platform extension. They should retain
the source API and software framebuffer, not turn Canvas into a GPU API.
Headless compilation does not establish working windows or input delivery;
real GUI acceptance and dependency installation must be tested separately.

## Types and constructors

| Form | Result | Purpose |
|---|---|---|
| `color(r, g, b, a)` | `Color` | RGBA components in `0..255` |
| `color_hex("#rrggbb", a)` | `Color` | Six hex digits and alpha in `0..255` |
| `rect(x, y, width, height)` | `Rect` | A rectangle with `Float` coordinates |
| `canvas(width, height)` | `Canvas` | A software RGBA framebuffer |
| `windows.open(title, width, height)` | `Window` | A Win32 presentation window |

`Color` and `Rect` are copyable values. `Canvas` owns its pixel buffer and
`Window` owns the platform window. Both resources are released deterministically.

## Drawing

| Canvas method | Action |
|---|---|
| `clear(color)` | Fill the entire frame |
| `pixel(position, color)` | Draw a pixel |
| `line(from, to, color)` | Draw a line |
| `rect(area, color)` | Draw a rectangle outline |
| `fill_rect(area, color)` | Fill a rectangle |
| `circle(center, radius, color)` | Draw a circle outline |
| `fill_circle(center, radius, color)` | Fill a circle |
| `text(position, text, color[, scale])` | Draw text with the built-in bitmap font |
| `measure_text(text[, scale])` | Return the text layout size as `Vec2` |
| `checksum()` | Return a framebuffer checksum as `Int` |

The checksum is deterministic for the same frame and `[numeric] int` setting.
It fits the configured non-negative `Int` range, so storing it in `Int`,
returning it from a function, or passing it through `Task(Int)` preserves the
value. Changing the integer width may change the number. This is a frame-test
tool, not a cryptographic hash or a portable checksum storage format.

Drawing uses source-over alpha blending. Coordinates are rounded
deterministically and out-of-bounds pixels are clipped safely. A negative radius
is a runtime error; a rectangle with a non-positive size draws nothing.

Raster coordinates, rectangle endpoints, and radii must be finite and within
`-2147483647..2147483647` before rounding. Invalid values terminate with
`SC-RT-330`, rather than overflowing or performing an invalid conversion.
Halfway values round away from zero. Each outline blends a covered pixel once,
including corners and a zero-radius circle. Shapes skip invisible sections
before traversal; work is bounded by the Canvas size rather than huge shape
extents.

## Text rendering

Status as of 2026-10-11: the first experimental bitmap text slice is implemented.

```skadi
Canvas frame = canvas(320, 80)
frame.clear(Color.black)
frame.text({x = 8.0, y = 8.0}, "Привет, Skadi!", Color.white, 2)
new Vec2 size = frame.measure_text("Привет, Skadi!", 2)
output(size.x, " x ", size.y)
```

The built-in monospaced font uses 5x7 glyphs in a 6x8 pixel cell. It includes
printable ASCII and Russian Cyrillic with `Ё/ё`. `position` is the top-left
corner of the first cell. Integer `scale` is in `1..268435455` and defaults to 1;
scaling preserves sharp pixels without smoothing. Invalid coordinates, scale,
size overflow, or UTF-8 terminate with `SC-RT-330`.

`measure_text` returns pixel dimensions: `Vec2.x` is width and `Vec2.y` is height.
These are cell dimensions with spacing, including the spacing after the final
glyph, rather than the bounds of painted pixels. Measurement does not draw and
accepts `view Canvas`; drawing requires mutable Canvas/`edit Canvas`.

- Empty text measures 0x0.
- LF, CR, and CRLF start a new line; CRLF is one line break.
  A trailing break adds an empty line one cell high.
- Tab advances to the next four-cell stop relative to the start of the line.
- Unsupported Unicode scalar values occupy one cell with a replacement glyph.
  This includes U+0000, other control characters, and combining marks.
  Normalization, grapheme layout, bidi, and shaping are not performed.

The rasterizer walks UTF-8 scalar values through the shared Text/Symbol decoder
using an explicit length. Drawing and measurement work without a window and
allocate no memory inside the operation; producing or copying an input Text may
allocate. Existing Canvas alpha blending and clipping apply.

The CLI uses the new Unicode Text carrier. Canvas reads its explicit length and
preserves U+0000 in literals, bindings, fields, and temporaries. The adapter for
the older C lowering remains available for existing compiler tests; if a legacy
Text producer has already truncated data at NUL, that adapter cannot recover it.
This extension does not change Text indexing or slicing.

Window example: `examples/canvas-text/`. Technical details are in the
[Canvas contract](../internal/visual-core-mvp.md).
Keyboard text input remains a separate extension.
Window/Input snapshots use the default Unicode backend, including keyboard/mouse
queries and value-safe List/Task/Channel payloads. The window presenter is
Windows-only; POSIX supports compile/headless Canvas, not a GUI presenter.

## Colors

Short aliases such as `Color.red`, `Color.green`, and `Color.blue` use soft,
UI-friendly shades instead of pure RGB extremes.

The full 16-color palette is exposed as:

| Base | Bright |
|---|---|
| `Color.terminal_black` | `Color.terminal_bright_black` |
| `Color.terminal_red` | `Color.terminal_bright_red` |
| `Color.terminal_green` | `Color.terminal_bright_green` |
| `Color.terminal_yellow` | `Color.terminal_bright_yellow` |
| `Color.terminal_blue` | `Color.terminal_bright_blue` |
| `Color.terminal_magenta` | `Color.terminal_bright_magenta` |
| `Color.terminal_cyan` | `Color.terminal_bright_cyan` |
| `Color.terminal_white` | `Color.terminal_bright_white` |

`Color.transparent` is also available.

## Window backend

```skadi
while window.is_open() {
    window.present(edit frame)
    sleep(16ms)
}
```

In Canvas v0, `windows.open` is implemented only for Win32. Headless Canvas,
drawing, and `checksum()` remain platform-independent. Window and Canvas
dimensions must match when calling `present`.

`present()` and `is_open()` pump the Win32 message queue. Long-running work must
not block the presentation loop, otherwise the operating system will correctly
mark the window as unresponsive.

Win32 can submit only the changed Canvas area or skip pixel transfer when the
frame is unchanged. Keep calling `present()`: it still processes events and
restores the frame when the window needs repainting. `clear()` marks the entire
frame as changed.

## Keyboard and mouse input

On Win32, `Window` collects input while pumping window messages. No explicit
polling call is needed: `is_open()` processes messages before a frame, and
`present()` services the window after drawing. `window.input` returns a copyable
snapshot for that frame:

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

| Type | Role |
|---|---|
| `Window` | Owns the window and live input state; not copyable |
| `Input` | Copyable per-window, per-frame input snapshot |
| `Key` | Named keys: `A`–`Z`, `Digit0`–`Digit9`, `F1`–`F12`, `Space`, `Escape`, `Enter`, `Tab`, `Backspace`, arrows, `Shift`, `Control`, `Alt` |
| `ButtonState` | `down` now; `pressed` and `released` since the previous frame |
| `MouseInput` | `position`, `delta` in window coordinates, `wheel` in scroll steps, and `button(...)` |
| `MouseButton` | `Left`, `Middle`, `Right` |

Both `pressed` and `released` can be true when a button is pressed and released
between frames; `down` is then false. The current snapshot remains stable until
the next `present()`. The first `is_open()` or `window.input` read in the next
frame publishes accumulated transitions. Re-reading within a frame does not
clear them. First mouse movement sets the position without a delta jump; losing
window focus releases held keys and buttons.

`Key` and `MouseButton` are Canvas API types, not keywords or new Skadi syntax.
The compiler recognizes their named values in the current implementation.
`Key.W` names a key, not a text character. `Input` belongs to one `Window` and
is unrelated to the console-reading `input()` builtin. The full runnable project
is `examples/canvas-input/` (`skadi check`, `build`, `run`).

After a conditional `window.close()`, `present()` requires a handler:

```skadi
window.present(edit frame) on error {
    pass
}
```

A closed window remains a safe sentinel handle until automatic cleanup; the
handler never accesses a released Win32 handle.

## Not included yet

- ordered events and layout-aware text input;
- touchscreen and gamepad input;
- a continuous application loop and frame timing;
- font loading and complex text shaping;
- images and codecs;
- transforms, clipping regions, and `Matrix2D`;
- resize and logical-size scaling;
- Linux, macOS, and embedded display backends;
- GPU APIs, scene graphs, retained UI, and layout engines.
