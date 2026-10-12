# Independent concurrency payloads

```sh
skadi quick-run examples/unicode-concurrency-payloads/main.skd
```

From this example directory, `skadi check`, `skadi build`, and `skadi run` also work.

```text
Task snapshots: 30
Messages: 5; total: 30
Unicode snapshots: true
Caller: 100|caller only
```

Five workers receive independent List backing, return owning records, and publish
record snapshots containing numeric and Unicode lists. Caller edits never mutate
worker copies. Arrival order is intentionally unspecified; totals do not depend on it.

Heap Text List copies may reuse immutable strings with atomic reference counts;
their mutable slot arrays are independent. Numeric lists copy their elements.
This is value-copy, not shared mutable state or a garbage collector. Queue close
and task join retain the existing ownership/cancellation rules.
