# Installing Skadi CLI

Source version: `v1.2.0-rc.4`. Skadi is not production-ready yet.

**The main command in the new build is `skadi`:**

- `skadi check`, `skadi build`, `skadi run` — the regular CLI.
- `skadi tui` — the primary interactive interface.
- `skadi-cli` — a compatibility entry point for older scripts.

This applies to the new build from current sources. The published release has
not been updated yet; its commands and archive contents may differ from this guide.

Use the source build below for the new interface. The Windows, Linux, and macOS
installers download the published archive; the new command is not yet guaranteed
there. Building from source requires Rust and Cargo.

!!! note "Before your first build"
    Skadi generates C, so `build` and `run` require an external C compiler.
    The installer deliberately does not modify the system toolchain. Run
    `skadi doctor` for platform-specific guidance.

## New build from source

From the source repository root, with Rust and Cargo installed:

```text
cargo build --release -p skadi-cli --bins
cargo run -p skadi-cli --bin skadi -- --version
```

`target/release/` contains `skadi` and the compatible `skadi-cli` (with `.exe`
on Windows). Add that folder to PATH or run the binary by its path. The Rust
package name `skadi-cli` does not change the main user command `skadi`.

The following sections describe the published RC. It has not been updated to
the new build yet; check the actual binary names in the installed archive.

## Windows

Open PowerShell:

```powershell
$installer = Join-Path $env:TEMP "skadi-install.ps1"
Invoke-WebRequest `
  https://raw.githubusercontent.com/eoshipnyagov/Skadi-Language/v1.2.0-rc.4/install/install.ps1 `
  -OutFile $installer
& $installer -Version 1.2.0-rc.4
```

The default binary location is:

```text
%LOCALAPPDATA%\Programs\Skadi\bin\skadi.exe
```

The installer updates the user `PATH`, not the system `PATH`. Restart the
terminal, then verify the environment:

```powershell
skadi --version
skadi doctor
```

Use either MSVC Build Tools (`cl`) or MSYS2/MinGW-w64 (`gcc`) for native builds.

## Linux

```bash
curl -fsSL \
  https://raw.githubusercontent.com/eoshipnyagov/Skadi-Language/v1.2.0-rc.4/install/install.sh \
  | sh -s -- --version 1.2.0-rc.4
```

The default installation is a statically linked musl binary at
`~/.local/bin/skadi`. Both `x86_64` and `aarch64` are supported.

Use `--system` to install into `/usr/local/bin`. The installer uses `sudo` only
for an explicit system installation.

Install the host C toolchain through your distribution:

```bash
# Debian / Ubuntu
sudo apt install build-essential

# Fedora
sudo dnf group install "Development Tools"

# Arch Linux
sudo pacman -S base-devel

# Alpine
sudo apk add build-base
```

## macOS

Use the same POSIX installer:

```bash
curl -fsSL \
  https://raw.githubusercontent.com/eoshipnyagov/Skadi-Language/v1.2.0-rc.4/install/install.sh \
  | sh -s -- --version 1.2.0-rc.4
```

Separate archives are provided for Intel (`x86_64`) and Apple Silicon
(`aarch64`). Install the C toolchain with:

```bash
xcode-select --install
```

RC binaries are not yet signed with an Apple Developer ID or notarized. The
installer does not disable Gatekeeper or remove quarantine attributes. If your
organization blocks unsigned command-line tools, build `skadi` from source
or wait for a signed release.

## After installation

Follow the [first run](getting-started.en.md) to create a file, verify output,
and create a project. Use [everyday commands](cli-quick-start.en.md) afterward.

## Versions and upgrades

Running the installer again with a new `--version` atomically replaces the
managed binary and updates the manifest. Projects and `Skadi.toml` files are
not touched.

Without `--version`, the installer resolves the latest published GitHub
Release. Always select prerelease and RC versions explicitly.

## Offline installation

Download the platform archive and `SHA256SUMS` from GitHub Releases, then pass
both files to the installer.

Windows:

```powershell
.\install.ps1 `
  -Version 1.2.0-rc.4 `
  -ArchivePath .\skadi-v1.2.0-rc.4-x86_64-pc-windows-msvc.zip `
  -ChecksumPath .\SHA256SUMS
```

Linux/macOS:

```bash
sh install.sh \
  --version 1.2.0-rc.4 \
  --archive ./skadi-v1.2.0-rc.4-x86_64-unknown-linux-musl.tar.gz \
  --checksum-file ./SHA256SUMS
```

The local archive name must match its version and the current platform.

## Uninstalling

Windows:

```powershell
$uninstaller = Join-Path $env:TEMP "skadi-uninstall.ps1"
Invoke-WebRequest `
  https://raw.githubusercontent.com/eoshipnyagov/Skadi-Language/v1.2.0-rc.4/install/uninstall.ps1 `
  -OutFile $uninstaller
& $uninstaller
```

Linux/macOS:

```bash
curl -fsSL \
  https://raw.githubusercontent.com/eoshipnyagov/Skadi-Language/v1.2.0-rc.4/install/uninstall.sh \
  | sh
```

Uninstalling uses the manifest and removes only the managed binary and the
installer-owned PATH block. Projects, source files, and user configuration are
preserved.
