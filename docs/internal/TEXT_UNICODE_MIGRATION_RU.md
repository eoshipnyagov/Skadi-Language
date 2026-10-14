# Миграция Unicode Text: технический checkpoint

Первый checkpoint: 2026-10-09. Обновление: 2026-10-11.
Статус: Unicode-фундамент и минимальный Symbol реализованы; отделена semantic
identity Path. Owned Text carrier подключен к Memory runtime; добавлен временный
source-level ABI slice для expressions/parameters/returns. Default CLI lowering прежний.
Последующее решение пользователя: CLI уже переключен на новый backend с явными
unsupported gates; прежние checkpoints ниже описывают состояние до переключения.
Контракт: [проект Text/Symbol](../TEXT_UNICODE_CONTRACT_DRAFT_RU.md).

## Выполненный первый slice

- Внутренний Rust-модуль `src/unicode.rs`: checked Unicode scalar, UTF-8 validation,
  byte/scalar lengths, ASCII fast path, sparse checkpoints и нормализованные срезы.
- Подготовленные C helper-ы `src/codegen/unicode_runtime.c`: measure/encode/decode,
  caller-owned checkpoint storage, checked index и slice bounds.
- Signed/unsigned индексы проверяются до приведения; большие unsigned границы
  срезов не превращаются в отрицательные. Неверный индекс не возвращает NUL.
- ASCII и не-ASCII до 64 символов обходятся без выделения индексной таблицы.
  Нулевая checkpoint-точка не хранится; нет лишней конечной точки.
- NUL является обычными данными. Не используются strlen, malloc или free
  в C helper-ах; срок жизни данных и индексной памяти принадлежит caller.
- Ошибки представлены внутренними structs/enums, не строками; commit результатов
  выполняется после успеха. Это еще не каталог пользовательских SC diagnostics.

На первом checkpoint Rust-модуль был private и не вызывался основной компиляцией,
а C source не включался в emitted runtime. Сам этот первый slice не добавлял
public тип или новое поведение. Ниже описано последующее подключение Symbol.
`ValidatedText` является внутренним borrowed Rust view, не обещанием публичных
substring views. `sk_utf8_bind_validated` принимает только metadata того же
валидированного неизменяемого буфера; native caller отвечает за эту предпосылку.

## Проверки

Windows:

```sh
cargo test -p skadi-compiler --lib unicode::tests
cargo test -p skadi-compiler --test unicode_foundation
cargo clippy -p skadi-compiler --lib --test unicode_foundation -- -D warnings
```

Шесть Rust unit tests и один параметризованный native test прошли.
Native test выполняется с GCC при O0 и O2, с `-Wall -Wextra -Werror`.
Для обязательного native исполнения следует задать `SKADI_REQUIRE_NATIVE_TESTS=1`.

Проверены весь диапазон scalar value, суррогаты и значения вне Unicode,
каноническое encode/decode, invalid/truncated UTF-8 и byte offset ошибки,
границы ширин 1/2/3/4, empty/NUL, ASCII и mixed текст,
размеры 0/1/63/64/65/127/128/129/4096, checkpoint offsets и bounded reads.
Все C scalar/index/slice результаты сравниваются с независимым Rust oracle.
Отдельно проверены отсутствие commit при ошибке, нехватка caller index storage,
negative/huge signed/unsigned индексы и смешанные границы slice.

Linux/WSL: Rust unit checks и native C test прошли; C дополнительно проверен
с ASan/UBSan и leak detection. Аллокации внутри helper source запрещены
компиляционным тестовым guard. Rust try_reserve failure представлен в API,
но настоящий системный OOM Rust allocator этим проходом не инъецировался.

Санитайзеры C не означают, что Rust binary собран с sanitizer instrumentation.
Это проверки внутреннего фундамента, не полный frontend/CLI/Skadi e2e gate.
Полный тест языка и CLI suite в этом slice не запускались.

## Минимальный Symbol: checkpoint 2026-10-10

Поддержаны declarations/assignment/constant, value/view/edit параметры,
returns и fallible calls, comparisons и UTF-8 output, обычный Symbol List,
struct fields/методы/вложенные constructors, when, Task(Symbol) и Channel(Symbol).
Элемент занимает 32 бита; нет Text snapshot на каждый символ. List использует
скалярное u32 хранение внутри, но семантически остается отдельным Symbol List.

Контекстный литерал проверяется после разбора escapes: только один scalar value.
Сам литерал по умолчанию остается Text; Symbol-контекст получает compile-time
UINT32_C, без создания runtime строки. Text variable, Char и числа не приводятся
автоматически. Empty/multi-scalar, surrogate и неверные UTF-8 byte escapes
отклоняются с SC-SEM-020. Symbol не становится числовым типом для arithmetic/bitwise.
Имя типа нельзя затенить struct/label/tag; это type namespace rule, не новый
полностью зарезервированный lexer keyword. Форматирование сохраняет литералы.

```skadi
fn echo(Symbol value) returns Symbol { return value }
new Symbol letter = "Я"
new Symbol copied = echo("中")
output(letter, copied)
```

Output кодирует скаляр в локальные четыре байта и пишет известную длину,
включая NUL, без промежуточного Text. Подготовленные Unicode C helpers теперь
эмитятся только для программ с Symbol; старый Text ими пока не обрабатывается.
Неверный native Symbol диагностируется SC-RT-352; чтение Symbol List вне границ
дает SC-RT-353, не NUL-заглушку. Старые List/read/Text boundaries не переключены
этим slice; общий rollout выполняется вместе с Text migration.
Public C ABI Symbol не расширен: используйте уже существующие ABI fixed types.

