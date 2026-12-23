# Skadi release tooling

`package_release.py` is the canonical archive builder used locally and in
GitHub Actions. It uses only the Python standard library.

The single version source is `[workspace.package] version` in `Cargo.toml`.
Print it with `python scripts/release/package_release.py version`; release
workflows and archives use that same value.

```bash
python scripts/release/package_release.py verify-version \
  --version v1.2.3

python scripts/release/build_canvas_runtime.py \
  --work-dir target/canvas-runtime-build \
  --output-dir target/canvas-runtime

python scripts/release/package_release.py package \
  --binary target/x86_64-unknown-linux-musl/release/skadi \
  --target x86_64-unknown-linux-musl \
  --version 1.2.3 \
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

## Windows setup executable

The portable Windows zip does not embed an installer. A separate per-user
`SkadiSetup-v<version>-x64.exe` is built from `install/SkadiSetup.iss` with Inno
Setup 6:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass `
  -File scripts/release/build_windows_installer.ps1 `
  -Binary target/release/skadi.exe `
  -Version 1.2.3 `
  -OutputDir dist
```

The script locates `ISCC.exe` on `PATH` or under the per-user/program-files
Inno Setup 6/7 directories. It installs `skadi.exe` and `skadi-cli.exe` under
`%LOCALAPPDATA%\Programs\Skadi\bin`, registers a user PATH entry and an
uninstaller, and includes the README, CHANGELOG and LICENSE. The release
workflow runs a silent install/uninstall smoke test for the generated setup.

The Windows zip and the setup are separate release assets. The scripted
fallback is `install.bat` + `install.ps1`; `install.bat` only bypasses
PowerShell execution policy for its PowerShell child process.
