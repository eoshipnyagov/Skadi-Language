# Canvas sprite rotation prototype

A Windows-only demo of the internal software rasterizer. The left column shows
the whole sprite at 90° and 22.5°; the right column places the same sprite partly
outside the actual Canvas. The amber crosses mark the rotation pivots. Close the
window or press Escape to exit. Press `N` for Nearest or `L` for Linear to compare
sampling with the same geometry and pivot.

From the repository root, with Rust and MinGW GCC on `PATH`:

```powershell
cargo run --example canvas_image_window -- --build-only
.\target\canvas-image-window\canvas-image-window.exe
```

To build and launch in one command: `cargo run --example canvas_image_window`.
Set `CC` to use another GCC-compatible Windows C compiler. The build writes
the generated C and executable under `target/canvas-image-window/`. To save the
same scene without opening a window, pass `--preview path.ppm` or
`--preview path.ppm linear` to the executable.

The example combines the existing Canvas runtime and the internal C sprite
rasterizer. It does not add a Skadi `Image` type or a public drawing method.