Проверки: 13 Symbol tests, включая кодген и native execution на Windows/GCC,
Linux/GCC с ASan/UBSan; 7 Unicode unit tests; 153 parser/semantic/codegen smoke
и native Unicode foundation test. Clippy без warnings. Full language suite
не запускался. Нативные тесты проверяют точные UTF-8/NUL bytes, independent
copy, checked index domain, failed danger call без commit и formatter roundtrip.

Не включены Symbol conversion builtins из полного draft: symbol_code,
symbol_from_code, symbol_from_text, symbol_text. Не включены whole-text
conversions symbols/text_from_symbols, новый byte_len и символьные Text операции.
Это source checkpoint, не новая установленная версия skadi-cli/VS Code extension.

## Path identity и owned Text carrier: checkpoint 2026-10-10

Semantic analysis теперь различает `ValueType::Path` и `ValueType::Text`.
Правила provenance, регионов, view/edit, Task payload и List элементов учитывают
Path явно. Проверка фабрики Path с последующим Memory.clear подтверждает,
что разделение не потеряло защиту от использования после очистки региона.

Это еще не полный переход Path на независимое физическое представление:
существующий C lowering и Path List остаются на byte-string helpers.
В semantic analysis оставлен явный временный мост совместимости Text/Path,
включая присваивания и существующие byte-string builtins. Он сохраняет текущие
программы до общего rollout; не является разрешением обходить будущую проверку
UTF-8 при преобразовании Path в строгий Text. OS-имена и Path по-прежнему
не объявляются Unicode-текстом автоматически.

На этом этапе был подготовлен `src/codegen/unicode_text_runtime.c`: тогда он
еще не эмитился компилятором и проверялся отдельным native harness. Модель хранения:

- handle содержит один указатель, metadata принадлежит backing block;
- одно выделение содержит header, native-sized sparse checkpoints, UTF-8 bytes
  и служебный терминатор; встроенный NUL не обрезает значение;
- пустое значение не выделяет память; внутренний immutable view не копирует данные;
- создание проверяет UTF-8 и строит metadata/index; clone копирует сохраненные
  metadata/index/data без повторной валидации;
- clone и move явные; повторный drop безопасен, tracing GC/refcount не добавлены;
- неверный UTF-8, overflow, OOM и смена allocator при замене не меняют target;
  старый block освобождается только после успешного создания нового.

Внутренний C handle имеет одного владельца: raw struct copy вместо clone/move
недопустим. Это правило backend, не замена пользовательской семантики копирования
Text на линейную. Allocator callbacks и context должны жить дольше выделенных
блоков; allocate должен обеспечивать необходимое выравнивание. Проверки
allocator compatibility сравнивают context и callbacks непустого target.
Пустой handle не хранит allocator binding: его регион и допустимость adoption
должен обеспечить вызывающий lowering, в том числе при move.

Связь этих callbacks с реальным Memory runtime, reader guards, escape/adoption
и error unwind еще не подключена. Старые Text bindings, arguments, returns,
List/struct slots, Task/Channel и I/O продолжают использовать прежний carrier.
Нельзя применять к ним символьный API лишь потому, что внутренний block готов.

Проверки этого checkpoint:

```sh
cargo test -p skadi-compiler --lib path_identity_tests
cargo test -p skadi-compiler --test path_separation --test unicode_text_carrier
cargo clippy -p skadi-compiler --lib --test path_separation --test unicode_text_carrier -- -D warnings
```

Один unit test, два Path e2e и один параметризованный carrier test прошли.
Carrier проверяется при O0/O2 с `-Wall -Wextra -Werror`, инъекцией OOM,
счетчиками allocation/live bytes, independent clone, self-copy/move,
allocator mismatch, invalid UTF-8 и overflow. Проверены NUL и checkpoint edges
на размерах 0..130: одно выделение на непустое значение, ноль при чтении,
нулевые live allocations после освобождения. Path/carrier native tests также
прошли Linux/WSL ASan/UBSan с leak detection.

Отдельно прошел 201 regression test: semantic/codegen smoke, Symbol core,
memory model frontend, Text argument lifetime и Text assignment contracts.
Clippy без warnings. Full language/CLI suite не запускался; эти проверки
не заменяют будущий gate после подключения carrier и замеры whole-program cost.

## Подключение Memory и carrier plumbing: следующий checkpoint 2026-10-10

Codegen теперь включает общий Unicode codec ровно один раз для Symbol/Memory
и эмитит owned carrier с адаптерами к настоящим `sk_alloc_bytes_in`/`sk_free_text`.
Чистый скалярный код без этих runtime не получает Unicode Text helpers.
Новый слой находится в `src/codegen/unicode_text_memory.c`,
`unicode_text_operations.c`, `unicode_text_channel.c`; точка эмиссии —
`src/codegen/unicode_texts.rs`.

**Граница готовности:** это подключенный внутренний runtime, не завершенный
переезд Skadi Text. Старые AST lowering, signatures, Text List/struct layout,
Task trampolines, builtin dispatch и I/O producers еще используют прежние
представления. Native harness берет настоящий generated runtime и вызывает
новые helpers напрямую. Он не подменяет Skadi e2e после будущего переключения.
Пользовательские len/index/slice/I/O пока сохраняют байтовый контракт.

Реализовано и проверено:

- `SkUnicodeTextBinding` отдельно хранит allocator/region, включая пустое значение;
  смена региона не происходит скрытно при adoption;
- same-region fresh result переносится без копии; cross-region transfer сначала
  создает самостоятельный payload, затем освобождает source;
- региональная cleanup не читает backing block, даже после clear/destroy и
  освобождения growth chunks; отдельный drop не возвращает место bump allocator;
- временный reader guard привязан к backing allocation; освобождение heap block
  откладывается существующим lexical guard до последнего читателя, без нового GC;
