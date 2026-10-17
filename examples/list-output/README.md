# List Output and Region Reset

From this directory:

```sh
skadi format --check
skadi check
skadi run
```

Or run the source directly: `skadi quick-run main.skd`.

The example uses one automatically invoked `main`, readable nested Lists,
escaped Text elements, and compact Angle formatting. Printing an existing List
does not create a copy or temporary Text. `scratch.reset()` reuses a Memory
region; the user-defined `counter.clear()` is an ordinary method, unrelated
to regional lifetime rules.
