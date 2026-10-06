# Token/Construct Coverage Matrix (current `develop`)

Date: 2026-10-02
Purpose: traceability across stable `v1.1` and experimental `v1.2` systems surface.

Legend:
- `Y` = covered by current tests
- `P` = partial (implemented with constraints or indirect checks)
- `N` = not covered / not implemented

`Y` means at least one test exists at that stage, not complete behavioral
coverage. See [behavior audit and open defects](behavior-audit.md)
for ordinary/boundary/lifetime/composition evidence and the explicitly failing
KR reproducer suite. A green stage row does not close those known defects.

The expanded audit records 38 defect classes (30 fixed, 8 still open), including
unresolved lifetime and ownership/control-flow combinations. Isolated builtin, configured
Int, formatter-preservation, deterministic numeric/Canvas oracle and concurrent
stress tests supplement the stage matrix; none imply exhaustive coverage.
Fault-injection and workflow tests additionally exercise allocation failures,
partial I/O, resource cleanup, mixed producers/consumers, separate C translation
units and CLI recovery. These are bounded probes, not universal OOM/race proofs.
1728 fixed-width arithmetic cases use independent Rust i128 expectations;
startup faults exercise Task/Channel construction before any worker runs.
Known floating when/unsigned output defects remain explicit failing reproducers.
Fixed literal/pop/write/scope/abs/edit-List defects now run as mandatory regression tests.

## 1. Keyword / Lexeme Matrix