- value parameter читает guarded immutable snapshot без allocation до rebinding;
  возврат borrowed параметра копирует значение, не отдает чужого владельца;
- внутренний List хранит pointer-sized Text slots; push/set/copy/pop сохраняют
  metadata и атомарность target, включая отказ reserve после успешной копии payload;
- проверена transactional копия нескольких полей с очисткой частичного результата;
  генератор Skadi struct helpers еще не перенесен;
- Task capture/result и Channel payload используют самостоятельные heap snapshots,
  не зависящие от срока жизни исходного Memory;
- try_send на уже полном/закрытом канале не создает snapshot; ошибка публикации
  освобождает копию, destroy освобождает оставшиеся queued значения;
- concat использует metadata входов и одно result allocation, slice строит
  самостоятельный payload с собственными checkpoints, без полного обхода префикса;
- iteration идет последовательным UTF-8 cursor; compare учитывает NUL;
  подготовлены внутренние Symbol/Text conversions, но не public builtin dispatch;
- length-aware read/write сохраняют NUL и валидируют входной UTF-8;
  streaming read не зависит от seek и прежнего ограничения строки 4096 байт;
- byte length ограничивается положительным диапазоном выбранного Int профиля
  (8/16/32/64) и size_t, а не только шириной host allocator.

Для read ошибка сохраняет target, но не откатывает уже прочитанный поток и bump
allocations. Для receive сообщение уже извлечено из очереди до переноса в регион:
если эта копия отказывает, snapshot освобождается, target сохранен, сообщение не
возвращается в очередь. Timeout/closed без сообщения target не меняют.
Это явные внутренние cleanup правила; переход public I/O на fallible API впереди.

На этом checkpoint внутренняя List copy создавала независимые payloads.
Следующий cost pass ниже устраняет повторное копирование внутри одного allocator.
Уточнение: прежний byte-string List copy тоже копирует данные; старый sharing
работает в отдельных known-slot операциях. Profile bounds, header/checkpoint overhead,
scratch growth и whole-program cost должны войти в последующий gate.
Streaming scratch в этом слое имеет блок 4096 байт на стеке; embedded stack
policy следует согласовать с профилем перед включением соответствующего I/O.

Проверки: 13 focused tests в `tests/unicode_text_memory.rs`, Windows/GCC O0/O2;
Linux/WSL GCC с ASan/UBSan и leak detection. Они включают пять настоящих потоков,
канал, guard nesting, Memory growth/clear, injection OOM, частичные копии,
UTF-8 символ на границе I/O chunk и все Int widths. На размерах
0/1/63/64/65/127/128/129/4096/65536 проверены одно result allocation,
нулевые read allocations, <=64 decoding steps на индекс и независимость slice.
Heap allocations проверяются на нулевой остаток после cleanup.

Также прошли Unicode foundation/carrier native tests, Clippy без warnings
и 212 existing regression tests: semantic/codegen smoke, Path separation,
Symbol core, payload ownership, List Text cost, Text assignment/argument lifetime.
Full language/CLI suite не запускался. Счетчики/параметризованные размеры —
correctness/cost shape checks, не before/after timing benchmark готового языка.

## Immutable List storage reuse: cost checkpoint 2026-10-10

Добавлен `src/codegen/unicode_text_slots.c`: heap slots удерживают immutable
backing со scoped owning references, атомарными при task/interrupt runtime.
Обычная Text clone остается самостоятельной копией. В одном Memory region
immutable payload переиспользуется без refcount; cross-region/heap перенос
сохраняет копирование. Массив слотов каждого List остается самостоятельным.
Cleanup корректна при pop/adoption, guard nesting, reserve OOM и retired/saturated
refcount; нет возрождения block, которому уже назначена deferred free.

Сопоставление с `8874280`: восемь копий 1024 строк по 4096 UTF-8 байт теперь
дают 8 allocation requests вместо 8200; memcpy bytes снижаются с 35594240 до 0.
Это счетчики clone/free цикла, не обещание нулевой стоимости и не скорость всего
языка. В первоначальном heap slot появился native counter; весь overhead и
методика описаны в [cost report](TEXT_UNICODE_LIST_COST_RU.md).

Прошли 18 focused tests Windows O0/O2 и Linux ASan/UBSan, отдельный TSan с пятью
tasks, before/after reports на Windows/Linux и Clippy. Existing frontend lowering
не переключен: тесты новых carriers используют настоящий runtime через C harness.

## Source expressions и function ABI: checkpoint 2026-10-10

Development entry `transpile_unicode_carrier_slice` теперь генерирует новый
carrier непосредственно из проверенного Skadi AST, не из handwritten C test.
Перенесены Text declarations/rebinding, value/view/edit parameters, ordinary
returns, concat/len/output, basic Int/Bool control flow и dynamic placement.
Неперенесенные формы дают явный gate, не смешиваются со старым представлением.
Статические literal blocks уже содержат metadata/offsets; read-only calls не
аллоцируют, nested OOM проходит status/out ABI и очищает caller/callee.

Default CLI не включен; len в development slice пока байтовый, как в frontend.
Полные границы и внутренние правила: [source/ABI slice](TEXT_UNICODE_SOURCE_ABI_RU.md).
Source tests: 10 focused cases Windows O0/O2 и Linux ASan/UBSan, включая NUL bytes,
snapshot-before-edit, early return/placement restoration, запрет allocator при
readonly calls, long literal offsets, profile bounds и injected nested OOM.

## Source Text List и recursive fields: checkpoint 2026-10-10

Development source slice расширен на Text List literals/copies/push/len/index/index
assignment, ordinary value/view/edit parameters/results и plain struct fields.
Struct layout поддерживает Text, Text List, Int, Bool и вложенные records;
methods/resource/external/local forms пока gated. Это не добавление chained field
syntax поверх parser и не поддержка всех List element types.

