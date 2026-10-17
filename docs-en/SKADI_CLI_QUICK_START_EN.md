# Everyday Commands

A reminder for an existing project. Follow the [first-run guide](getting-started.en.md)
for a complete initial example. Run project commands beside `Skadi.toml`.

## Check, format, and run

```text
skadi check
skadi format
skadi run
```

| Command | Use |
|---|---|
| `check` | Validate source without a C compiler |
| `format` | Apply canonical formatting |
| `format --check` | Check formatting without editing files |
| `build` | Create the executable without running it |
| `run` | Build and run the program |
| `doctor` | Check build tools |

For a standalone file, use `skadi quick-run file.skd`.
Pass program arguments after `--`:

```text
skadi run -- first second
skadi quick-run file.skd -- first second
```

## Interactive workflow

```text
skadi tui
```

TUI is the terminal interface for project work. Open its help with `h`.
See the [CLI/TUI reference](cli-reference.en.md) for commands, debug workspaces,
and keyboard controls.

## Details

- [Projects and Skadi.toml](cli-reference.en.md) — `new`, `init`, and configuration.
- [Modules and dependencies](modules.en.md) — multiple files and local packages.
- [CLI/TUI](cli-reference.en.md) — flags, targets, analysis, debugging, and source-based invocation.
- [Installation](installation.en.md) — updates and environment setup.
