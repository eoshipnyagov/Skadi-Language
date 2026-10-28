# Error Details

From this directory:

```sh
skadi format --check
skadi check
skadi run
```

Or use `skadi quick-run main.skd` without a project manifest.

The example recovers from a missing file, a user-defined error, and an invalid
checked conversion. `on error failure` binds an immutable ErrorInfo snapshot.
Its reason can be inspected or printed without allocating Text; matches checks
the identity of a user ErrorCode, not a coincidentally equal native status.
Assignments keep their previous values after failure. No interactive input is needed.