Caller snapshots контейнеров создаются до subsequent arguments и передаются
callee только непосредственно перед вызовом. Recursive record copy транзакционна:
частичный отказ очищает fresh fields, сохраняя target. Same-region take не
аллоцирует, cross-region take сначала копирует. List index держит scoped payload
reader; RHS с replacement/growth не оставляет stale storage pointer.

В `tests/unicode_container_lowering.rs` 14 targeted tests: sorting и value semantics,
nested records/List fields, NUL, Memory clear, evaluation order, bounds, compound
OOM sweep, unchanged target при partial copy, no-allocation take и readonly reads.
Windows O0/O2 и Linux ASan/UBSan green, Clippy без warnings. Также проверены 10
прежних source/ABI tests, 18 Memory/carrier tests, 177 frontend/codegen/Symbol
regressions и семь Unicode units. Full suite не запускался.

Default CLI/production Text по-прежнему byte-oriented; development len(Text)
пока byte length. User-facing Unicode switch остается общим gate, не частичным.

## Source control flow и List pop: checkpoint 2026-10-10

Добавлены Text List iterate/as (и alias for/in), loop, break/continue, Int
increment/decrement и Bool short-circuit. Collection expression вычисляется один
раз; переменная-список остается live, а текущий элемент защищен iterator reader.
Loop cleanup учитывает границы вложенных scopes и восстанавливает placement при
continue/break, не освобождая внешние loop owners раньше времени.

Assignment из `list.pop() on error` использует carrier helper напрямую.
Empty/copy failure сохраняют обе стороны; same-region pop передает owner,
cross-region сначала копирует. Typed declaration из pop не добавлена, общий
danger и placement recovery пока gated, как и iteration самого Text.

14 новых focused tests проверяют function result collections, early returns,
handler exits, item lifetime после replacement/pop, shadowing, short-circuit,
injected OOM и unwind всех readers/placement. Cost checks: readonly iterate
0/1/64/1024 элементов без carrier allocation/strlen; live allocations pop/push
ограничены четырьмя на 32/4096 обновлениях. Windows O0/O2, Linux ASan/UBSan и
Clippy проходят; прежние source/container suites также green. Full suite не запускался.

CLI/default lowering и публичные byte/scalar boundaries не переключены.

## Source danger/ErrorCode и placement recovery: checkpoint 2026-10-10

Подключены user-defined danger functions, return error и top-level ErrorCode;
assignment/call с on error и typed declarations с terminating handler. Fresh
declaration сохраняет allocator результата, assignment — allocator назначения.
Failure поздней copy после успешного вызова сохраняет target и входит в handler.
Ignored owned results освобождаются; edit effects не откатываются всей транзакцией.

Internal bool/out ABI дополнен thread-local failure kind/int64 code. Allocation
failure, explicit user error, bounds и fatal unhandled placement различаются;
unwind сохраняет новую failure metadata через cleanup enclosing scopes. Bounds
не маскируется повторным memory diagnostic и не ловится обычным handler.

Placement recovery очищает созданные locals/readers и возвращает parent allocator
до запуска handler, включая OOM из обычной функции. Ошибка handler передается
наружу. Failed flag сбрасывается на входе/recovery, но bump offset не откатывается.
Without-handler placement сохраняет fatal behavior с unwind caller owners.

14 new focused tests Windows O0/O2 и Linux ASan/UBSan проходят вместе с прежними
38 source/container/control-flow cases. Проверены OOM sweep, поздний copy failure,
вложенные handlers/placements, exact parsed i64 discriminants, NUL и zero-status
legacy compatibility. Clippy без warnings; full language/CLI suite не запускался.
Numeric fatal runtime и parser syntax discriminants не изменены.

Новый путь по-прежнему development-only. Остальные fallible builtins, Memory
declaration recovery, methods и payload/I/O source lowering еще не подключены.

## Source read/input и Path: checkpoint 2026-10-11

Исторический checkpoint ниже. С 2026-10-14 default Unicode write требует
on error и не возвращает значения; см. [текущий I/O контракт](TEXT_UNICODE_SOURCE_IO_RU.md).

Подключены checked read/input с on error и binary length-aware write с прежним
Int status. Invalid UTF-8/EOF/I/O/profile errors не превращаются в пустой успех;
failure сохраняет target. Read закрывает файл до commit, input принимает длинные
строки и отличает empty line от EOF. Bytes после NUL не теряются.

Path имеет собственный opaque byte carrier, literals/signatures/fields и guards.
Implicit Text-variable/Path conversion закрыта только в development semantic policy;
default bridge пока сохранен. POSIX opaque names принимаются без Unicode-invariant,
Windows использует UTF-8-to-UTF-16 boundary/_wfopen. Embedded NUL отвергается до
открытия/truncate. Lossless Windows surrogate paths пока не обещаются.

Private scoped semantic policy изолирована между анализами/потоками и восстанавливает
default mode после ошибки; CLI не получил отдельного experimental flag. Args/fs.list
уже classified fallible в этой policy, но source lowering еще gated. File methods,
Path List/fs.join и scalar API остаются впереди.

13 new tests Windows O0/O2, 14 Linux ASan/UBSan (POSIX-only opaque name), прежние
52 source checks и Clippy green. Проверены UTF-8/NUL files, 10004-byte input,
empty/EOF/CRLF/Ctrl-Z, профили, OOM sweep, validation counter, scoped policy и
запрет Memory.clear при живом региональном результате. Interactive Windows console
acceptance и full suite еще не выполнены. [Подробности](TEXT_UNICODE_SOURCE_IO_RU.md).

## Source args/fs.list и Path List: checkpoint 2026-10-11