| Lexeme / Token intent | Lexer | Parser | Semantic | Codegen | E2E | Notes |
|---|---|---|---|---|---|---|
| `fn` | Y | Y | Y | Y | Y | core function path covered in smoke+e2e |
| `danger fn` | Y | Y | Y | Y | Y | includes `return error` flow |
| `external fn` | Y | Y | Y | Y | Y | bodyless fixed-scalar/value-struct and typed-buffer C ABI; manifest native-source smoke |
| `external danger fn` | Y | Y | Y | Y | Y | existing status/out danger ABI; mandatory `on error` |
| `external struct` | Y | Y | Y | Y | Y | fixed scalar C layout, by-value native compile-run smoke |
| `external resource` | P | Y | Y | Y | Y | contextual `resource`; opaque owning C handle with explicit `view`/`edit`/`move` lifecycle |
| `struct` | Y | Y | P | P | P | lowering works for current subset; advanced cases pending |
| `label` | Y | Y | Y | Y | Y | explicit numeric discriminants; `ErrorCode` starts with `Ok = 0` |
| `tag` | Y | Y | Y | Y | Y | symbolic nominal variants without user numeric contract |
| `if` / `else` | Y | Y | Y | Y | Y | includes nested/branch checks |
| `when` / `is` / `else` | Y | Y | Y | Y | Y | includes marker/invariant and e2e scenarios |
| `for ... in ...` | Y | Y | Y | P | P | style-supported; lowering tied to list runtime shape |
| `iterate ... as ...` | P (`iterate` as identifier lexeme) | Y | Y | P | P | parser alias path covered |
| legacy `for (init; cond; update)` | P | Y | Y (negative) | N | Y (negative) | parse/format compatibility only; explicit `SC-SEM-040` |
| `while` | Y | Y | Y | Y | Y | covered broadly |
| `loop` | Y | Y | Y | Y | P | e2e less dense than while/for |
| `return` | Y | Y | Y | Y | Y | includes empty return in danger fn |
| `return error` | Y | Y | Y | Y | Y | requires `label ErrorCode` |
| `returns` | Y | Y | Y | Y | Y | canonical typed return syntax |
| `new` | Y | Y | Y | Y | Y | scalar inference covered; composites require explicit type; typed danger declarations bind only on success |
| `my` | Y | Y | P | P | P | struct method subset covered |
| `on error` | P (`on` token + parse pattern) | Y | Y | Y | Y | danger/list-pop and terminating typed-declaration recovery covered |
| `on interrupt` | P (`on` + `interrupt`) | Y | Y | Y | Y | typed periodic host Interrupt with strict handler subset |
| `constant` | Y | Y | Y | Y | Y | immutable binding with assignment rejection |
| `fixed` / `const` | identifier | Y | Y | Y | Y | ordinary identifier names; immutable binding keyword is `constant` |
| `hide` | Y | Y | Y | P | P | hidden-field access checks implemented; broader struct-lowering depth is ongoing |
| `local` | Y | Y | Y | P | P | local visibility enforced in import pipeline via symbol isolation |
| `edit` / `view` | Y | Y | Y | Y | Y | explicit mutable/read-only function borrow contract |
| `Buffer(T)` external parameter | P | Y | Y | Y | Y | fixed-scalar typed List lowers to pointer + `size_t` for one call |
| `move` | Y | Y | Y | Y | Y | explicit resource transfer, factory return, branch/loop checks |
| `allow grow` / `allow drop` | P (policy words) | Y | Y | Y | Y | contextual only inside Memory initializer; drop is declarative |
| `import "./... .skd"` | N (resolved in CLI pipeline pre-lex) | N (pre-merged) | N (pre-merged) | N (pre-merged) | Y | covered in `tools/skadi-cli` tests |
| `import "./x.skd" as alias` | N (CLI pre-lex) | N | N | N | Y | local qualified alias rewrites to canonical module name |
| `import "package/path/x.skd"` | N (CLI pre-lex) | N | N | N | Y | local `[dependencies]`, root confinement, CLI check/run smoke |
| `import module_name` | N | N | N | N | Y (negative) | deterministic diagnostic `[SC-MOD-001]` |
| import public symbol collision | N | N | N | N | Y (negative) | deterministic diagnostics `[SC-MOD-002]` |
| direct-import-only visibility | N | N | N | N | Y (negative) | deterministic diagnostics `[SC-MOD-003]` |
| `and` / `or` / `xor` / `not` | Y | Y | Y | Y | P | operator paths covered; dense combo e2e can grow |
| `div` / `mod` | Y | Y | Y | Y | P | covered in parser/semantic/smoke, moderate e2e density |
| `true` / `false` | Y | Y | Y | Y | Y | bool pipelines covered |
| `Memory` / `memory(size)` | Y | Y | Y | Y | Y | fixed capacity by default, optional segmented growth |
| `memory.child(size)` | P | Y | Y | Y | Y | fixed storage from active parent |
| `memory.static(literal)` | P | Y | Y | Y | Y | root-only static buffer |
| `place in` / trailing `on error` | Y | Y | Y | Y | Y | placement and overflow recovery covered |
| `memory.clear()` | Y | Y | Y | Y | Y | use-after-clear and active-region rules covered |
| `Task` / `Task(T)` / `run` | Y | Y | Y | Y | Y | experimental native Win32/pthread runtime |
| `wait` / `stop` / `stopping` | Y | Y | Y | Y | Y | path-sensitive lifecycle; stop wakes blocking Channel waits |
| `wait task for Duration on error` | P (`wait`/`for` + identifiers) | Y | Y | Y | Y | success consumes handle; timeout preserves it in handler |
| `Channel(T)` / `channel(N)` | Y | Y | Y | Y | Y | bounded blocking FIFO runtime |
| `send` / `receive` | Y | Y | Y | Y | Y | value-safe payload, backpressure and cancellation covered |
| `try_send` / `close` | Y | Y | Y | Y | Y | fallible non-blocking send and owner-controlled close/drain |
| `send_for` / `receive_for` / `timed_out` | P | Y | Y | Y | Y | contextual timeout handling, Win32/pthread runtime |
| `Time` / `Duration` | P (type identifiers) | Y | Y | Y | Y | experimental nominal value types |
| `1ns` / `10us` / `5ms` / `2s` / `3min` / `1h` | P (number + adjacent unit) | Y | Y | Y | Y | integer and overflow-checked literals |
| `now` / `elapsed` | P (identifiers) | Y | Y | Y | Y | monotonic clock runtime |
| `sleep` / `delay` | P (identifiers) | Y | Y | Y | Y | blocking host runtime |
| `ByteSize` | P (type identifier) | Y | Y | Y | Y | experimental nominal byte-count type |
| `64b` / `4kb` / `8mb` / `1gb` / `1tb` | P (number + adjacent unit) | Y | Y | Y | Y | binary, integer and overflow-checked literals |
| `memory(ByteSize)` | Y | Y | Y | Y | Y | expression capacity with non-positive runtime guard |
| `Angle` | P (type identifier) | Y | Y | Y | Y | experimental nominal f32-radian value type |
| `90deg` / `0.25rad` | P (number + adjacent unit) | Y | Y | Y | Y | integer/fractional finite literals |
| Angle math integration | P (builtin identifiers) | Y | Y | Y | Y | complete basic trigonometry, normalization, conversions and scalar operations |
| `Vec2` / `Vec3` / `Vec4` | P (type identifiers) | Y | Y | Y | Y | bounded f32 vector MVP |
| `0b` / `0o` / `0x` integer literals and `_` separators | Y | Y | Y | Y | Y | radix-aware fixed-width register literals |
| `bit_*` builtins | P (builtin identifiers) | Y | Y | Y | Y | fixed-width signed/unsigned values; checked indexes |
| Vector math integration | P (builtin identifiers) | Y | Y | Y | Y | dot/length/normalize/distance and Vec3 cross |
| `Color` / `Rect` | P (type identifiers) | Y | Y | Y | Y | Canvas v0 value-safe visual types |
| `Canvas` / drawing methods | P (type identifiers) | Y | Y | Y | Y | linear software framebuffer, primitives and checksum |
| `Window` / `windows.open` / `present` | P (identifiers) | Y | Y | Y | P | Win32 presenter; compile/link shape tested without opening CI window |
| `File` / `FileMode` / `fs.open` | P (type/builtin identifiers) | Y | Y | Y | Y | owning synchronous resource; typed fallible open/read/write/close and scope cleanup |
| ASCII Char literal `'a'` / escapes | Y | Y | Y | Y | Y | invalid/Unicode forms use `SC-PARSE-221` |

