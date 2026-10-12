# Unicode Text Composition

Run from this example's directory:

```sh
skadi format --check
skadi check
skadi build
skadi run
```

Or use `skadi quick-run main.skd` without a project manifest.

The program combines `split`/`join`, independent Text values, scalar and byte
length metadata, and explicit Symbol/code/Text conversions. A rejected
multi-scalar conversion preserves the previous Symbol.

```text
★: Я /  / 中🙂
9 scalars, 15 UTF-8 bytes
Expected conversion error
Still: ★ (9733)
Bytes: 11; saved: Я||中🙂
Expected UTF-8 error
Preserved: Я||中🙂
```

`join` and `symbol_text` use normal Memory/allocation failure boundaries;
`symbol_from_text` and `symbol_from_code` require `on error`. No implicit
conversion from arbitrary Text or numeric variables to Symbol is introduced.

It also exercises `replace` and Text/UTF-8 byte conversion. Byte arrays do not
alias the resulting Text; invalid UTF-8 leaves the previous destination intact.