Пользователь уточнил домены: args остается Text List, fs.list возвращает Path List,
fs.join — Path. Перечисление сохраняет имена относительно directory и произвольные
POSIX bytes, не создает invalid Text. Source lowering реализует checked args/fs.list,
join и is_dir; Path List literals/signatures/fields/iteration/copy/pop тоже подключены.

Windows использует wide command line и directory APIs с явной кодировочной boundary;
ANSI argv больше не является Unicode-источником нового пути. Partial invalid/allocation/
I/O/profile failure не коммитит target, все handles/results очищаются. Новая argc/argv
entry включается только при args; ordinary user main signature не меняется.

14 new tests Windows O0/O2, 16 Linux ASan/UBSan проверяют Unicode/quotes/raw names,
join -> is_dir/read, repeated snapshots, Path List ownership, OOM sweep, i8 limits
и no-allocation view reads. Clippy и прежние source gates green. Default backend/
публичная справка не переключены; full suite не запускался. [Scope](TEXT_UNICODE_FILESYSTEM_RU.md).

## Source File resources: checkpoint 2026-10-11

Подключены fs.open/FileMode и File.read_all/write/close, owning declarations,
move parameters/results и view/edit borrows. File descriptor не принадлежит
Text region и не копируется. Cleanup передает/закрывает handle ровно один раз,
включая failure позднего argument evaluation, callee error и loop exits.

Read_all сохраняет контракт чтения от начала файла на каждом вызове; checked
UTF-8 validation выполняется один раз перед commit. Write использует явную длину
Text, сохраняет NUL и проверяет fflush. Ошибка close оставляет handle detached.
Read/OOM/profile failure сохраняет Text target; Path payload в File.write
отвергается только в закрытой Unicode policy, не меняет default semantic bridge.

13 new Windows O0/O2 tests и 14 Linux ASan/UBSan с leak detection проходят.
Добавлены native handle counters вместе с heap/readers/placement/failure guards,
частичный stream failure, allocation sweep, validation counter, opaque POSIX
filename и region copy после clear. Прежние 79 Windows source checks, I/O/
filesystem sanitizer gates и 183 existing parser/semantic/codegen/Symbol/File
checks green; Clippy без warnings. Full language/CLI suite не запускался.
[Контракт и ограничения](TEXT_UNICODE_FILE_RESOURCES_RU.md).

## Source struct methods: checkpoint 2026-10-11

Обычные структуры получили methods на новом carrier. После semantic/layout checks
методы используют тот же function ABI с borrowed my receiver; существующий
receiver effects анализ выбирает const/mutable pointer. Подключены self calls,
recursion, value/view/edit parameters, Text/List/Path/record results и danger recovery.

Receiver не копируется ради вызова. Readonly metadata method не сканирует Text и
не аллоцирует; value result поля по-прежнему может копировать payload. Snapshot
Text argument переживает late receiver edit. Cross-region field copy failure
сохраняет поле, destination failure не откатывает успешно выполненные receiver edits.

17 focused tests Windows O0/O2 и Linux ASan/UBSan/leak detection green, включая
allocation sweep nested methods, regional field failure, formatter/escaped names,
hidden fields, File borrow forwarding и Path List expression inference. C compilation
проверяет qualifiers/prototypes/pointer types. Прежние 92 source checks и 169
parser/semantic/codegen/borrowed-method checks green; Clippy без warnings.
Full language/CLI suite не запускался; публичный byte/scalar API не переключен.
[Контракт и границы](TEXT_UNICODE_RECORD_METHODS_RU.md).

## Source Channel(Text): checkpoint 2026-10-11

Подключены Text queue snapshots, blocking/timed send/receive, try_send, close,
borrowed capabilities и owning move parameters/results. Используется прежний
synchronization runtime, без новой queue model. Constructor failures unwind owners
до fatal diagnostic; publication failure освобождает неподтвержденный snapshot.

UTF-8/NUL/metadata сохраняются без strlen/revalidation. Heap receive принимает
payload owner, regional receive копирует и сохраняет target при failure. Такой
failure не возвращает уже извлеченное сообщение в очередь. Source restrictions
на region payload/ownership не расширены. Timeout state scoped к handler; nested
calls/recovery/return восстанавливают его без стирания успешной обычной операцией.

15 focused tests Windows O0/O2 и Linux ASan/UBSan green, включая real blocked-send
cancellation probe. Еще 18 native Memory checks, прежние 109 Windows source cases,
70 Task frontend/codegen checks и четыре channel reject/cost tests green; Clippy чистый.
Legacy race injection исправлен адресно, чтобы не смешивать payload ABI helpers.
Full suite/CLI rollout не запускались. Source Task остается gated.
[Scope, стоимость и гарантии](TEXT_UNICODE_CHANNELS_RU.md).

## Canvas bitmap text: checkpoint 2026-10-11

Canvas checkpoint 2026-10-11: software Canvas и базовый Window presenter подключены
к Unicode source lowering. `text`/`measure_text` читают guarded Unicode Text
argument с явной длиной, включая NUL; обход идет по scalar value через общий codec.
Добавлены Color/Rect/Vec2, нужные Float expressions, Canvas/Window move/borrow
adapters и recovery закрытого Window. Это отдельное расширение visual surface;
индексация/итерация Text и остальные gated типы этим checkpoint не меняются.
Window/Input snapshots остаются gated. Проверки: `tests/canvas_text.rs`,
O0/O2, включая no-allocation draw, pixel oracle, Text lifetime и resource cleanup;
CLI `check/build` для `examples/canvas-text/`, headless `quick-run`.

## Дальше

