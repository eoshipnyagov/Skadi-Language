# Canvas images in Skadi

This Win32 example draws the same sprite at 90° and 22.5°. The left column shows
the full sprite, the right column clips it at the Canvas edge, and the yellow
cross marks the pivot. Press **N** for Nearest (the default), **L** for Linear,
and **Esc** to close.

Run from this project directory so the relative asset path resolves correctly:

```powershell
cd examples/canvas-image
cargo run --manifest-path ../../tools/skadi-cli/Cargo.toml --target-dir ../../target/image-api -- run
```

Replace `run` with `build` to compile without opening a window. The example
needs a Windows C toolchain. `assets/ship.rgba` is the same original 19×13 sprite
as in the native rasterizer demo: four bytes per pixel, R, G, B, A, no header.
