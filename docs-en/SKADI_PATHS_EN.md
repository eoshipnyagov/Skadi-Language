# Path and Filesystem Paths

`Path` is a distinct OS path type. Text holds validated UTF-8; Path preserves
OS path bytes and does not automatically acquire scalar Text operations.
Read [basics](language-basics.en.md) first.

## Create and join a path

```skadi
new Path directory = "reports"
new Path report = fs.join(directory, "daily.txt")
output(report)
```

Quoted literals can initialize a Path in that type context, but assigning an
ordinary Text variable does not implicitly create a Path. OS functions whose
signatures accept Text or Path support each according to their own contracts.

`fs.join` returns Path and only joins components. It does not create directories,
check file existence, normalize `..`, or enforce confinement to a root. Do not
confuse it with package import rules or use it as a security validator.
Separators are platform-specific; backslash on POSIX may be an ordinary filename
byte.

## Obtain directory entries

```skadi
new Path directory = "."
new Path List names = fs.list(directory) on error { return 1 }
iterate names as name {
    new Path full = fs.join(directory, name)
    output(full)
}
```

`fs.list` returns names within the directory as Path List, not full paths or
Text List. Order is unspecified. Join directory and name for a complete path.
Directory read failure requires `on error`. `args()` instead returns Text List:
command-line arguments, not a universal list of raw path bytes.

## Path, Text, and NUL

| Situation | Rule |
|---|---|
| Process Unicode text | Use Text and Symbol |
| Preserve a filesystem entry | Use Path |
| Non-UTF-8 POSIX filename | Does not need conversion to Text for fs.list/fs.join/I/O |
| NUL in Text | Valid text content |
| NUL in an OS path | Invalid; the prefix before NUL is not silently opened |

Byte length of a Path is not a Unicode scalar count. Scalar Text operations such
as `slice`, `find`, and `split` do not become Path operations. OS path rejection
may be a checked I/O failure; ordinary `fs.join` does not accept a direct handler.

A Path literal containing NUL is rejected during code generation. NUL in a
computed Text passed to checked I/O is instead handled at that operation's
`on error` boundary. These are different failure stages; not every invalid path
is guaranteed to reach the same handler.

## File operations

See [I/O](io-files.en.md) for `read`, `write`, `fs.open`, and File methods.
See [error handling](error-handling.en.md) for preserving values on failure and
[modules](modules.en.md) for the separate import-path confinement rules.
