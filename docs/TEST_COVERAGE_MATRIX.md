# Матрица тестового покрытия (stable `v1.1` + experimental `v1.2`)

Дата: 2026-10-02
Ответственный слой: Skadi core

Этот файл фиксирует покрытие тестами для элементов языка в текущем Rust-прототипе.

## Причины ошибок: 2026-10-28

`error_details` проверяет именованные handler: parser/formatter, scope и readonly,
reason/when, user ErrorCode против совпадающих numeric/foreign statuses, nested
recovery, сохранность destination, EOF/UTF-8/path/OS errors, empty pop против OOM,
Memory create/place, Channel close/timeout и Task stop/timed wait. Capture/matches/
output проверяются с allocator-abort probe на размерах 1/64/1024 при O0/O2.
Две новые ErrorInfo/Reason формы подсвечиваются, имя failure не резервируется.
CLI `error_details` проверяет format/check/build/run/quick-run и frontend rejection;
`docs_current_examples` компилирует RU/EN примеры. Это targeted desktop checkpoint,
не новая embedded acceptance и не полный compiler test pass.

## UX checkpoint: 2026-10-17

| Контракт | Активные проверки |
|---|---|
| `output(List)` без копии/временного Text | `list_display`: вложенность, типы, Unicode/NUL, escaping, временные значения, порядок аргументов, write status; allocation probe на 1/64/1024 элементах при O0/O2 |
| Скрипт или единственный автоматический main | `entrypoint_contracts`: оба backend, смешивание и literal/constant initializers, сигнатура, прямые/recursive/task calls, одноимённый метод, exit status |
| `Memory.reset()` и обычный `.clear()` | `memory_reset_contracts`, `memory_clear_effects`, `memory_model_frontend`, `unicode_memory_regions`: parser/formatter, dispatch, migration hint, active child и stale values, повторное размещение, независимые копии |
| Официальный CLI и справка | CLI `core_ux_contracts`, `maintained_examples`; core `docs_current_examples`; пример `examples/list-output` |

Новые List/main/reset suites проходят native и ASan/UBSan в WSL. Это targeted
checkpoint, не заявление о полном прогоне всех тестов языка.

Наличие теста не означает полноту поведения. Отдельный
[аудит поведения](behavior-audit.md) разделяет проверку синтаксиса,
типов, lowering, результата, границ, времени жизни и сочетаний. Там же
зафиксированы 49 классов: KR-001..KR-049 исправлены последующими checkpoints.
Два KR-042
reproducers активны и проходят ASan/UBSan после scoped Text read protection.
Это не означает полноту поиска других ошибок.

`lifecycle_stress_audit` проверяет concurrent exact-once owned Message delivery,
blocking/retry sends, worker-local region reuse, grow/child/clear и cancellation
pending Text sends при O0/O2 на Native/ASan/TSan. Два ignored KR-048 tests
сохраняют исторические repro hidden Memory.clear; после fix они явно зелёные,
а обязательные active cases находятся в `memory_clear_effects`.
`numeric_range_audit` — ignored KR-049 direction predicates для конечных
Vec2/3/4 больших/малых масштабов; после stable norm fix repro зелёный, active
coverage — `unicode_vector_sources`. Исходные красные runs не включались в
counts успешных suites аудита. Результаты: `TYPE_COST_AUDIT_RU.md#lifecycle-2026-10-09`.

`contextual_literal_contracts` закрепляет типизированные field/function/method
и Canvas vector literals, original/formatted reproducer sources и O0/O2 native C.
`canvas_geometry_contracts` закрепляет checked geometry, single-blend outlines,
reference coverage и viewport-bounded budgets, включая большие radius/endpoints.
`io_snapshot_cost_contracts` проверяет one-snapshot fs.list/args при n=32/128/512
и независимость List от изменяемого argv storage. Эти budgets не являются
timing thresholds. В предыдущем checkpoint KR-046 был отдельным failing repro.
KR-046 теперь активен в `borrowed_method_contracts`: prototypes, view/edit/my
forwarding, recursive effects, constant guards и fallible signatures.
`channel_reject_cost_contracts` закрепляет native rejected/accepted costs,
lock contention и close/full transition cleanup. Historical green acceptance
предыдущего checkpoint не включала KR-046; текущие tests его проверяют.

