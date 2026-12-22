# Skadi Language Quick Reference

`operation() on error failure { ... }` binds immutable ErrorInfo inside its
handler. `failure.reason` is ErrorReason; `failure.matches(ErrorCode.X)` checks
a user error, and `output(failure)` prints details without a temporary Text.
The binding is optional; see [error handling](error-handling.en.md).

Programs use either ordered top-level script statements without main, or an
automatically invoked main without top-level executable statements or variables.
Explicit main calls are forbidden; see [entrypoints](functions-errors.en.md#entrypoint).
`output` also prints [nested Lists](lists.en.md#readable-output) without a List
copy or temporary Text. `to_text(List)` remains unsupported.

This is the compact inventory of the current public language surface.

Implemented core forms use the default Unicode CLI backend. Numeric/unit/vector
Lists and value-safe Task/Channel boundaries are supported. Future APIs and
platform restrictions are listed separately; see the [rollout](unicode-rollout.en.md).

- **Stable**: the `v1.1` base;
- **Experimental**: executable `v1.3` MVP with an unfrozen API;
- **Compatibility**: accepted for old source, not recommended;
- **Reserved**: held for a separate contract but not part of the compilable surface;
- **Future**: design only.

## Declarations and types

| Form | Example | Status |
|---|---|---:|
| Comments | `// line`, `/* block */` | Stable |
| Inferred declaration | `new count = 10` | Stable for scalar values |
| Typed declaration | `new Int count = 10` | Stable |
| List declaration | `new Int List ids = [1, 2]` | Stable |
| Assignment | `count = count + 1` | Stable |
| Compound assignment | `count += 1` | Compatibility; formatter expands it |
| List element assignment | `items[index] = value` | Stable; integer index; out of bounds: `SC-RT-351`; no growth |
| Increment/decrement | `count++`, `count--` | Stable statements |
| Constant binding | `constant Int n = 1` | Stable |
| `;` and `:` | Punctuation tokens | Reserved outside legacy C-style `for` |

| Family | Types/literals | Status |
|---|---|---:|
| Integer | `Int`, `i8..i64`, `u8..u64`; `0b`, `0o`, `0x`, `_` | Stable |
| Floating point | `Float`/`f32` (32-bit), explicit double-precision `f64`, `0.5` | Stable |
| Boolean/character | `Bool`, `Char`, `true`, `'a'` | Stable |
| Unicode scalar | `Symbol`, typed literal `"🙂"`; [Symbol/Char](symbols.en.md) | Unicode CLI |
| Text/path | `Text`, `Path`, `"hello"` | Stable |
| Collections/data | `Element List`, `struct Name` | Stable |
| Time | `Time`, `Duration`, `1ns`, `10us`, `5ms`, `2s`, `3min`, `1h` | Experimental |
| Memory size | `ByteSize`, `64b`, `4kb`, `8mb`, `1gb`, `1tb` | Experimental |
| Angle | `Angle`, `90deg`, `0.25rad` | Experimental |
| Vector | `Vec2`, `Vec3`, `Vec4` | Experimental |
| Runtime capabilities | `Memory`, `Task(T)`, `Channel(T)` | Experimental |
| File resource | `File`, `FileMode.Read/Write/Append/ReadWrite` | Experimental; linear owner with scope cleanup |

`bool` and `char` are compatibility aliases. `Char` is ASCII-only.

List and struct literals may span several lines: a line break inside `[...]` or
`{...}` is layout. The formatter keeps short literals on one line and splits
literals longer than 120 columns into one item per line.

## Expressions and control flow

| Category | Forms |
|---|---|
| Arithmetic | `+ - * / ^ div mod`; integers are checked (`SC-RT-350`), floats retain IEEE behavior |
| Comparison | `== != < > <= >=` |
| Logic | `and or xor not`; compatible `&& \|\| !`; single `&`/`\|` are lexer-only |
| Access | `value.field`, `my.field`, `items[index]` |
| Calls | `function(args)`, `value.method(args)` |
| Branching | `if/else if/else`, `when/is/else`; nominal cases allow `is Ready` |
| Loops | `iterate items as item`, `for item in items`, `while`, `loop` |
| Loop control | `break`, `continue`, `pass` |

C-style `for (init; condition; update)` is parse/format compatibility only and
is rejected by semantic analysis.

## Functions, data, modules, and errors

| Form | Example | Status |
|---|---|---:|
| Function | `fn add(Int a, Int b) returns Int { ... }` | Stable |
| Danger function | `danger fn load(Path path) returns Text { ... }` | Stable |
| External C function | `external fn c_add(i32 a, i32 b) returns i32` | Experimental; bodyless scalar/buffer ABI |
| External danger C function | `external danger fn c_read(i32 port) returns i32` | Experimental; C `int` status plus `out`, requires `on error` |
| C-compatible value struct | `external struct Reading { i32 value }` | Experimental; fixed scalar fields, ordinary C layout, by value |
| Opaque C resource | `external resource Sensor` | Experimental; one owner, `view`/`edit`, consumed with `move` |
| Read-only C buffer | `external fn sum(view Buffer(u8) data) returns u32` | Experimental; `const T *` plus `size_t` |
| Mutable C buffer | `external danger fn fill(edit Buffer(u8) data)` | Experimental; `T *` plus `size_t` |
| Local symbol | `local fn/struct` | Stable |
| Local numeric label | `local label Code { Ok = 0 }` | Stable |
| Local symbolic tag | `local tag Status { Ready Busy }` | Stable |
| Return | `return value`, `return` | Stable |
| Error return | `return error Missing` | Stable in `danger fn`; a variant with value `0` (`Ok`) is rejected |
| Error label | `label ErrorCode { Ok = 0 Missing = 1 }` | Stable |
| Recovery | `value = danger_call() on error { ... }` | Stable |
| Fallible declaration | `new Type value = create() on error { return ... }` | Experimental; handler must terminate (`return`/`return error`, or `break`/`continue` in a loop), binding exists only on success |
| Read-only borrow | `fn inspect(view Canvas frame)`, `inspect(view frame)` | Experimental |
| Mutable borrow | `fn paint(edit Canvas frame)`, `paint(edit frame)` | Experimental |
| Ownership transfer | `fn consume(move Canvas frame)`, `consume(move frame)` | Experimental |
| Ownership return | `return move frame` | Experimental |
| Struct | `struct Point { Float x Float y }` | Stable |
| General `label` | `label ExitCode { Success = 0 Failed = 1 }` | Stable numeric nominal type |
| General `tag` | `tag Status { Ready Busy }` | Stable symbolic nominal type |
| Hidden field/self | `hide Int secret`, `my.secret` | Stable |
| Struct literal | `{x = 1.0, y = 2.0}`, `{x, y}` | Stable |
| Call-result field | `controls.key(Key.Escape).pressed`, `make().x` | Experimental; read-only value fields, owning fields require a named value |
| Relative import | `import "./math.skd"` | Stable |
| Qualification | `math.add()`, `math.Point`, `math.Error` | Stable |
| Aliased path import | `import "./x.skd" as x` | Stable; alias is file-local |
| Local package import | `import "package/path/x.skd"` | Experimental; package is declared in `[dependencies]` |

The first `ErrorCode` variant must be `Ok`.

`view` passes a reference without permission to mutate through that parameter.
`edit` grants exclusive mutable access. Both borrows end with the synchronous
call and cannot cross a `run` boundary.

## Text, List, filesystem, and I/O

The Unicode CLI supports qualified field places: `data.items[i] = value`,
`view/edit data.field`, checked field assignment and nested receiver methods.
Readonly, hidden-field and Memory lifetime checks apply to the root owner.

| Builtin | Signature | Result |
|---|---|---|
| `len` | `Text\|List` | `Int` |
| `byte_len` | `Text\|Path` | `Int`, UTF-8/OS byte length |
| `split` | `Text, Text` | `Text List`; requires `on error`, preserves empty fields |
| `join` | `Text List, Text` | `Text`; separators only between elements, empty separator allowed |
| `replace` | `Text, Text, Text` | `Text`; all nonoverlapping matches, empty needle inserts at scalar boundaries |
| `text_bytes` | `Text` | Independent u8 List, without a C terminator |
| `text_from_utf8` | `u8 List` | Validated independent Text, requires `on error` |
| `symbol_text` | `Symbol` | `Text` containing one Unicode scalar |
| `symbol_code` | `Symbol` | `u32`, without allocation |
| `symbol_from_text` | `Text` | `Symbol`; exactly one scalar, requires `on error` |
| `symbol_from_code` | integer | `Symbol`; checked range/surrogates, requires `on error` |
| `contains` | `Text, Text` | `Bool` |
| `find` | `Text, Text` | `Int` |
| `slice` | `Text, Int, Int` | `Text` |
| `concat` | `Text, Text` | `Text` |
| `args` | none | `Text List`; Unicode CLI requires `on error` |
| `output` | one or more printable values, including nested Lists | `Int`; no implicit separators, one newline |
| `input` | `Text` | `Text`; Unicode CLI requires `on error` |
| `read` | `Text\|Path` | `Text`; Unicode CLI requires `on error` |
| `write` | `Text\|Path, Text` | no value; mandatory `on error` |
| `fs.open` | `Text\|Path, FileMode` | `File`; typed declaration plus `on error` |
| `fs.list` | `Text\|Path` | `Path List`; Unicode CLI requires `on error` |
| `fs.working_directory` | none | `Path`; Unicode CLI requires `on error` |
| `fs.executable_directory` | none | `Path`; Unicode CLI requires `on error` |
| `fs.join` | `Text\|Path, Text\|Path` | `Path`; lexical path composition |
| `fs.is_dir` | `Text\|Path` | `Bool` |
| `file.read_all` | none | `Text`; `on error`, owner/edit |
| `file.write` | `Text` | no value; `on error`, owner/edit |
| `file.close` | none | no value; `on error`, owner only |

List operations are `items.push(value)` and
`value = items.pop() on error { ... }`.

The current CLI uses the partial Unicode backend, not the legacy reference
backend. Text length and slice bounds count Unicode scalar values; indexing
and iteration produce Symbol, while byte_len reads stored byte metadata.
Find returns the first scalar position or -1; contains checks the same exact
substring, including NUL. Search uses constant scratch space without allocation.
Split returns owned Text List fields, including empty fields; empty separators,
allocation failure, and List profile limits require an on error handler.
Join produces independent Text, permits empty separators and does not require
a direct `on error`. SymbolFromText/Code are checked; SymbolText/Code are ordinary
explicit conversions. See the [Unicode rollout status](unicode-rollout.en.md).
The Text APIs listed here are implemented by the default Unicode backend.
Index bounds errors are SC-RT-355, never a NUL
sentinel. See the [current rollout status](../docs/SKADI_UNICODE_ROLLOUT_RU.md).

## Math

Counted iteration with `range`: `iterate range(stop) as i { ... }`, also
range(start, stop) and range(start, stop, step). No List allocation; start included,
stop excluded, step nonzero. See [Control flow](control-flow.en.md).

To_text(value) produces owning Text for numeric/Bool/Symbol/Text, Angle,
Duration, ByteSize and Vec2/3/4. Output supports these applied types without
temporary Text. See [Math](math.en.md) for compact units and rounding rules.

Constants: `PI`, `TAU`, `E`, `EPSILON`.

| Builtins | Result |
|---|---|
| `abs`, `min`, `max`, `clamp` | Integer-preserving when all inputs are integers |
| `floor`, `ceil`, `round`, `sqrt`, `root` | `Float` |
| `sign` | Integer-preserving for `Int`, otherwise `Float` |
| `trunc`, `fract` | `Float` |
| `lerp`, `inverse_lerp`, `remap`, `smoothstep` | `Float` |
| `sin`, `cos`, `tan` | `Float`; require `Angle` |
| `asin`, `acos`, `atan`, `atan2`, `deg_to_rad` | `Angle` |
| `normalize_angle` | `Angle` in `[-PI, PI)` |
| `is_nan`, `is_finite`, `is_infinite` | `Bool` |
| `rad_to_deg`, `as_radians` | `Float` |
| `dot`, `length`, `length_sq`, `distance`, `distance_sq` | `Float` |
| `normalize` | Same vector type |
| `cross` | `Vec3` |

## Bit operations

`bit_and`, `bit_or`, `bit_xor`, `bit_not`, `bit_shift_left`,
`bit_shift_right`, `bit_is_set`, `bit_set`, `bit_clear`, `bit_toggle`, and
`bit_write` accept only `i8..i64` and `u8..u64`. Binary operands have the same
type; a fitting literal adopts the typed operand's type. `Int` is rejected,
right shift is logical, and indexes are checked. See
[platform Int and bit operations](bits.en.md).

`wrapping_add`, `wrapping_sub`, `wrapping_mul`, and `wrapping_neg` provide
explicit modulo arithmetic for fixed-width integers only. Ordinary integer
operators are checked, and unary `-` is rejected for unsigned values.

| Conversion | Contract | Status |
|---|---|---:|
| `as_i8`, `as_i16`, `as_i32`, `as_i64` | Checked numeric conversion with `on error`; a float must be finite and integral | Experimental |
| `as_u8`, `as_u16`, `as_u32`, `as_u64` | Checked numeric conversion with `on error`, without truncation or modulo conversion | Experimental |
| `as_int` | Checked conversion into the target `Int` with `on error`; a float must be finite and integral, fixed-width integer sources are range-checked against the `Int` width | Experimental |
| `as_f32` | Checked finite numeric narrowing through declaration/assignment with `on error` | Experimental |
| `as_f64` | Safe numeric widening to `f64` | Experimental |

A fractional value into `Int` is always explicit: `as_int(floor(...))`,
`as_int(trunc(...))`, or `as_int(round(...))`; there is no separate truncating
conversion.

## Systems surface

Applied helpers: `lerp(VecN, VecN, numeric)` preserves the vector dimension;
`rotate(Vec2, Angle)` rotates in the x/y plane; `as_degrees(Angle)` returns Float.
`angle_delta(from, to)` and `lerp_angle(from, to, t)` use shortest turns and
normalize to [-180deg, 180deg), with -180deg for a half-turn. T is not clamped.
`duration_from_seconds(numeric)` is a checked Duration declaration/assignment
requiring on error; fractional nanoseconds round halfway away from zero.

| Form | Meaning | Status |
|---|---|---:|
| `now`, `elapsed`, `sleep`, `delay` | Monotonic time and blocking delay | Experimental |
| `as_nanoseconds`, `as_bytes` | Exact underlying `i64` magnitude | Experimental |
| `Memory m = memory(4kb)` | Fixed-capacity region | Experimental |
| `memory(4kb, allow grow)` | Segmented growing region | Experimental |
| `memory.child(1kb)` | Fixed child of the active parent region | Experimental |
| `memory.static(4kb)` | Root-only static buffer | Experimental |
| `place in m { ... } on error { ... }` | Region placement/recovery | Experimental |
| `m.reset()` | Clear a region | Experimental |
| `Task t = run worker()` | Spawn a native task | Experimental |
| `value = wait t` | Join and retrieve result | Experimental |
| `value = wait t for 250ms on error { ... }` | Timed wait; success consumes the handle, timeout preserves it in the handler | Experimental |
| `stop t`, `stopping` | Cooperative stop | Experimental |
| `Channel(Int) q = channel(8)` | Bounded channel | Experimental |
| `q.send(value)`, `q.receive()` | Blocking message passing | Experimental |
| `q.send(value) on error { ... }` | Handle close or task cancellation | Experimental |
| `value = q.receive() on error { ... }` | Handle drain or cancellation | Experimental |
| `q.try_send(value)` | Non-blocking send attempt returning `Bool` | Experimental |
| `q.close()` | Owner closes the stream; queued values remain readable | Experimental |
| `q.send_for(value, 250ms) on error { ... }` | Blocking send with a deadline | Experimental |
| `value = q.receive_for(250ms) on error { ... }` | Blocking receive with a deadline | Experimental |
| `timed_out` | Timed Channel/Task handler reason; contextual identifier | Experimental |

## Canvas (experimental)

| Form | Meaning |
|---|---|
| `color(r, g, b, a)`, `color_hex("#rrggbb", a)` | RGBA value and hex spelling |
| `Color.r`, `Color.g`, `Color.b`, `Color.a` | Channels `0..255` as `Int`; assignment validates the range (`SC-RT-330`) |
| `rect(x, y, width, height)` | Rect value |
| `canvas(width, height)` | Owning software framebuffer |
| `canvas.clear(color)`, `canvas.pixel(position, color)` | Clear or draw a pixel |
| `canvas.line(from, to, color)` | Line |
| `canvas.rect(area, color)`, `canvas.fill_rect(area, color)` | Outline or filled rectangle |
| `canvas.circle(center, radius, color)`, `canvas.fill_circle(center, radius, color)` | Outline or filled circle |
| `canvas.text(position, text, color[, scale])` | Bitmap text: ASCII/Russian Cyrillic; scalar fallback |
| `canvas.measure_text(text[, scale])` | Text block dimensions as Vec2, without drawing |
| `images.load_png(path)` | Load PNG; dimensions come from the file, the result is an RGBA8 `Image`; errors use `on error` |
| `windows.open(title, width, height)` | Owning Win32 window; other presenters are not implemented yet |
| `window.present(edit canvas)` | Present the framebuffer |
| `window.is_open()`, `window.close()` | Window lifecycle |

`canvas.checksum()` returns a deterministic frame checksum as `Int`, bounded
by the configured integer width. See the [Canvas guide](canvas.en.md) for
drawing methods and checksum limitations.

### Window Input (Win32)

| Form | Meaning |
|---|---|
| `new Input controls = window.input` | Per-frame, per-window input snapshot |
| `controls.key(Key.W)` | `ButtonState` with `down`, `pressed`, `released` |
| `controls.mouse` | Mouse position, movement delta, and wheel delta |
| `mouse.button(MouseButton.Left)` | Mouse button state |

See the [Canvas guide](canvas.en.md) for the full key set and frame contract.

Standalone `on error { ... }`, channel
`select`, `try_receive`, async/await, Matrix2D, ordered Canvas events,
text input, and non-Windows window presenters are not implemented.

See the [topic reference](language-quick-reference.en.md) and
[syntax status](syntax-status.en.md).

Detailed rules: [argument passing](argument-passing.en.md),
[data access](data-access.en.md), [Symbol](symbols.en.md), [UTF-8 bytes](text-path.en.md),
[Path](paths.en.md), [Task/Channel values](concurrency-payloads.en.md).
