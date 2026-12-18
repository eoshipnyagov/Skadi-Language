# Skadi.toml — project manifest

`Skadi.toml` is the single project settings file. Project commands (`check`,
`build`, `run`, `format`) read it from the current directory; a single file
without a manifest runs via `quick-run`.

## Project layout

```text
project/
  Skadi.toml
  src/
    main.skd
  build/
```

`Skadi.toml` holds settings, `src/main.skd` is the default entry file, and
`build/` holds build artifacts.

## [package]

```toml
[package]
name = "project"
version = "0.1.0"
edition = "v1"
```

- `name` — project name;
- `version` — project version;
- `edition` — language edition; currently `"v1"`.

## [build]

```toml
[build]
entry = "src/main.skd"
```

`entry` is the path to the entry file relative to the project root. Defaults to
`src/main.skd`.

## [numeric]

```toml
[numeric]
int = "target"   # target | i8 | i16 | i32 | i64
```

`int` sets the width of the ordinary `Int`. `"target"` is the target profile
width (desktop is `i32`). Fixed-width types (`i8..i64`, `u8..u64`) do not depend
on this setting.

## [dependencies]

```toml
[dependencies]
physics = "../physics"
ui = "vendor/ui"
```

Each value is a local path to a directory with its own `Skadi.toml`, relative to
the current manifest. Import as `import "physics/src/vector.skd"`. Git/registry
dependencies and a lock file are not implemented yet.

## [native]

```toml
[native]
sources = ["native/helper.c"]
libraries = []
library_paths = []
optimization = 2
```

- `sources` — relative `.c` files;
- `libraries` — library names to link;
- `library_paths` — relative search directories;
- `optimization` — `2` passes `-O2` (GCC/Clang) or `/O2` (MSVC); `0` or absent uses the compiler default.

See [C ABI and native C](c-abi.en.md) for details.

## [embedded]

```toml
[embedded]
chip = "esp32"
allocation = "static"   # static | dynamic
task_stack_bytes = 4096
task_priority = 2
task_core = "any"       # any | 0 | 1
```

- `chip` — target chip;
- `allocation` — `"static"` for static Task/Channel placement, `"dynamic"` for the previous behavior;
- `task_stack_bytes` — Task stack size;
- `task_priority` — Task priority;
- `task_core` — `"any"`, `"0"`, or `"1"`.

`allocation = "static"` requires a positive compile-time literal for every
`channel(N)`. See [Embedded](embedded.en.md) for details.

## Limits

No Git/registry dependencies, lock file, module declaration, or arbitrary
compiler flags. Use relative project paths rather than absolute machine paths.
