# Canvas bitmap text

This example displays all 161 built-in glyphs at 3x scale: all 95 printable
ASCII characters (U+0020..U+007E), including space, and all 66 Russian Cyrillic
letters, including `Ё/ё`. The empty outlined cell marks the space character.
A separate baseline comparison shows lowercase `р`, `у`, `ф`, `p`, `y`, and `q`
beside other letters.

```sh
cd examples/canvas-text
skadi check
skadi build
skadi run
```

The window presenter requires Windows. Text drawing and measurement also work
on a headless Canvas without a Window. Close the window to exit.

From the repository root, a portable headless example prints `24.000000 x
16.000000` and a framebuffer checksum:

```sh
skadi quick-run examples/canvas-text/headless.skd
```

`text(position, text, color, scale)` accepts a top-left position; scale defaults
to 1. `measure_text(text, scale)` returns a `Vec2` with the layout width in `x`
and height in `y`, including the cell spacing. Tabs advance to the next four-cell
stop. CR, LF, and CRLF start a new line; a trailing line break adds an empty line.
Empty text measures 0x0. Unsupported scalars, including NUL and combining marks,
use a replacement box and occupy one cell. There is no shaping or normalization.

The rasterizer reads UTF-8 scalars using an explicit byte span and shares the
Text/Symbol decoder. The CLI uses the new Unicode Text carrier; Canvas preserves
embedded NUL in literals, bindings, fields, and temporaries. The older compiler
backend retains a compatibility adapter; a legacy Text producer that already
truncated data cannot be repaired by the renderer. This example does not change
Text indexing or slicing. Window/Input snapshots also use the default Unicode
backend; POSIX supports compile/headless drawing, not a GUI presenter.
