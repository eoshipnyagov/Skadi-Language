# First Run with Skadi

This page runs a single-file program, then creates a project. You need an installed
`skadi` and a C compiler. Start with [installation](installation.en.md) if either is
missing. An installed user does not need Rust or Cargo.

These commands refer to the new build from current sources. The published
release has not been updated yet; use the source build described in
[installation](installation.en.md) for this walkthrough.

## 1. Check the environment

Open a terminal:

```text
skadi --version
skadi doctor
```

The first command reports the version; the second reports available build tools.
If `skadi` is missing, reopen the terminal after installation and check PATH.
If `doctor` cannot find a C compiler, finish its setup on the installation page.

## 2. Create and run a file

Create a text file named **`hello.skd`** in a folder of your choice:

```skadi
output("Hello from Skadi")
```

Change to that folder in your terminal and run:

```text
skadi quick-run hello.skd
```

Expected program output:

```text
Hello from Skadi
```

`output(...)` prints text. Top-level statements run as the program; this example
needs no `main` function. Source files use `.skd`. `quick-run` creates a temporary
native build and needs no project manifest.

## 3. Create a project

Use a project for a program spread across several files:

```text
skadi new hello_skadi
cd hello_skadi
```

The main files are:

```text
hello_skadi/
  Skadi.toml
  src/
    main.skd
```

`Skadi.toml` holds project settings; `src/main.skd` is the source entry file.
Open the generated **`src/main.skd` and replace its contents**:

```skadi
new Text greeting = "Hello from Skadi"
output(greeting)
```

Run these commands from `hello_skadi`:

```text
skadi check
skadi run
```

`check` validates the code; `run` builds and executes it. The program prints
`Hello from Skadi` again. Project commands read `Skadi.toml`.

## 4. Change the program

Change the quoted text, save the file, and run `skadi run` again.
`new Text greeting` declares a text variable; `output(greeting)` prints its value.
These statements need no trailing semicolons.

## If something fails

| Symptom | Check |
|---|---|
| `skadi` is not found | Installation, PATH, and a new terminal session |
| `hello.skd` is not found | Current folder and the full filename |
| A command requires a project | Run project commands beside `Skadi.toml`; use `quick-run` for one file |
| `check` reports an error | The reported file and line; compare with the example |
| `check` passes but the build fails | C compiler output and `skadi doctor` |

## Next steps

- [Language basics](language-basics.en.md) — declarations, types, expressions, and scope.
- [Everyday commands](cli-quick-start.en.md) — check, format, and run.
- [Reference topics](language-quick-reference.en.md) — choose a feature.
- [Short examples](language-examples.en.md) — recipes after the basics.