`struct_cost_contracts` закрепляет subtree-only allocations/scans/copies при
n=32/128/512, fresh parameter/Task adoption, named-value independence, partial
OOM, region budgets, deep siblings, Task return/discard и активный Text reader.
Task counters thread-local; TLS worker budgets не являются общими racy counters.
Opt-in `struct_cost_report` сохраняет paired C/source/counters отдельно от
постоянных correctness/cost tests. Полный compiler suite этим не заменяется.

`text_metadata_contracts` закрепляет known value/view parameter и List slot
query budgets, iteration, guarded sibling mutation, independent view return,
first-NUL/binary capacity distinction, UTF-8 bytes и region/Path reuse.
Concat/join/slice known-input budgets оставляют только необходимые output copies.
KR-047 missing-element queries активны; paired `text_metadata_report` opt-in
хранит 24 configurations на фазу, не используется как timing threshold.

`temporary_frame_contracts` закрепляет отсутствие scalar/query frames,
одну запись Text reader, четыре для nested concat, три для small owning struct,
array/constructor budgets и отсутствие зависимости от несвязанной структуры
или текста, похожего на имя runtime helper. Report с GCC -fstack-usage и
отдельными counters/timings: `TEMPORARY_FRAME_COST_REPORT_RU.md`.

`text_index_conversion_contracts` закрепляет local/inferred Text index lowering,
cached binding/field length, replacement/edit, index side effects, все checked
conversion targets в fallible declarations и negative guards. Строковый проход
проверяется счётчиком strlen без зависимости от оптимизатора. KR-041 закрыт.

`slice_length_contracts` закрепляет cached-length slice для bindings/полей,
UTF-8 byte bounds, крайние i64 индексы, edit/замену, bounds side effects и OOM.
256 маленьких срезов из source на 4096 байт проверяются без source strlen при -O0;
temporaries и контейнерные элементы сохраняют scanning fallback.

`type_cost_contracts` добавляет operation counters для Text, scalar/text Lists,
Memory, Channel, struct snapshots и fixed-size domain types при 32/128/512,
O0/O2. Timing report целых программ запускается отдельно через SKADI_COST_REPORT.
Стоимость, измеренные quadratic paths и performance backlog описаны в
`TYPE_COST_AUDIT_RU.md`; это не проверка полного покрытия всех операций.

`type_cost_extended_report` (opt-in `SKADI_TYPE_AUDIT_REPORT=1`) расширяет
cost probes на Text argument/container queries, отказавшие Text sends,
nested field replacement, File.read_all, fs.list, Vec2 math и offscreen Canvas.
Task launch/wait измеряется отдельно без thread-unsafe counters. Пять
tracked reproducers в `docs/repros` выявляют KR-043..KR-045; это известные
открытые дефекты, не зелёные regression tests.

`list_text_cost_contracts` закрепляет linear construction/copy budgets до 4096
элементов, same-list set/push без snapshot allocation/strlen, Path/nested struct,
swap/growth/pop/copy, foreign-region lifetime, index evaluation order и OOM.
History lookup устранён; удержание заменённых snapshots пока не оптимизировано.

Уточнение 2026-10-08: heap history устранена в COST-04. Восемь
`list_reclamation_contracts` закрепляют bounded live/peak allocation count,
shared slots, reader deferral, Text/Path/struct pop/set, partial OOM rollback
и прежний region budget. `list_storage_report` сравнивает 40 конфигураций до/после
с отдельными counters и uninstrumented operation/total timings. Region reclaim
не заявляется; полный language suite не запускался.

`list_snapshot_lifetime_contracts` проверяет активные Text/Path arguments при
nested set/pop/OOM, shared slots и independent extraction/return. Исследование
reclamation обнаружило отдельный use-after-free KR-042 при whole-owner replacement.
Исходные позитивные guards сами по себе не закрывали этот дефект; исторический
отчёт: `LIST_SNAPSHOT_RECLAMATION_AUDIT_RU.md`. Фикс и новое покрытие описаны ниже.