Source Task checkpoint: run/wait/stop/timed wait, independent Text/Path/record
captures/results, cleanup active tasks на unexpected failure и named Channel
lifetime leases подключены к default CLI. Добавлены 18 checks и CLI smoke пяти
workers; semantic gap Task alias declaration закрыт. Worker error не маскируется
под timeout: SC-RT-307 после join/cleanup. [Контракт](TEXT_UNICODE_TASKS_RU.md).

CLI default уже переключен до общего release gate по осознанному решению
пользователя: язык в разработке, legacy fallback не нужен. Проверяются actual
check/build/run/quick-run, imports/aliases, UTF-8/NUL file roundtrip, new template
и explicit unsupported diagnostics. Debug map/probes пока недоступны.
[Пользовательский статус](../SKADI_UNICODE_ROLLOUT_RU.md).
Подключение согласовано с завершенным Canvas text slice: Float/Vec2/Color/Rect,
software Canvas и desktop Window сохранены. CLI gates проверяются также на
Canvas text/measure_text; неподдержанные fixed numeric/Task forms не fallback.

1. Минимальный Symbol уже подключен; его conversions добавляются отдельным slice
   после проектирования Text carrier.
2. Завершить remaining List types/builtin methods, остальные fallible builtins,
   остальные Task/Channel payload/entry forms и target/debug gates.
   Bindings/signatures, Text/Path List, ordinary struct fields/methods, File, Channel(Text),
   Memory adapter и guards уже проверены сквозными source tests. Завершить отделение Path
   в остальных lowering surfaces и убрать временный мост там, где необходима checked UTF-8 boundary.
3. Len/index/slice/iteration/find/contains уже переключены единым scalar API,
   byte_len читает bytes. Search не копирует Text и не сканирует prefix для каждого кандидата.
4. Split уже подключен. Добавить join/replace и checked conversions; выполнить combined
   correctness/OOM/sanitizer/cost gates и обновить пользовательские docs/tooling.

Char List, u8 List, Memory и existing Buffer(T) boundary не изменены.
Обычные фиксированные массивы и бинарный File API этим checkpoint не добавлены.

## Scalar source API: checkpoint 2026-10-11

Default Unicode CLI теперь использует len(Text) в scalars, отдельный byte_len,
Text[index] -> Symbol, scalar slice и последовательную snapshot iteration Text.
Добавлены Symbol ABI/literals/fields/comparisons/output. Bounds errors SC-RT-355
не маскируются NUL. Len/byte_len читают metadata без регистрации read guard;
index/slice сохраняют snapshot до вычисления потенциально изменяющих границ,
iteration держит producer/guard до loop exit. List live-length contract не меняется.

Добавлены targeted source tests и deterministic cost counters с размерами до
8192 scalars: никакого strlen/measure в читателях, index bounded by checkpoint,
iterate один decode на символ, короткий slice не зависит от полной длины строки.
[Полная поверхность и ограничения](TEXT_UNICODE_SCALAR_API_RU.md).

## Search source API: checkpoint 2026-10-11

Find/contains используют единый Two-Way byte kernel: O(byte_len(text)+byte_len(needle)),
constant scratch space, NUL-safe и без heap search allocation. Для find byte position
преобразуется в scalar position один раз: binary search по checkpoints и bounded
просмотр хвоста блока, без повторного UTF-8 measure/decode. Contains не считает
позицию вообще. Text guards захватываются до вычисления следующего аргумента.

Native correctness проверяется exhaustive short-byte oracle, seeded exact-boundary
byte buffers и Rust UTF-8 position oracle. Cost checks считают comparisons и prefix
bytes на повторяющихся строках; не полагаются на оптимизатор или wall-clock timeout.
[Контракт, проверки и ограничения](TEXT_UNICODE_SEARCH_RU.md).

## Split source API: checkpoint 2026-10-11

Split(Text, Text) -> Text List требует on error и сохраняет пустые поля.
Empty separator отклоняется, heap results самостоятельны, failure сохраняет
target. Prepared search переиспользуется в двух линейных проходах: count и fill.
List vector выделяется один раз, nonempty fields строятся прямо в итоговых
слотах, без промежуточных Text copies и повторной UTF-8 validation.
Region failure не откатывает bump allocations; handler очищает failed flag,
а освобождение регионального backing остается явным clear/scope cleanup.
[Контракт, стоимость и проверки](TEXT_UNICODE_SPLIT_RU.md).

## Runtime reuse: checkpoint 2026-10-11

Новые Text APIs временно отложены по согласованному архитектурному направлению.
Около 2400 строк готового native runtime вынесены из c.rs в восемь общих модулей,
без дублирования функций между legacy и Unicode lowering. 23 emitted-C
fingerprints до/после совпадают; public gates и язык не меняются.
Это механическое переиспользование, не восстановление всех AST forms одним шагом.
[Границы, проверки и дальнейший порядок](CODEGEN_RUNTIME_REUSE_RU.md).

## Numeric restoration: checkpoint 2026-10-12

Scalar fixed integers, Float/f32/f64 и Angle снова доступны в default CLI:
арифметика/сравнения, scalar math, constants, checked casts, bits/wrapping,
functions/borrows/record fields и Task values. AST adapter вынесен в
`unicode_lowering/numbers.rs`; native алгоритмы переиспользуют общие runtime
модули, pure literal/conversion helpers общие со старым reference lowering.
Большие u64 и границы f64->i64/u64 не проходят через сужающий SkInt/int64 cast.

Этот этап не восстанавливает numeric containers, Time/ByteSize operations,
остальные vectors, C ABI, embedded или debugger. Join/replace и Symbol conversions
остаются следующими текстовыми участками после восстановления существующих forms.
[Контракт, пример и проверки](CODEGEN_NUMERIC_RESTORE_RU.md).

## Units restoration: checkpoint 2026-10-12