## 2. Operator / Form Matrix

| Construct | Lexer | Parser | Semantic | Codegen | E2E | Notes |
|---|---|---|---|---|---|---|
| Assignment `=` | Y | Y | Y | Y | Y | base path |
| Compound assign `+= -= *= /=` | Y | Y | Y | Y | Y | desugared to ordinary typed binary assignment; formatter expands it |
| Comparison `== != > < >= <=` | Y | Y | Y | Y | Y | includes text compare lowering |
| Arithmetic `+ - * / % ^` | Y | Y | Y | Y | Y | broad coverage |
| Indexing `xs[i]`, `t[i]` | Y | Y | Y | Y | Y | fail-soft contract tested |
| List element assignment `xs[i] = value` | Y | Y | Y | Y | Y | checked write; `SC-RT-351`; edit/view, region lifetime, evaluation order and sorting tested |
| Function call `f(...)` | Y | Y | Y | Y | Y | includes builtin and user fn |
| List literal `[ ... ]` | Y | Y | Y | Y | Y | multiple scalar families + struct list |
| Struct literal `{field = ...}` | Y | Y | Y | P | P | stable subset covered |
| `i++` / `i--` statement-only | P (lex as operators) | Y | Y | Y | Y | statement-only behavior enforced and covered end-to-end |
| `break` / `continue` / `pass` | Y | Y | Y | Y | Y | loop-scope semantics and lowering covered end-to-end |

## 3. Coverage Sources

