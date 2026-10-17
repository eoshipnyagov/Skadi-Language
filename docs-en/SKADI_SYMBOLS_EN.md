# Symbol, Char, and Unicode Scalars

Text holds validated UTF-8. `Symbol` represents one Unicode scalar value;
`Char` is the ASCII-compatible character type. Read [Text](text-path.en.md) first.

## Three different values

| Type | Contents | Example |
|---|---|---|
| `Text` | A sequence of Unicode scalars | `new Text name = "Я🙂"` |
| `Symbol` | One Unicode scalar | `new Symbol mark = "🙂"` |
| `Char` | An ASCII character | `new Char separator = ','` |

Similar printed output does not make these variable types interchangeable.
A Symbol is not a one-character Text or an arbitrary visible grapheme made of
several scalars.

## Index and iterate text

```skadi
new Text text = "Я🙂"
new Symbol first = text[0]
output(len(text), "|", byte_len(text))
output(first, "|", symbol_code(first))
iterate text as item {
    output(item)
}
```

Output:

```text
2|6
Я|1071
Я
🙂
```

The index counts scalars from zero. Invalid indexes terminate with `SC-RT-355`,
not `on error`. Iteration items are Symbols too. Replacing the source Text
binding does not alter the snapshot of an iteration already in progress.

## Create and convert explicitly

```skadi
new Symbol star = "★"
new Symbol from_code = symbol_from_code(9733) on error { return 1 }
new Symbol from_text = symbol_from_text("★") on error { return 2 }
output(star == from_code, "|", star == from_text)
new Text printable = symbol_text(star)
output(printable, "|", symbol_code(star))
```

Output is `true|true`, then `★|9733`. A quoted literal in Symbol context must
contain one scalar. An ordinary Text variable does not convert implicitly.

| Function | Rule |
|---|---|
| `symbol_from_text(text)` | Exactly one scalar; requires `on error` |
| `symbol_from_code(number)` | Code 0..U+10FFFF excluding surrogates; requires `on error` |
| `symbol_code(symbol)` | Returns `u32` |
| `symbol_text(symbol)` | Creates Text using ordinary allocation rules |

Negative values, surrogates, and codes above U+10FFFF are rejected, not truncated.
A failed assignment preserves the old Symbol. `symbol_text` does not accept a
direct handler; allocation failure follows the active Memory/danger boundary.

## Scalars and visible characters

`e` followed by a separate combining acute accent U+0301 is two scalars even if
it looks like one character. Family emoji and some flags may also use several
scalars. `len`, indexing, and `slice` do not count grapheme clusters. Search and
comparison do not automatically perform Unicode normalization.

NUL is valid Text/Symbol content with code 0; it does not terminate Text.
[OS paths](paths.en.md) have different restrictions.
See [UTF-8 and bytes](text-bytes.en.md) for encoding and decoding.
