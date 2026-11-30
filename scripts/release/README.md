# Skadi release tooling

`package_release.py` is the canonical archive builder used locally and in
GitHub Actions. It uses only the Python standard library.

```bash
python scripts/release/package_release.py verify-version \
  --version v1.2.0-rc.4

python scripts/release/build_canvas_runtime.py \
  --work-dir target/canvas-runtime-build \
  --output-dir target/canvas-runtime

python scripts/release/package_release.py package \
  --binary target/x86_64-unknown-linux-musl/release/skadi \
  --target x86_64-unknown-linux-musl \
  --version 1.2.0-rc.4 \
  --output-dir dist \
  --canvas-runtime target/canvas-runtime

python scripts/release/package_release.py checksums \
  --dist-dir dist \
  --output dist/SHA256SUMS
```

The requested version must match `[workspace.package].version`. Archive
timestamps, ownership, ordering, and executable modes are normalized so the
same inputs produce the same archive bytes.

Linux packages require a native SDL3 runtime bundle. Release builds create it
in Ubuntu 22.04 on the target architecture, preserving a glibc 2.35 baseline
for compiled Canvas applications. The Skadi CLI remains a static musl binary.
The builder verifies the pinned SDL3 source checksum and requires X11 and
Wayland support. It needs CMake, a C compiler, Python, pkg-config and the
X11/Wayland/EGL development packages on the packaging machine.

The archive includes SDL3 headers, a static library and license notices under
`skadi-runtime/<Skadi version>/sdl3`. The installer manages this directory
alongside the CLI. Installed Canvas programs link SDL3 statically and receive
an adjacent `.licenses.txt` file for redistribution. A C compiler is still
required on the user's machine. A source-built CLI can use system SDL3 through
pkg-config when no bundled runtime is present.