Time/Duration/ByteSize подключены к scalar/function/record/Task ABI, арифметике
и сравнению. Now/elapsed/sleep/delay используют общий runtime, as_nanoseconds
и as_bytes возвращают точный i64 независимо от configured Int profile.
Unsigned масштабирование не сужает u64 factor/divisor до int64_t, включая
нулевое произведение и INT64_MIN. Units остаются nominal, не обычными числами.

Dynamic Memory принимает вычисляемую ByteSize capacity с trailing on error;
нулевая/отрицательная/непредставимая size_t ёмкость не передаётся allocator.
Исправлена shared elapsed subtraction на границе i64; два time fingerprints
обновлены для этой намеренной safety-правки, остальные сохранены.
Units Lists/Channels, memory.child/static и embedded source targets пока gated.
[Scope и проверки](CODEGEN_UNITS_RESTORE_RU.md).

## Vector/POD List restoration: checkpoint 2026-10-12

Vec2/3/4 fields, arithmetic, vector builtins и function/record/Task ABI подключены
к shared runtime. Stable norm/scaled normalize закрывают KR-049 для конечных
больших/малых векторов; только full-vector fingerprint обновлён намеренно.

POD List поддерживает Int/Bool/fixed/Float/f32/f64/Angle/units/VecN через тот же
managed-container ABI, включая fields, owned returns, index/set/push/pop/iterate.
Storage содержит значения непосредственно: без Text payload, refcount/GC или
UTF-8 обходов. Copy transactional, same-region take без allocation; heap copy
непустого List делает одно выделение. Symbol/Char и aggregate Lists, Task(List),
Channel payloads кроме Text пока gated. [Scope/cost/tests](CODEGEN_VECTOR_LIST_RESTORE_RU.md).

## Concurrency payloads: checkpoint 2026-10-12

По подтверждённому контракту List проходит Task boundary как самостоятельная
heap-копия. Mutable array не разделяется; Text List immutable slots могут
безопасно переиспользоваться с atomic references. List, record-with-List и
Symbol/FileMode Task ABI подключены; worker получает ownership input array
без второй копии в function parameter. Partial capture/return/OOM cleanup проверен.

Channel typed payloads подключены через общий create/raw queue/lease/wakeup
runtime: scalars, units, geometry, Path, поддержанные List и обычные structs.
Publication передаёт очередь owning snapshot, failed publication освобождает его;
drain/drop освобождает непрочитанные managed payloads. Try_send отказ/OOM даёт
false, не fatal failure. Legacy Rust semantic reference сохраняет запрет List
boundary; default Unicode frontend включает безопасный copy contract.
[Контракт и проверки](CODEGEN_CONCURRENCY_PAYLOADS_RU.md).

## Memory.clear effects: checkpoint 2026-10-12

KR-048 закрыт общим interprocedural frontend analysis: прямые и скрытые clear
инвалидируют caller values, включая region-returned factory results. Проверяются
транзитивные/рекурсивные вызовы, методы, продолжающийся recovery, активные nested
placements, aliased Memory arguments и региональные временные readers выражений.
Повторяющийся цикл не читает внешнее значение после очистки его памяти;
per-iteration construction, heap snapshots и новые factory results разрешены.

Новых runtime allocation/GC/epoch checks нет. Анализ консервативный и не заявляет
полную borrow theory. Child/static source restoration остаётся отдельной задачей.
[Контракт и регрессии](MEMORY_CLEAR_EFFECTS_RU.md).

## Join и Symbol conversions: checkpoint 2026-10-12

Join подключён без нового синтаксиса и без цепочки concat. Результат строится
одним выделением из сохранённых длин и sparse checkpoints; обычный List read
не копирует массив. Editable separator expression получает предварительный
snapshot слотов для защиты от позднего rebind/set/growth, включая formal aliases.

SymbolText/Code и checked Text/Code->Symbol подключены к builtin registry,
semantic validation и отдельному unicode_lowering/text.rs. UTF-8/NUL и полные
u64 коды проверяются без скрытого сужения, старый target сохраняется при failure.
Task/Channel(Symbol) используют уже восстановленный scalar ABI.

[Контракт, стоимость, пример и тесты](TEXT_UNICODE_JOIN_SYMBOLS_RU.md).
Replace и byte conversions остаются следующим текстовым участком;
Symbol/Char/record/nested Lists по-прежнему отдельно gated.

## Replace и UTF-8 byte conversions: checkpoint 2026-10-12

Replace и TextBytes/TextFromUtf8 подключены к registry, semantic policy и
модульному lowering. Согласованная семантика empty needle/scalar boundaries,
строгая UTF-8 validation, independent byte arrays и transactional targets
проверяется native/oracle/cost/OOM tests, а не byte reference fallback.
[Контракт и проверки](TEXT_UNICODE_REPLACE_BYTES_RU.md).

Полная цель восстановления ещё не достигнута: следующий слой — оставшиеся
типы/контейнеры, nominal/control-flow/resource forms, Memory/Canvas Input,
C ABI/embedded/debugger и общий release gate.
[Критерии и состояние](RESTORATION_INTEGRATION_STATUS_RU.md).

## Qualified places: checkpoint 2026-10-12

Доступ к полям унифицирован для borrow/index/checked assignment и nested methods.
Разрешение типов struct fields перенесено после declaration collection;
readonly/privacy/provenance/clear checks относятся к владельцу пути. Native
lowering переиспользует field address, без новых alias storage или копий struct.
[Контракт и evidence](QUALIFIED_PLACES_RU.md).

## Scalar/POD Lists: checkpoint 2026-10-13