Последующее исправление KR-042: `text_argument_lifetime_contracts` добавляет 22
сценариев scoped value lifetime для Text/Path, методов/struct fields, sibling
arguments/builtins/literals, iteration, return, OOM, NULL, many args и workers.
Оба reproducers теперь активны. Counter-тест не допускает eager payload-copy/
heap allocation на простое чтение; ASan/UBSan и отдельный TSan worker guard проверены.

`loop_cleanup_contracts` закрепляет cleanup при break/continue, сохранение
внешних owners и активного региона, вложенные place и worker-local regions.
Целевой ASan/UBSan-прогон с leak detection и отдельный TSan worker-прогон
прошли; это не закрывает прочие Text/List ownership-дефекты.

`indexed_text_failure_contracts` проверяет atomic snapshot OOM/retry,
edit forwarding, danger recovery, nested placements, move cleanup и Task join
boundary. KR-033 возвращён в активные fault/known-regression наборы.

`scalar_namespace_contracts` проверяет checksum на всех четырёх ширинах Int,
полные i64/u64 литералы и их границы, namespace функций/bindings/fields/methods,
qualified calls, external ABI и сохранение source names в debug probes.

`list_lifetime_contracts` проверяет lexical cleanup локальных List, передачу
результата функции, Text snapshots при выходе из контейнера, literal/borrowed
Text returns, placement recovery и worker-local cleanup. Политика копирования
List теперь зафиксирована отдельно; Text/Path payload самостоятельных структур
проверяется также в `payload_ownership_contracts`.

`list_copy_contracts` закрепляет independent-copy, allocator-preserving replacement,
value/view/edit parameters, methods, fresh-rvalue ownership, nested Text fields,
all fixed scalar families, nominal/vector elements, source region clear, OOM
atomicity и явный gate для неподдержанных nested containers. KR-023 активен;
KR-011 закрыт отдельным протоколом владения struct fields.

`factory_provenance_contracts` закрепляет result origin contracts, Memory
arguments/forwarding/methods, multiple possible regions, clear/reuse invalidation,
borrow guards и независимые heap snapshots. KR-040 reproducer активен;
это не завершение всего runtime Text/struct ownership слоя.

`text_assignment_contracts` закрепляет Text/Path replacement: literal/owned/
borrowed RHS, self-reference, inner scopes, value/view/edit parameters,
methods/forwarding, pop, File.read_all, Task/timed wait, allocator preservation,
factory provenance и atomic OOM. KR-008/031 активны.

`payload_ownership_contracts` закрепляет deep Text/Path snapshots в struct,
field replacement, value/view/edit parameters, methods, nested structs, pop,
iteration, Task capture/results, Channel ownership и abandoned messages.
Expression temporaries освобождаются на statement/condition boundary без GC;
проверяются nested calls, short-circuit, error unwinding, OOM и пять producers.
KR-007/011/018/024 активны; nested List fields по-прежнему gated, static ESP-IDF
и interrupts не допускают allocating message payloads.

Новые наборы `builtin_contracts`, `composition_contracts`, `method_contracts`
и `numeric_contracts` добавляют наблюдения результата на ordinary/`-O2`
сборках; `runtime_sanitizer_contracts` добавляет отдельный ASan/UBSan сценарий.
Каталог проверяется на полноту по 96 включённым builtins, а не по упоминанию
имён в тестовых файлах. Это минимальный порог, а не 100% coverage claim.

[Расширенный sanitizer audit](sanitizer-audit.md) выполнен в Ubuntu/WSL2:
ASan/UBSan active набор дал 40 passed / 4 failed из-за известных KR-018/019;
Task/Channel и расширенные concurrency/workflow проверки прошли под TSan.
`scripts/run_sanitizer_audit.sh` повторяет прогон, а `sanitizer_audit` проверяет
работоспособность detector на заведомых ошибках. Это opt-in аудит, не заявление
о полной sanitizer-clean поверхности языка.

Расширенный проход добавляет `audit_contracts`, `configured_numeric_audit`
и CLI `behavior_audit`: isolated builtins, ownership combinations,
formatter preservation, independent bit/Canvas oracles, bounded concurrency
stress, module diamond и пользовательские пути. Проверка codegen support
в тестовом helper совпадает с обязательным этапом официальной сборки.

