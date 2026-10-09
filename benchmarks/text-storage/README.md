# Text storage research

Isolated C models for a future Unicode `Text` design. These are **not** Skadi
runtime implementations. The compiler and current language contracts are unchanged.

Analysis: [research report](../../docs/TEXT_STORAGE_RESEARCH_RU.md).

## Models

| Name | Storage | Scalar access |
| --- | --- | --- |
| `utf8` | Validated UTF-8; cached byte/scalar lengths; ASCII flag | Direct for ASCII, otherwise decode from the beginning |
| `utf32` | Fixed-width 32-bit scalar array | Direct |
| `utf8_index` | UTF-8 plus every scalar's 32-bit byte offset | Direct offset, then decode one scalar |
| `utf8_sparse64` | UTF-8 plus a 32-bit offset every 64 scalars | Decode at most 63 preceding scalars |
| `compact` | Uniform 1/2/4-byte scalars, selected by maximum scalar | Direct; inspired by PEP 393, not a CPython replica |

ASCII omits offset arrays. Every model caches scalar count. Compact 1-byte
non-ASCII data is a scalar array, **not UTF-8**. UTF-32 here is host-native
in-memory storage, not a portable serialized file format.

## Run

Run from the repository root. GCC or Clang must be available (`CC` overrides the
default lookup). Windows MinGW GCC and Linux GCC are covered.

Focused correctness checks, with no performance pass:

```powershell
$env:SKADI_REQUIRE_NATIVE_TESTS = '1'
cargo test -p skadi-compiler --test text_storage_research
```

Opt-in Windows report:

```powershell
$env:SKADI_TEXT_STORAGE_REPORT = '1'
$env:SKADI_TEXT_STORAGE_LABEL = 'windows'
cargo test -p skadi-compiler --test text_storage_research -- --nocapture
Remove-Item Env:SKADI_TEXT_STORAGE_REPORT
Remove-Item Env:SKADI_TEXT_STORAGE_LABEL
```

Linux report (use `O0` or omit `SKADI_TEXT_STORAGE_OPT` for both optimizations):

```sh
CC=gcc SKADI_REQUIRE_NATIVE_TESTS=1 \
SKADI_TEXT_STORAGE_REPORT=1 SKADI_TEXT_STORAGE_LABEL=linux \
SKADI_TEXT_STORAGE_OPT=O2 \
cargo test -p skadi-compiler --test text_storage_research report_native -- --nocapture
```

Separate safety pass; sanitizer results must not be used as timings:

```sh
CC=gcc SKADI_REQUIRE_NATIVE_TESTS=1 \
SKADI_AUDIT_SANITIZERS=address,undefined \
ASAN_OPTIONS=detect_leaks=1:halt_on_error=1 \
UBSAN_OPTIONS=halt_on_error=1:print_stacktrace=1 \
cargo test -p skadi-compiler --test text_storage_research prototype_validation -- --nocapture
```

Generated files go to `target/text-storage-research/<label>/`. Reference CSVs and
compiler metadata are retained in `results/2026-10-09/`, without binaries or
machine-specific absolute paths. The model fingerprint in `environment.txt` is
FNV-1a of the LF-normalized C source, for provenance rather than security.

## Interpret Results

Eight corpora, three sizes (64/512/4096 scalars), five models, seven operations.
One warm-up batch and five measured batches per operation; CSV retains median,
minimum, maximum, and repetition count. `ns_per_operation` is median batch time
divided by repetitions. In `random` an operation means **512 accesses**, not one.

`io_pipeline` builds, scans, copies to UTF-8, and releases a model.
`random_pipeline` builds, performs 64 random accesses, copies to UTF-8, and
releases it. These are complete in-memory processing paths, not disk I/O or
whole Skadi applications. Creation includes validation; query loops trust
validated data. Export requires an independent allocation for every model;
actual UTF-8 users could instead borrow the buffer.

Memory values describe requested payload/index/descriptor bytes, not RSS or
allocator overhead. The same 64-byte research descriptor is used by all models
on the tested 64-bit hosts. Import peak also counts the original input buffer.
Index offsets are 32-bit and reject inputs larger than `UINT32_MAX` bytes.

Timing thresholds are intentionally absent. Normal tests verify invalid UTF-8,
scalar boundaries, embedded NUL, empty input, exact round-trips, random oracle
values, checkpoint boundaries, and injected allocation failures. Out-of-bounds
access returns zero in this harness only; this is not a proposed Skadi error policy.

## Workflow Phase

`workflows.c` reuses the storage models without changing the first-phase source.
The Rust runner embeds both files into a standalone C translation unit. Details:
[workflow report](../../docs/TEXT_WORKFLOW_RESEARCH_RU.md).

Focused checks:

```sh
cargo test -p skadi-compiler --test text_workflow_research
```

Opt-in report (Windows PowerShell):

```powershell
$env:SKADI_TEXT_WORKFLOW_REPORT = '1'
$env:SKADI_TEXT_STORAGE_LABEL = 'windows'
$env:SKADI_REQUIRE_NATIVE_TESTS = '1'
cargo test -p skadi-compiler --test text_workflow_research -- --nocapture
Remove-Item Env:SKADI_TEXT_WORKFLOW_REPORT
Remove-Item Env:SKADI_TEXT_STORAGE_LABEL
```

Linux:

```sh
CC=gcc SKADI_REQUIRE_NATIVE_TESTS=1 \
SKADI_TEXT_WORKFLOW_REPORT=1 SKADI_TEXT_STORAGE_LABEL=linux \
cargo test -p skadi-compiler --test text_workflow_research report_workflow -- --nocapture
```

For ASan/UBSan, use the sanitizer environment above with
`--test text_workflow_research`, without the report variable. Both correctness
tests run, including allocation failure injection at every reachable allocation
position in small scenarios and comparison with independent Rust oracles.

Results: `target/text-workflow-research/<label>/`; reference CSVs:
`results/workflows-2026-10-09/<platform>/`. Five models, four corpora, four sizes,
eleven operations, all at `O2`. Each operation gets a fresh native process, one
warm-up batch, and five measured batches. Memory instrumentation is compiled
into a separate executable and excluded from timings.

Operations return serialized UTF-8, including source construction only where
needed by the workflow; initial source creation is outside timing. `slice_copy32`
means a batch of 32 owning 16-scalar slices and serialization. Split workflows
include scanning, result metadata, joining, and cleanup. Separators use KMP,
non-overlapping scalar matches, and preserve empty fields. The prototype caps
separators at eight scalars; this is a harness limit, not a proposed API limit.

`split_owned_join_short` avoids redundant sparse-index allocations for fragments
of at most 64 scalars; other models use the same algorithm as `split_owned_join`.
`edit_text1/32` explicitly rebuild after every edit. This is a copy/rebuild
baseline, **not** an optimized unique-owner Text editor. `edit_symbols1/32`
converts once to a raw `uint32_t` workspace, edits, and converts back. The cost
does not include actual Skadi `List` bounds/ownership machinery.

`allocations.csv` records successful allocation count and extra peak requested
heap bytes, including the returned buffer. It excludes the live source, file
fixture, allocation headers, stack frames, RSS, and fragmentation. Borrowed
spans are temporary and cannot outlive the source. The 32-byte span and 64-byte
owning model descriptors are prototype layouts, not final Skadi ABI choices.
`memcpy_bytes` counts explicit calls, including vector/builder growth and prefix
copies; scalar stores/encoding writes are not included. It is not total memory
traffic and should primarily compare algorithms within the same representation.
