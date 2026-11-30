# I/O and Filesystem

See [Path and OS paths](paths.en.md) for Text/Path differences and directory names.

See [error handling](error-handling.en.md) for `on error` syntax and recovery choices.

The current I/O model is small and synchronous. It offers both convenient
whole-file builtins and an explicit owning `File` resource.

```skadi
new Text List cli_args = args() on error { return 1 }
new Text name = input("Name: ") on error { return 1 }
output("Hello, ", name)

new Path path = "notes.txt"
write(path, "hello") on error { return 1 }
new Text content = read(path) on error { return 1 }
```

```skadi
new Path List names = fs.list(".") on error { return 1 }
iterate names as name {
    new Path full = fs.join(".", name)
    if fs.is_dir(full) {
        output(name)
    }
}
```

`output` accepts ordinary numeric values (Int, fixed-width integers, Float/f32/f64),
Bool, Char, Symbol, Text, Path, Angle, Duration, ByteSize and Vec2/3/4.
It writes them consecutively with no implicit spaces, then writes one newline:

```skadi
output("count: ", count, ", ready: ", ready)
```

Write spaces and punctuation explicitly. This path does not allocate an
intermediate `Text`.

Output(VecN/Angle/Duration/ByteSize) uses compact display with appropriate units.
Explicit to_text(value) creates owning Text for Canvas.text or files. Time is not
formatted as a date. See [Math](math.en.md) for rounding rules and accepted types.

Read, write, input, args and fs.list are checked builtins and require `on error`.
I/O failure or invalid UTF-8 never returns an empty successful Text. Fs.list
returns Path List names relative to the directory; fs.join returns Path.
UTF-8 validation belongs to Text sources; POSIX directory names remain opaque
Path bytes and are not implicitly converted into Text.
Write returns no value: it is a checked statement with mandatory `on error`,
just like File.write. Open, short-write and close failures invoke the handler;
the file handle is closed before recovery runs. Truncation and partial writes
are not rolled back. Use `on error { pass }` to intentionally ignore failure;
replace old numeric-status checks with a handler.

`fs.working_directory()` and `fs.executable_directory()` return `Path` and
require `on error`. The first is the process working directory, the second is
the executable's directory. They only read: relative paths still resolve from
the working directory and no builtin changes it. The application decides where
resources live and must not rely on an implicit search:

```skadi
fn asset_dir() returns Path {
    new Path exe = ""
    exe = fs.executable_directory() on error { return "assets" }
    new Path beside = fs.join(exe, "assets")
    if fs.is_dir(beside) {
        return beside
    }
    new Path cwd = ""
    cwd = fs.working_directory() on error { return "assets" }
    return fs.join(cwd, "assets")
}
```


Input distinguishes EOF before data (handler) from a newline-terminated empty
line (successful empty Text). Reading an empty file also succeeds. A failed
read/input assignment preserves the existing destination value.
Fs.is_dir returns false for missing paths, ordinary files and OS metadata query
failures. It is a simple predicate, not a permissions or availability check.

Use `File` when a handle, early close, or multiple operations are required:

```skadi
fn inspect(Path path) returns Int {
    new File file = fs.open(path, FileMode.Read) on error {
        return -1
    }
    new Text content = file.read_all() on error {
        return -2
    }
    file.close() on error {
        return -3
    }
    output(content)
    return 0
}
```

Available modes are `FileMode.Read`, `FileMode.Write`, `FileMode.Append`, and
`FileMode.ReadWrite`. `fs.open`, `read_all`, `write`, and `close` are fallible
and require `on error`.

- `Read` opens an existing file for reading only;
- `Write` creates a file or truncates an existing file;
- `Append` creates a file when needed and writes at the end;
- `ReadWrite` opens an existing file for reading and writing without truncation.

`read_all` reads the whole file from the beginning and leaves the cursor at the
end of the file.

Each `read_all()` reads and validates the file again; it is not a cache. Keep the
returned Text if you need to process it repeatedly. Reading takes O(b) work and
storage in file bytes, including a growing scratch buffer alongside the final
Text. This is not a streaming or zero-copy API.

`write` and `File.write` use the existing Text bytes without an intermediate
payload copy or UTF-8 revalidation. `File.write` flushes the C I/O buffer before
returning success; this does not guarantee durable physical storage. Failure
does not roll back bytes already written. Temporary read allocations in a
`Memory` region retain their budget until `reset()` or the end of its lifetime.

`File` has one owner. `read_all` and `write` mutate cursor state, so they require
the owner or an `edit File` borrow; `view File` cannot call them. Only the owner
may close the handle. An open handle is closed automatically at scope exit, and
explicit `close` releases it earlier while exposing close failure.

Streams, async I/O, seek, and typed file error values are not implemented. The
current API is a bounded synchronous resource surface, not a stream abstraction.

## Printing lists

```skadi
new Int List values = [3, 1, 2]
output(values) // [3, 1, 2]
```

Empty and nested Lists of supported printable types can be printed without an
intermediate Text or an implicit List copy. Text, character, and path elements
are escaped; see [readable List output](lists.en.md#readable-output) for exact rules.
`to_text(List)` is not supported yet: printing and creating a text value are
distinct operations.