Следующий проход добавляет `fault_contracts` и `workflow_audit`: управляемые
allocation/partial-I/O failures, сохранение List при неудачном realloc,
nested region recovery, cleanup File после move/return/return error,
одновременные producers/consumers, close/stop и отдельную C translation unit.
CLI проверяет восстановление после cyclic/missing imports, link failure и
отсутствующего компилятора. Наблюдатели тестовые; санитайзеры ими не заменяются.

`arithmetic_audit` добавляет 1728 независимых fixed-width boundary cases с
правильным результатом либо coded runtime failure. `startup_fault_audit`
проверяет пять construction failures до запуска worker; `scalar_composition_audit`
проверяет specialized integer extrema и single-evaluation math arguments.
Новый ordinary-if вариант KR-012 сохраняется отдельно от арифметического driver.

## 1. Что уже покрыто

- лексинг, токенизация и diagnostics
  - `tests/lexer_smoke.rs`
- core parser для statements и expressions
  - `tests/parser_smoke.rs`
  - включает: `new`, typed `new`, `if/else`, `while`, `for in`, `iterate ... as ...`,
    объявления функций, `danger fn`, `return`, `return error`, `when/is/else`, `label`,
    форму `struct`, `local fn/struct/label`, `hide`, канонический `returns`, qualified names,
    `on interrupt`, list literals, `push/pop-on-error`, indexing, calls и `break/continue/pass`
- semantic validation
  - `tests/semantic_smoke.rs`
  - включает: type mismatch, scope/redeclaration, use-before-def, arity/types calls,
    проверки связки `danger` + `on error`, правила `ErrorCode`, типизацию list/text,
    вывод типов для `for/iterate`, проверки text builtins (`len/contains/find/slice`),
    негативные проверки `on error` на не-danger builtins (`read/write/fs.list`),
    стилевые предупреждения (`iterate`, `Bool/Char`)
  - включает loop-context rules для `break/continue`
  - включает scope/visibility rules: запрет shadowing, локальные объявления, скрытые поля,
    qualified function/struct/ErrorCode references
- shape-проверки codegen
  - `tests/codegen_smoke.rs`
  - включает понижение control flow, `when`, runtime-вызовы для list/text,
    shape danger-call lowering, typed declarations
- интеграционные pipeline-тесты
  - `tests/language_programs.rs`
  - end-to-end через `lex -> parse -> semantic -> C generation` для многофичевых программ
  - включает compile-checked `examples/language/01_small_features.skd` для
    word operators, fixed-width values, List, struct/method и danger flow
- multi-file/import pipeline
  - `tools/skadi-cli/src/pipeline.rs` проверяет относительные path-imports, отсутствующие файлы и циклы
  - закреплены `SC-MOD-001`, `SC-MOD-002` и `SC-MOD-003`
  - покрыты direct-import-only visibility, public-symbol collisions, `local` isolation и
    `module.symbol` для функций, структур и вариантов `ErrorCode`
- e2e-тесты с C-компилятором
  - `tests/codegen_e2e.rs`
  - C output собирается, а binaries запускаются на representative programs
  - включает edge-сценарии для `Text`, пустой needle, `List` + `when`
  - включает UTF-8 smoke-сценарий с byte-semantics
  - включает compile/run-сценарий для math core
  - включает sanitizer-backed stress scenario (`ASan/UBSan`), когда toolchain поддерживает флаги
  - включает memory contract tie-in: отсутствие sanitizer-detected crashes/UB в текущей runtime allocation model
  - включает feature-mix scenarios (`struct+method`, `iterate/when`, `i++/i--`, `io/fs`)
  - включает negative compile e2e guard для известной semantic/codegen mismatch shape
- edge matrix conformance set
  - `tests/edge_matrix.rs`
  - включает:

    - numeric `List` coverage для семейств `i/u/f` (`8/16/32/64`) и `bool`
    - понижение `Path List` к text runtime helpers
    - extreme text index/slice shapes
    - UTF-8 text contract shape (byte-oriented `len/index/slice`)
    - negative builtin argument/type checks (`fs.join`, `write`, `args`)
    - обход списка структур и method calls
    - `danger` + `on error` + explicit `ErrorCode`
