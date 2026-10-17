# Text and UTF-8 Bytes

Use this page to pass text as bytes or validate byte data. For scalar operations,
start with [Text](text-path.en.md) and [Symbol](symbols.en.md).
This describes the current Unicode CLI.

## Obtain an independent byte array

```skadi
new Text text = "Я"
new u8 List bytes = text_bytes(text)
output(len(text), "|", len(bytes))
output(bytes[0], "|", bytes[1])
bytes[0] = 65
output(text)
```

Output:

```text
1|2
208|175
Я
```

`text_bytes` returns an independent mutable `u8 List`. It adds no C terminator.
NUL inside Text remains ordinary data. Changing the array does not change Text.

## Validate UTF-8 and create Text

```skadi
new u8 List bytes = [208, 175]
new Text restored = text_from_utf8(bytes) on error { return 1 }
output(restored)
bytes[0] = 65
restored = text_from_utf8(bytes) on error {
    output("invalid UTF-8")
}
output(restored)
```

Output is `Я`, `invalid UTF-8`, `Я`. The second array, `[65, 175]`, is invalid
UTF-8, so assignment does not commit. Text does not keep a mutable alias into
the input array.

Validation is strict: invalid bytes are not replaced with U+FFFD or converted
into a successful empty Text. `text_from_utf8` requires `on error`. A new
declaration needs a terminating handler; assignment preserves its old value.
See [error handling](error-handling.en.md).

## Encoding and ordinary operations are different boundaries

- `text_bytes` explicitly encodes Text into an independent List.
- `text_from_utf8` performs checked decoding into Text.
- `len(text)` counts scalars; `byte_len(text)` counts UTF-8 bytes.
- `replace`, `slice`, `find`, and `contains` operate on Text and scalar positions;
  you do not need a byte array for them.
- Ordinary value-producing operations without a direct handler use the active
  region's allocation rules; see [Memory](memory.en.md).

Do not use this as an implicit Path conversion: an OS path may contain non-UTF-8
bytes. See [Path](paths.en.md). Use the declared [Buffer ABI](c-abi.en.md) for C
calls rather than assuming Text's internal representation.
