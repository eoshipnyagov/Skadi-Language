# Unicode Text: scalar operations

From the repository root, using a CLI rebuilt from the current sources:

```sh
skadi quick-run examples/unicode-text/main.skd
```

Expected output:

```text
Symbols: 4; bytes: 10
Third: 中
Slice: 中🙂
Snapshot symbols: 4
Current value: changed
```

Text uses strict UTF-8. NUL is data, not a terminator. Len counts Unicode scalar
values, not grapheme clusters; byte_len gives the physical encoded length.
Indexing returns Symbol, and invalid indexes fail with SC-RT-355.
Iteration keeps the original snapshot even when the source binding is replaced.
Slice returns an owned value with normalized scalar bounds.