- math core coverage
  - semantic positive/negative checks для constants и numeric builtin typing
  - codegen shape checks для `math.h`, constants, interpolation, complete basic trigonometry, IEEE result checks и angle conversion
  - selection helpers закрепляют single-evaluation lowering для `min/max/clamp`
  - showcase coverage через `bench_09_math_navigation.skd` и `bench_10_v1_1_toolbox.skd`
- showcase coverage
  - compile-pipeline shape tests покрывают `bench_01..19`
  - native build suite подтверждает `Skadi -> C -> native exe` для `bench_01..19`
  - runtime showcase e2e покрывает:
    - CLI-driven subset `bench_01..05`
    - stable subset `bench_06..09`
    - dedicated full showcase `bench_10_v1_1_toolbox.skd`
    - concurrency showcase `bench_11_task_channel_pipeline.skd`
    - combined systems showcase `bench_12_systems_pipeline.skd`
    - time budget showcase `bench_13_time_budget.skd`
    - memory budget showcase `bench_14_byte_size_budget.skd`
    - angle navigation showcase `bench_15_angle_navigation.skd`
    - vector navigation showcase `bench_16_vector_navigation.skd`
    - headless Canvas palette showcase `bench_17_canvas_palette.skd`
    - fixed-width register showcase `bench_18_bit_registers.skd`
  - showcase fixtures лежат в `benchmarks/showcase-data/` и используются в script/e2e smoke-path
- experimental memory frontend coverage
  - `tests/memory_model_frontend.rs` проверяет parser/formatter/semantic/codegen
    contract для fixed/growing/child/root-static `Memory`, `place in`, `clear`,
    policy errors, escape rules и illegal `Memory` usage
  - `tests/memory_model_examples.rs` проверяет self-contained positive examples,
    segmented growth, child/static native runtime, большой canonical example,
    TLS isolation, style pitfalls и negative suite из `examples/memory/`
- experimental ownership-transfer coverage
  - `tests/canvas_model.rs` проверяет `move` parameter/call/return, use-after-
    move, partial branch move, loop rejection, factory native execution и
    `examples/ownership/01_move_canvas_factory.skd`
  - `tests/systems_contract_frontend.rs` закрепляет Channel/Window/Interrupt
    transfer и соответствующие C move/cleanup helpers
- experimental task/channel frontend coverage
  - `tests/task_model_frontend.rs` проверяет parser/semantic contract для `Task`,
    `run`, обычного/timed `wait`, `stop`, `stopping`, `Channel(T)`, `channel(N)`,
    blocking/timed `send` и `receive`
  - тот же suite проверяет ignored-run hard error, all-path lifecycle,
    task-safe boundaries и value-safe channel messages, включая запрет mutable `List`
  - memory suites проверяют TLS shape и native Win32/pthread isolation active regions
  - `tests/task_model_runtime.rs` проверяет native void и result-bearing tasks,
    typed arguments, scalar/struct/Text result transfer, обычный и timed join,
    `stop -> stopping -> wait`,
    bounded FIFO, backpressure, 1000-message producer/consumer stress, local owner
    cleanup и `SC-RT-312`
  - тот же suite проверяет cancellation task, заблокированной на пустом
    `receive` и полном `send`, сохранение буфера и открытого состояния Channel
  - тот же native suite закрепляет пять одновременно запущенных producers через
    bounded Channel и повторный `run -> wait` с новым handle внутри каждой
    итерации цикла
  - CLI smoke проверяет `check/build/run`, result-bearing task, cooperative stop и
    Channel официальным workflow
  - `tests/task_model_sanitizer.rs` является обязательным TSan gate при
    `SKADI_REQUIRE_TSAN=1`; dedicated CI job не позволяет silently skip проверку
    и использует `setarch x86_64 -R` для стабильного GCC TSan startup
  - native compiler matrix запускает systems project через Linux GCC/Clang и
    Windows MinGW/MSVC
  - `bench_12_systems_pipeline.skd` проверяет совместное использование thread-local
    Memory context и Task/Channel runtime