- Registry-complete builtin behavior/type/arity contracts: `tests/builtin_contracts.rs`, `tests/support/builtin_cases.rs` (86 enabled builtins)
- Independent model and lifetime/composition observations: `tests/composition_contracts.rs`
- Method boundaries and coded failures: `tests/method_contracts.rs`
- Numeric recovery and IEEE domains: `tests/numeric_contracts.rs`
- Required-on-Ubuntu ASan/UBSan contract: `tests/runtime_sanitizer_contracts.rs`
- Extended opt-in ASan/UBSan/TSan audit and detector controls: `scripts/run_sanitizer_audit.sh`, `tests/sanitizer_audit.rs`; results and known failures: [sanitizer audit](sanitizer-audit.md)
- Loop-exit cleanup and region restoration: `tests/loop_cleanup_contracts.rs`; ordinary/optimized, formatted/unformatted, ASan/UBSan with leak detection, and worker-local TSan coverage.
- Indexed Text/Path snapshot OOM and recovery: `tests/indexed_text_failure_contracts.rs`; fixed/growing placement boundaries, edit calls, danger handlers, atomicity, argument evaluation, move cleanup, and unjoined-task safety barrier.
- Full-width literals, configured-Int Canvas checksum, and C namespace hygiene: `tests/scalar_namespace_contracts.rs`; radix/formatter coverage, target bounds, user/native names, external ABI spelling, and source debug names.
- Local List lifetime and returned Text ownership: `tests/list_lifetime_contracts.rs`; lexical exits, owner transfer, borrowed parameters, Text snapshots, placement recovery, and worker-local cleanup.
- Independent List copies: `tests/list_copy_contracts.rs`; binding/assignment/value parameters, explicit borrows, allocator preservation, fresh results, struct text snapshots, OOM atomicity, resource rejection, and unsupported nested-container gate.
- Factory Memory result provenance: `tests/factory_provenance_contracts.rs`; forwarding, methods, possible-region sets, clear/reuse invalidation, borrowed-use guards, and independent snapshots.
- Text/Path reassignment: `tests/text_assignment_contracts.rs`; mutable owner metadata, literal/owned/borrowed RHS, self-reference, value/view/edit parameters, methods, pop, file/task results, destination allocator and atomic OOM.
- Struct/Channel payload and expression temporaries: `tests/payload_ownership_contracts.rs`; deep snapshots, return/copy/edit, nested fields, pop/iteration, task capture, queue ownership/drain, OOM, short-circuit and stack-based cleanup. Nested List fields remain gated.
- Open defects, not release-green claims: `tests/known_regressions.rs` (run explicitly with `--ignored`)

- Lexer: `tests/lexer_smoke.rs`
- Parser: `tests/parser_smoke.rs`, `tests/parser_negative.rs`
- Semantic: `tests/semantic_smoke.rs`
- Codegen shape: `tests/codegen_smoke.rs`, `tests/edge_matrix.rs`, `tests/language_programs.rs`
- End-to-end C compile/run: `tests/codegen_e2e.rs`
- Memory frontend/runtime/examples: `tests/memory_model_frontend.rs`, `tests/memory_model_examples.rs`
- Task/Channel frontend/runtime/TSan: `tests/task_model_frontend.rs`, `tests/task_model_runtime.rs`, `tests/task_model_sanitizer.rs`
- Compile-checked small examples: `tests/language_programs.rs`, `examples/language/`
- Showcase systems coverage: `tests/showcase_programs.rs`, `benchmarks/bench_11_task_channel_pipeline.skd`, `benchmarks/bench_12_systems_pipeline.skd`
- Time/Duration frontend/runtime: `tests/time_model.rs`, `tests/codegen_e2e.rs`, `benchmarks/bench_13_time_budget.skd`
- ByteSize frontend/runtime: `tests/byte_size_model.rs`, `benchmarks/bench_14_byte_size_budget.skd`
- Angle frontend/runtime: `tests/angle_model.rs`, `tests/codegen_e2e.rs`, `benchmarks/bench_15_angle_navigation.skd`
- Vector frontend/runtime: `tests/vector_model.rs`, `tests/codegen_e2e.rs`, `benchmarks/bench_16_vector_navigation.skd`
- Canvas frontend/runtime/showcase: `tests/canvas_model.rs`, `tests/showcase_programs.rs`, `tests/showcase_builds.rs`, `benchmarks/bench_17_canvas_palette.skd`
- File lifecycle/runtime/showcase: `tests/file_resource_model.rs`, `tests/analysis_facts.rs`, `benchmarks/bench_19_file_resource.skd`
- Transition surfaces and Char literals: `tests/transition_surfaces.rs`, `tests/codegen_e2e.rs`
- Multi-file/import graph and mutation-like negative e2e: `tools/skadi-cli/src/pipeline.rs` tests
- C ABI parser/semantic/codegen/formatter: `tests/c_abi_model.rs`; manifest/native compile-run: `tools/skadi-cli/tests/smoke.rs`

## 4. Synchronization rules

1. Keep `constant` as the only immutable-binding keyword; `fixed` and `const`
   remain ordinary identifiers rather than speculative reservations.
2. Keep this matrix synchronized with the [Test Coverage Matrix](test-coverage.md) after each feature merge.
