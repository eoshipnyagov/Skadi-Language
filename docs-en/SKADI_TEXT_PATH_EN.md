# Text: Search, Slices, and Replacement

`Text` holds validated UTF-8. See the separate [Path page](paths.en.md) for OS paths.
Read [language basics](language-basics.en.md) first.

## Create and print

```skadi
new Text name = "Ada"
new Text greeting = concat("Hello, ", name)
output(greeting)
```

`concat` creates a text value. To print several values, pass them directly to
`output` and supply separators explicitly.

## Length, search, and slicing

```skadi
new Text full = "Skadi language"
new Int size = len(full)
new Bool found = contains(full, "language")
new Int at = find(full, "language")
new Text part = slice(full, 0, 5)
output(part) // Skadi
```

| Operation | Result |
|---|---|
| `len(text)` | Unicode scalar count |
| `byte_len(text)` | UTF-8 byte count, including embedded NUL |
| `contains(text, needle)` | Whether a substring exists |
| `find(text, needle)` | First scalar position, or `-1` |
| `slice(text, start, end)` | Text from start up to, excluding, end |
| `text[index]` | One `Symbol`; out of range reports a bounds error |

## UTF-8 and bytes

The current CLI uses validated UTF-8 Text. `len("Пр")` is 2 and `byte_len("Пр")`
is 4. Indexes and slices cannot cut through a character encoding. A character
means a Unicode scalar, not a grapheme cluster: `e` and a combining mark count
separately. NUL is ordinary content, not a Text terminator. Path retains OS bytes;
scalar Text operations do not apply to it. Only internal legacy reference tests
keep the previous byte-oriented model.

## Split, join, and Symbol

```skadi
new Text List parts = split("Я||中🙂", "|") on error { return 1 }
output(join(parts, " / "))
new Symbol mark = symbol_from_code(9733) on error { return 2 }
output(symbol_text(mark), " code=", symbol_code(mark))
mark = symbol_from_text("ab") on error { output("expected one scalar") }
```

Split preserves empty fields and rejects an empty separator. Join inserts its
separator only between elements and allows an empty separator. SymbolFromText
requires exactly one scalar; SymbolFromCode validates the code and excludes
surrogates. A failed assignment preserves the previous Symbol. SymbolCode returns
`u32`; SymbolText creates Text. Variables are not implicitly converted.
Join/SymbolText use normal allocation/Memory boundaries, not a direct `on error`.

## Replace matches

```skadi
output(replace("aaaaa", "aa", "X")) // XXa
output(replace("Я🙂", "", "|")) // |Я|🙂|
```

`replace(text, needle, replacement)` replaces all non-overlapping matches and
returns independent Text without changing the source. An empty needle inserts
between scalars and at both ends. Search is exact, with no implicit case folding
or Unicode normalization; an empty needle matches position 0 in find.
Slice clamps bounds to [0, len]; a reversed interval yields empty Text.

Related boundaries:

- [Symbol and Char](symbols.en.md) — indexing, iteration, and explicit conversions.
- [Text and UTF-8 bytes](text-bytes.en.md) — text_bytes and checked text_from_utf8.
- [Path](paths.en.md) — OS bytes and filesystem paths.

## Values and original bindings

An ordinary text value is independent: replacing its source binding must not
change a saved value. Text contents are immutable; assignment replaces the
binding's value. `constant` prevents replacement. `view` reads the original;
`edit` updates the original binding during a call. See
[ownership](ownership.en.md) for these forms and [Memory](memory.en.md) for region lifetimes.

## Next topics

- [Lists](lists.en.md) — collections of text and other values.
- [I/O and files](io-files.en.md) — reading, writing, and paths.
- [Internal storage notes](../internal/value-storage.en.md) — operation costs and snapshots.