- experimental Time/Duration coverage
  - `tests/time_model.rs` проверяет `ns/us/ms/s/min/h`, overflow, formatter,
    nominal/scalar arithmetic, exact conversion, codegen shape и boundaries
  - `tests/codegen_e2e.rs` запускает monotonic measurement и blocking sleep/delay
  - `bench_13_time_budget.skd` входит в native showcase gate
- experimental ByteSize coverage
  - `tests/byte_size_model.rs` проверяет `b/kb/mb/gb/tb`, overflow, formatter,
    nominal/scalar arithmetic, exact conversion, dynamic Memory capacity и
    List/Task/Channel boundaries
  - codegen shape закрепляет non-positive runtime guard до `size_t` conversion
  - `bench_14_byte_size_budget.skd` входит в native showcase gate
- experimental Angle coverage
  - `tests/angle_model.rs` проверяет integer/fractional/finite literals,
    formatter, nominal and scalar arithmetic, conversions, invalid mixing,
    codegen и List/Task/Channel boundaries
  - `tests/codegen_e2e.rs` запускает math/range helpers, IEEE checks, extended
    units, angle arithmetic и trigonometry через native C
  - `bench_15_angle_navigation.skd` входит в native showcase gate
- experimental Vector coverage
  - `tests/vector_model.rs` проверяет точную construction shape, components, арифметику,
    builtins, negative dimension/type rules, formatter, codegen и List/Task/Channel boundaries
  - `tests/codegen_e2e.rs` запускает vector math и zero normalization через native C
  - `bench_16_vector_navigation.skd` входит в native showcase gate
- experimental Canvas coverage
  - `tests/canvas_text.rs`: bitmap text, scalar metrics, Cyrillic/Yo, explicit NUL,
    clipped alpha pixel oracle, scale/UTF-8 failures, no draw allocations,
    legacy/Unicode O0/O2, resource move/cleanup and Win32 example compilation
  - `tests/canvas_model.rs` проверяет constructors, палитру, drawing methods,
    resource/borrow negative rules и разделение headless/Window runtime
  - native headless scene закреплена deterministic framebuffer checksum
  - Win32 presenter shape и `gdi32` link flags проверяются без открытия окна в CI
  - `bench_17_canvas_palette.skd` входит в native showcase gate
- fixed-width integer and bit coverage
  - `tests/bit_model.rs` проверяет radix literals, все signed/unsigned widths,
    запрет platform `Int`, literal ranges, mixed-type errors, checked
    `as_i*/as_u* on error`, float conversion rules, wrapping builtins и
    compile-time index bounds
  - `tests/codegen_e2e.rs` закрепляет logical signed right shift, отсутствие
    truncation при conversion, checked integer overflow/division-by-zero,
    wrapping и native output
  - dynamic bounds используют runtime diagnostic `SC-RT-340`
  - invalid dynamic integer arithmetic использует runtime diagnostic
    `SC-RT-350`; literal zero divisor и negative integer exponent ловятся до C
  - `bench_18_bit_registers.skd` входит в showcase gate
- built-in File resource coverage
  - `tests/file_resource_model.rs` проверяет nominal `FileMode`, typed fallible
    open/read declaration, write/close calls, view restriction, use-after-close,
    container rejection, C shape и реальный native round trip
  - `tests/analysis_facts.rs` закрепляет generic create/borrow/close chain для TUI
  - `bench_19_file_resource.skd` входит в native showcase gate
- explicit `f64` coverage
  - parser сохраняет literal precision до semantic target selection
  - semantic tests отделяют диапазоны `Float/f32` и `f64`
  - codegen shape проверяет double helpers и `sqrt/pow` вместо `sqrtf/powf`
- bounded C ABI coverage
  - `tests/c_abi_model.rs` проверяет `external fn`, scalar type whitelist, `void`,
    `external danger fn`, status/out ABI, `view`/`edit Buffer(T)`, by-value
    `external struct`, opaque owning `external resource`, field-order layout,
    linear `view`/`edit`/`move`, typed danger declaration recovery, terminating
    handler, leak/copy/ignored-result diagnostics, запрет
    хранения/возврата buffer и task-entry, formatter и C prototypes
  - CLI unit tests закрепляют GCC/Clang и MSVC linker argument shape
  - `tools/skadi-cli/tests/smoke.rs` собирает и запускает manifest project с
    отдельным binding-модулем и реальным native C source