Symbol, Char, Color, Rect и FileMode Lists подключены к существующему typed POD
storage. Чтение и замена элемента не выделяют память и не декодируют UTF-8;
копирование создаёт самостоятельный массив. Push имеет амортизированную O(1)
стоимость, copy и перенос между регионами стоят O(n). Task/Channel используют
тот же owning snapshot contract, включая structs с такими полями.

Char остаётся байтом с ASCII-литералами и raw byte output, Symbol представляет
Unicode scalar. Неявного Char/Symbol/Text conversion нет. Пустые Color/Rect Lists
и неиспользуемые struct fields получают нужные C declarations без требования
предварительно вызвать visual constructor.

Проверки: `unicode_scalar_containers`, расширенный `unicode_pod_list_sources`,
default CLI flow для `examples/unicode-scalar-lists/main.skd`. Старые упоминания
gates выше относятся к соответствующим историческим checkpoints, а не к текущей
поддержке. Struct и nested Lists восстановлены следующим checkpoint.

## Aggregate Lists: checkpoint 2026-10-13

Struct и nested Lists подключены через per-program type registry и отдельный
ownership module. Общий parser type reader принимает повторные List suffixes.
Глубокие snapshots сохраняются при получении самостоятельного значения;
немедленные len/index reads не копируют внутренние массивы, если следующий индекс
не содержит потенциально изменяющего вызова. Recursive List trees имеют конечные
typed layouts и boundary analysis с visited path.

Copy/set/pop сохраняют targets при OOM; pop into ancestor сначала отделяет child.
Regional destructor безопасен после clear/destroy без обхода недействительного
backing. Новых alias capabilities или GC нет.
[Контракт, стоимость, ограничения формы и проверки](UNICODE_AGGREGATE_LISTS_RU.md).

## Nominal types и when/is: checkpoint 2026-10-13

Общие label/tag восстановлены в functions/fields/methods, POD и nested Lists,
Task и Channel, без implicit Int conversion или tag serialization contract.
Internal storage выбирается по диапазону вариантов. When subject сохраняет
тип/точность, выполняется один раз; Text/Path guard переживает case side effects,
а cases short-circuit после совпадения. Exit/failure cleanup проверен allocator
injection и санитайзерами.

Parser теперь принимает signed/radix i64 discriminants согласно текущему nominal
contract; terminating when с else учитывается в danger return-path validation.
Остальные ограничения не обходятся legacy fallback.
[Контракт, стоимость и evidence](UNICODE_NOMINAL_CONTROL_RU.md).

## Child/static Memory: checkpoint 2026-10-13

Source lowering всех трёх Memory kinds вынесен из units/main в отдельный module
и использует shared initializers. Static buffer имеет требуемое alignment;
child получает fixed reservation активного parent без heap fallback. Parent grow,
clear/reuse, error handlers, ранние exits и explicit heap copies проверены.
Region-owned Task/Channel arguments не разрешаются неявно.

Старые test gates уже восстановленных POD/Char/Symbol/method/container/static
форм заменены положительной проверкой Unicode path; проверки actual unmigrated
external ABI остаются отрицательными. Полная цель по-прежнему не завершена.
[Контракт и evidence](UNICODE_MEMORY_REGIONS_RU.md).

## Canvas Input: checkpoint 2026-10-13

Типы snapshot и key/button constants подключены к source lowering, query helpers,
fields/readonly methods, Lists и Task/Channel. Property Window.input вычисляется
как value snapshot; запрещены мутация и borrow неадресуемого getter, но direct
read-only query может материализовать snapshot на стеке. Query по binding не
копирует весь Input и не аллоцирует heap.

Const observation signatures исправлены в shared runtime, не отключены compiler
qualifier warnings. Win32 hidden-window tests подтверждают delivery и frame edges;
POSIX evidence ограничено compile/headless. Семантика кадров не переработана.
[Контракт, платформенные границы и проверки](UNICODE_CANVAS_INPUT_RU.md).

## Native C ABI/resources: checkpoint 2026-10-13

External prototypes/native calls не используют internal status/out ABI обычных
Skadi functions. Foreign C layouts отделены от owning records; Buffer borrowing
использует актуальные pointer/length без копии backing. Opaque resource view/edit
и consuming move подключены без guessed destructor, с checked factory/out rules.
Local functions/structs используют общую реализацию, module privacy сохраняется.

Native scalar inventory, foreign layouts/value snapshots, checked failures,
resource lifetime negatives, late argument effects и no-allocation Buffer reads
проверены. Запрещён borrow owner, перемещаемого другим argument expression;
регрессионный parser gate new Buffer(T) восстановлен.
[Контракт и evidence](UNICODE_C_ABI_RESTORE_RU.md).

## Source maps/debugger: checkpoint 2026-10-13

Default backend возвращает actual generated ranges и стабильные statement IDs;
CLI import origins и location table используются без legacy substitution.
Debugger probes/frames подключены к cleanup path, bounded locals previews
сохраняют Unicode/NUL/u64. Scope exit удаляет expired entries; beyond frame limit
overflow depth не портит caller frames. Step выбирает остановленный thread.

Настоящие socket/CLI breakpoint и stepping tests, imported module и five-worker
smoke прошли. Deep watches/stop-the-world/native C debugging этим не обещаются.
[Контракт и evidence](UNICODE_DEBUG_MAPS_RU.md).

## Host Interrupt: checkpoint 2026-10-13

Periodic source capability и bounded handler используют common runtime и raw
ISR-safe try_send, без managed payload/temp/debug path. Channel captures имеют
leases до timer stop/join, затем release context. Host ожидание отменяется event/
condition при destroy, включая very long/i64-max period без signed overflow.
Запреты interrupt context и duplicate bind SC-RT-320 сохраняются.
[Проверки и явно незавершённый ESP-IDF остаток](UNICODE_HOST_INTERRUPTS_RU.md).
