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
```

`join` and `symbol_text` use normal Memory/allocation failure boundaries;
`symbol_from_text` and `symbol_from_code` require `on error`. No implicit
conversion from arbitrary Text or numeric variables to Symbol is introduced.