## 2. Что покрыто частично / что ещё требует углубления

- политика runtime для out-of-range indexing
  - зафиксирована для `v1` как fail-soft (`List` index -> `0`, `Text` index -> `'\0'`)
  - codegen contract tests проверяют форму вспомогательных runtime helpers
- transition surfaces
  - typed periodic `on interrupt` проходит semantic/codegen/host runtime;
    ESP-IDF shape test закрепляет hardware GPTimer и ISR-safe `try_send`
  - compound assignments проверяются от parser desugaring до C lowering
  - legacy typed returns принимаются с warning и formatter переводит их в `returns`
  - legacy C-style `for` сохраняет parser/formatter coverage, но имеет обязательный negative semantic gate `SC-SEM-040`
  - ASCII `Char` literals/escapes, invalid forms, typed List и native execution покрыты
  - untyped scalar declarations получают корректный C type; composite declarations без типа отклоняются с `SC-SEM-020`
  - GPIO/прочие platform interrupt sources и hardware execution остаются TODO
- task/channel backend/runtime
  - void и `Task(T)` run/wait, `stop`, `stopping`, bounded Channel и cancellation
    blocking `send/receive` реализованы через Win32/pthread backend
  - `send_for/receive_for`, timed Task wait, `timed_out` и
    success/close/stop/timeout precedence покрыты native e2e
  - `tests/embedded_codegen.rs` закрепляет direct FreeRTOS Task/Queue backend без
    pthread, а CLI smoke проверяет staging ESP-IDF project; реальный SDK build и
    hardware execution остаются TODO
  - `select` и task groups остаются TODO
- structured analysis foundation
  - `tests/analysis_facts.rs` закрепляет task-aware blocking/timed Channel facts,
    timed Task wait, explainable incomplete `when` и subject-linked lifecycle chains
  - CLI action pipeline передаёт facts в TUI Diagnostics / Analysis view,
    а Lifecycle workspace показывает typed subjects и source-order timeline
  - `skadi analyze --json` покрыт success/failure smoke и закрепляет схему
    `skadi.analysis.v1`, IDs, source anchors и subject kinds
- debugger foundation
  - codegen-тест закрепляет `SK-STMT` IDs и generated C ranges
  - codegen-тест проверяет, что probes включаются только для debug build
  - module pipeline проверяет source origin для entry и imported `.skd`
  - CLI build smoke проверяет sidecar `skadi.debug-map.v1`
  - CLI smoke запускает breakpoint по `.skd`, затем `step` и `continue`
- module ergonomics
  - относительный path-import и правила видимости покрыты полноценно
  - path import aliases и локальные package imports через `[dependencies]`
    реализованы; проверяются package-root confinement, неизвестное имя, TUI
    preservation и CLI `check/run` smoke
  - Git/registry resolver, transitive dependencies, lock-файл и re-export остаются TODO
- C ABI
  - fixed scalar declarations, typed call-scoped buffers, by-value structs,
    opaque owning handles и `[native]` sources/libraries реализованы
  - raw pointers, callbacks, custom/packed struct layout, borrowed handles с
    внешним lifetime и remote package/library resolver остаются следующими FFI slices

## 3. Политика для новых фич

Для каждой новой реализованной фичи нужно добавлять:

1. parser test (`parser_smoke`)
2. semantic positive + negative tests (`semantic_smoke`)
3. codegen shape check (`codegen_smoke`)
4. хотя бы один integration scenario (`language_programs` или `codegen_e2e`)

## 4. Инварианты codegen (golden-lite)

Критические маркеры понижения проверяются напрямую в тестах как устойчивые фрагменты, а не как полные snapshot-файлы:

- маркеры `when -> if / else if` (`__when_tmp_*`)
- форма понижения `danger fn` + `on error` (`fn(..., *out)` и `if (call(...) != 0)`)
- runtime hooks для `List/Text/fs/io`
- понижение только statement-level `i++/i--` (`i += 1;` / `i -= 1;`)
