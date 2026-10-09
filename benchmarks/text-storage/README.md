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
