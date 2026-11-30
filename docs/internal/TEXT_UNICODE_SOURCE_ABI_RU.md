# Unicode Text: development source/ABI slice

Дата: 2026-10-11. CLI переключен на Unicode по умолчанию по решению пользователя;
legacy Rust API сохранен только для reference tests. Полнота rollout еще не достигнута.

## Назначение

Предыдущие checkpoints проверяли новые carriers непосредственными вызовами C.
Теперь `transpile_unicode_carrier_slice` принимает обычный Skadi AST, выполняет
semantic preflight и numeric/target codegen checks и генерирует реальные функции, expressions и
cleanup на новом представлении. Старое имя test seam сохранено; CLI вызывает
transpile_unicode_program_to_c_with_options. Отдельного CLI режима или второго Text нет.

`src/codegen/unicode_lowering.rs` является временным source-level участком
миграции, не отдельной обещанной реализацией языка. Он переиспользует текущие
name lowering, numeric runtime, Memory, Unicode codec/carriers и guards.
После явного решения пользователя CLI использует этот backend целиком,
с ошибками для неподдержанных surfaces, без fallback. Нельзя считать
неподдержанную форму готовой только потому, что соответствующий C helper есть.

## Поддержанный участок

- Text declarations, assignment, literals, value copies и свежие результаты.
- Обычные и user-defined danger функции, Text value/view/edit параметры,
  Text/Int/Bool результаты, return error с top-level label ErrorCode.
- Danger assignment/call с on error; typed fallible declarations для поддержанных типов.
- Int/Bool arguments и default Int параметры; main с Int или без returns.
- Последовательные nested calls, concat, len, output, сравнения Text.
- Базовая checked Int арифметика, increment/decrement, Bool short-circuit,
  if, while, loop, lexical blocks и ранние return.
- Dynamic Memory с literal capacity, placement с/без on error, clear.
- Checked read/input и length-aware write с on error. С 2026-10-14 write
  является statement без результата, не возвращает прежний Int status.
- Checked args -> Text List, fs.list -> Path List, fs.join -> Path и fs.is_dir predicate.
- Owning File/FileMode: fs.open, read_all/write/close, edit/view borrows, move параметры/результаты.
- Channel(Text): snapshots, send/receive/try_send, timed operations и scoped timed_out;
  owning cleanup/move, borrowed capabilities; Duration literals/parameters для timeout.
- Task snapshots/results, run/wait/stop/stopping/timed wait и Channel lifetime leases.
- Отдельный opaque Path carrier: literals/copies/signatures/fields, OS-boundary NUL checks.
- Text List: literals, declarations/copies, assignment, push, len, index и index assignment.
- Text List value/view/edit параметры и owned results.
- Text List iterate/as и for/in, break/continue; assignment из pop с on error.
- Path List имеет те же literals/copies/push/index/pop/iteration/signature forms.
- Обычные структуры с Text, Path, Text List, Path List, Int, Bool и вложенными такими структурами:
  constructors, field reads/rebinding, value copies, value/view/edit параметры и results.
- Методы обычных структур: borrowed my receiver, self calls/recursion, readonly effects,
  ordinary/danger вызовы и результаты на том же function ABI.

Legacy preflight запрещает List fields независимо от element type. В development
entry этот единственный layout check заменен собственной проверкой поддержанных
полей и recursive ownership. Actual AST проходит обычный semantic analysis и не
изменяется: временная preflight copy не является fallback или изменением типов.

Unsupported forms явно дают `SC-CG-301`; неподдержанные target/debug варианты
дают `SC-CG-303`. В данный slice не входят другие element types List,
resource/external/local struct forms, другие Task/Channel payload types и task method entries,
остальные fallible builtins/methods, Memory declaration recovery, move других ресурсов, индексатор самого Text,
slice/find и остальная builtin surface. Нет silent fallback на legacy carrier.
Debug source map этот development entrypoint пока не формирует.
Pop поддержан для существующего Text binding. Typed fallible declaration из pop
пока не входит даже в обычный frontend; slice не расширяет syntax/semantic contract.
Вложенные поля поддерживаются как layout/ownership, не как новая chained syntax:
текущий parser требует работать со вложенной структурой через промежуточный binding
или заменять целое дочернее поле; `parent.child.name = ...` этим slice не добавлено.

### Важная семантическая граница

Изначальный checkpoint переносил только физический carrier/ABI и сохранял
байтовый len. Теперь Unicode backend включает общий scalar rollout:
`len("Я") == 1`, `byte_len("Я") == 2`, index/iteration дают Symbol,
slice использует scalar positions. Подробности и оставшиеся операции:
[символьный API](TEXT_UNICODE_SCALAR_API_RU.md).
Новый source-путь проверяет UTF-8 Text литералы/внешние read/input и сохраняет NUL/explicit lengths;
эти возможности работают через пересобранный CLI. Published release этим не обновлен.

## ABI и владение

| Surface | C carrier | Правило |
| --- | --- | --- |
| Mutable/local Text binding | SkUnicodeTextBinding | Value owner, allocator/region и borrowed flag |
| Text value parameter | SkUnicodeTextArgument | Captured immutable snapshot + scoped guard |
| Text view parameter | const SkUnicodeTextBinding pointer | Читает binding, не владеет им |
| Text edit parameter | SkUnicodeTextBinding pointer | Rebinding сохраняет allocator назначения |
| Path binding/value parameter | SkUnicodePathBinding / SkUnicodePathArgument | Opaque bytes с known length, scoped read guard; без Unicode reinterpretation |
| Text result | SkUnicodeTextBinding out pointer | Передает owner и allocator, не bare char pointer |
| Text List binding/result | SkUnicodeTextList / out pointer | Независимый массив слотов, fixed destination region |
| Text List value parameter | SkUnicodeTextList | Caller создает snapshot, callee владеет им |
| Struct binding/result | Generated SkUnicodeRecord / out pointer | Recursive field ownership, transactional copy |
| Struct value parameter | Generated SkUnicodeRecord | Caller создает snapshot, callee владеет им |
| List/struct view/edit parameter | const/mutable carrier pointer | Не владеет original; edit сохраняет region назначения |
| Struct method receiver | const/mutable SkUnicodeRecord pointer | Effects выбирают read-only/mutable my; receiver не копируется |
| File binding/move parameter/result | SkUnicodeFile / out pointer | Единственный FILE owner, без Text region; cleanup закрывает handle |
| File view/edit parameter | const/mutable SkUnicodeFile pointer | Scoped borrow, без права close/move |
| Channel(Text) binding/move parameter/result | SkChannel pointer / out pointer | Owning queue, cleanup unread Text payloads |
| Channel(Text) value parameter | SkChannel pointer | Borrowed scoped capability, без владения очередью |
| Queue Text message | SkUnicodeText | Независимый immutable heap snapshot до publication |
| Internal function status | bool | Ошибка allocation проходит вверх; out коммитится только при успехе |
| Internal failure metadata | Thread-local kind + int64 code | Различает allocation, explicit ErrorCode и non-recoverable runtime failures |

Status/out — внутренняя техника error unwind, не добавление `danger` к обычной
функции и не новый публичный C ABI. Source-level external fn/Text ABI этим slice
не расширяется. При nested OOM сначала очищается callee, затем caller; diagnostic
печатается после восстановления placement и освобождения owned allocations.
User-defined danger/ErrorCode уже подключены; source external ABI и task status
этим не расширяются. Numeric fatal diagnostics
по-прежнему идут через существующий numeric runtime, не через новый status channel.

Левый operand/ранний value argument захватывается до последующего вызова,
который может изменить original через edit. Return локального owner переносит
его; borrowed parameter/view/edit result получает самостоятельную копию.
Ephemeral results, lexical locals и reader frames очищаются отдельно в LIFO
порядке. Уникальные C identifiers исключают cleanup не той переменной.

Новая declaration свежего результата сохраняет его allocator identity;
обычная assignment переносит/копирует в allocator уже существующего binding.
В semantic analysis остаются действующие region/provenance правила, даже если
development runtime мог бы технически выполнить более свободную копию.

### Контейнеры и поля

Value List/struct аргумент фиксируется до вычисления последующих аргументов,
включая вызовы, редактирующие original. Пока вычисления не закончены, snapshots
принадлежат caller. Непосредственно перед вызовом они передаются callee; его
cleanup освобождает их при успехе, раннем return и allocation failure. Нет
неучтенного shallow copy owning массива или структуры.

List copy создает свой массив слотов; heap payloads разделяются immutable refs,
в одном Memory region переиспользуются, между регионами копируются. Изменение
слота не меняет соседнюю копию. Индексное чтение сохраняет scoped reader на
payload, поэтому последующее replacement/growth List не инвалидирует уже
вычисленный Text argument. Индекс присваивания вычисляется один раз до RHS;
затем проверяется актуальная length и используется актуальное storage, не
закешированный указатель, который RHS мог освободить.

Record copy строит fresh recursive value, очищает частично созданные поля при
ошибке и заменяет target только после полного успеха. Take в одном region
передает owner без allocation; между регионами сначала выполняется copy.
Records без owning полей не хранят pointer на активный Memory region.

Недопустимый List index в development path завершает выполнение с `SC-RT-351`
после cleanup, а не возвращает пустую строку. Установленный compiler пока
сохраняет прежний bounds contract; этот этап не меняет его неявно.

### Обход и управляемые выходы

`iterate list as item` не создает snapshot всего списка. Для binding используются
актуальные length/storage на каждой итерации, как в текущем default lowering.
Expression collection вычисляется один раз; owned result живет до завершения
обхода, включая выход через break. Уже выбранный Text item защищен отдельным
reader frame до конца итерации: replacement/growth/pop не инвалидируют его.
Rebinding item не редактирует исходный слот и не задевает одноименный outer binding.

Break/continue очищают только scopes текущего loop body, включая placement и
iterator reader, но не owners внешнего цикла и не owned collection следующей
итерации. Return/allocation failure очищают весь function scope в обратном порядке.
Bool and/or вычисляют RHS только при необходимости; RHS имеет отдельный temporary
frame, а failure unwind включает enclosing expression и активные loop readers.

`target = list.pop() on error { ... }` сохраняет прежний target и list при empty
или failure копии в другой allocator. Успешный pop в одном allocator передает
slot owner, между регионами сначала копирует. Ошибка не переводится в NUL/empty
sentinel. Builtin pop сохраняет отдельную ветку recovery; она не делает остальные
неперенесенные builtins автоматически готовыми.

### Danger и placement recovery

Вызов пользовательской danger функции поддержан во всех действующих формах:
assignment с on error, call без использования результата, typed declaration с
terminating handler. Неиспользованный owned result освобождается. Destination
меняется только после успешных вызова и переноса результата в его allocator;
ошибка поздней cross-region copy тоже вызывает handler и сохраняет старое значение.
Неуспешная declaration не делает binding доступным handler и не оставляет
uninitialized object для cleanup. Обычные edit effects не откатываются целиком.

Internal failure channel хранит category и исходный ErrorCode discriminant как
int64, независимо от platform Int. У каждого thread свой channel; caller читает
его сразу после bool status. Unwind сохраняет failure metadata до cleanup finally,
чтобы восстановление enclosing state не стерло новую ошибку. Caught handler
выполняется с очищенным failure state; при выходе восстанавливается предыдущий.
Это не публичный API чтения ошибки и не готовый protocol для Task/Channel payload.

Placement ловит allocation failure, включая отказ внутри обычной вложенной функции.
Сначала освобождаются locals/readers, затем восстанавливается прежний active region
и очищается failed flag; только после этого запускается handler в parent allocator.
Failure внутри handler идет в наружный recovery context, не повторяет этот же handler.
Вход в placement очищает прежний failed flag, как в default runtime.

Нет rollback bump offset и нет транзакции для всего блока/функции. Уже выполненные
присваивания и edit effects остаются выполненными; транзакционны отдельные copy/
assignment operations. Placement без on error сохраняет fatal contract, но его
failure проходит через caller cleanup перед завершением процесса. Bounds failure
остается non-recoverable, не ловится как ErrorCode/OOM и не получает второй,
неверный memory diagnostic при передаче из callee.

Ранее редкий `return error Ok` трактовался как success с пустым/нулевым result
(legacy zero status). С 2026-11-30 semantic отклоняет `return error` для любого
варианта `ErrorCode` со значением `0`: `Ok = 0` — статус успеха, а не ошибка.
C-level zero-status branch остаётся для внешних danger ABI, но source-level
`return error 0` больше не компилируется. Syntax отрицательных discriminants
в parser также не расширен.

## Литералы и стоимость

На checkpoint 2026-10-11 подключены read/input, file write и отдельный Path.
Закрытая semantic policy временно разрешает checked producers без переключения
default frontend. Точный scope, OS differences и recovery:
[source I/O и Path](TEXT_UNICODE_SOURCE_IO_RU.md).
Следующий checkpoint переносит args/Directory enumeration и уточненный Path List API:
[args/filesystem](TEXT_UNICODE_FILESYSTEM_RU.md).
Файловый ресурс и ownership ABI перенесены следующим этапом:
[File methods](TEXT_UNICODE_FILE_RESOURCES_RU.md).
Обычные struct methods перенесены с переиспользованием receiver effects и function ABI:
[methods checkpoint](TEXT_UNICODE_RECORD_METHODS_RU.md).
Text channel payloads подключены следующим этапом:
[Channel checkpoint](TEXT_UNICODE_CHANNELS_RU.md).
Source tasks подключены следующим этапом: [Task checkpoint](TEXT_UNICODE_TASKS_RU.md).

UTF-8 decoding, byte/scalar lengths, ASCII flag и sparse offsets считаются
в Rust при codegen. Emitted static block содержит metadata, native size_t index
и bytes с явной длиной. Литерал не сканируется и не аллоцируется при каждом вызове.
Неверный UTF-8 и длина, не представимая выбранным Int профилем, отклоняются
до C-компиляции. Symbol literal использует тот же escape decoder с отдельной
проверкой ровно одного scalar value; существующая Symbol семантика сохранена.

Literal binding/readonly parameter не владеют static storage; rebinding создает
новое owned значение. Возврат borrowed значения либо самостоятельная copy могут
выделять память: нулевой allocation обещается чтению, не всем операциям с Text.

List len и index используют сохраненные length/slots. `view Text List` + len/index
не сканируют bytes и не выделяют память. Value List parameter требует O(n) работы
по слотам и собственного массива; это не обещание бесплатной передачи по значению.
Record copy обходит поля и копирует обычные Text bindings; List поля сохраняют
slot sharing. Построение List резервирует массив один раз под известную длину.

## Проверки

`tests/unicode_source_lowering.rs` — source-level compile/run coverage Windows
GCC O0/O2 и Linux GCC с ASan/UBSan и leak detection:

- value snapshot + edit original, readonly view, owned returns и последующее rebinding;
- static UTF-8 литералы, включая native sparse offsets, и Int profile bounds;
- повторные read-only вызовы при полностью запрещенном carrier allocator;
- точные stdout bytes с embedded NUL после функции, не только строки до NUL;
- early return из placement, восстановление active region и последующий clear;
- left-to-right captures при nested edit, вложенные lexical scopes;
- injected OOM во вложенном вызове с очисткой caller allocations;
- явные unsupported gates и неизменность основного char-pointer lowering.

`tests/unicode_container_lowering.rs` добавляет 14 focused checks:

- сортировка `cat, dog, a, ox`, независимые копии, self assignment и push своего слота;
- value/view/edit List/struct parameters, results и snapshot до later edit call;
- nested record + Text List fields, field replacement и declaration order independence;
- NUL/UTF-8 metadata после копий полей/списков и возвратов;
- index once, replacement storage в RHS, invalid index с полной cleanup;
- escaping copies между Memory region и heap, сохранность после clear;
- injected OOM на каждой allocation позиции compound calls, caller/callee cleanup;
- generated recursive copy сохраняет target при каждом частичном отказе;
- same-region record/list take работает при запрещенном allocator;
- readonly list traversal с запрещенными allocation и без strlen в source lowering;
- coded gates для неподдержанных field types/methods.

Проверено Windows GCC O0/O2, Linux GCC ASan/UBSan с leak detection и Clippy.
Дополнительно прошли 177 existing parser/semantic/codegen/Symbol regression tests
и семь Unicode unit tests. Полный language/CLI suite на этом checkpoint не запускался.

Следующий control-flow checkpoint: `tests/unicode_control_flow.rs`, 14 focused tests
Windows O0/O2 и Linux ASan/UBSan. Покрыты живой обход и replacement, owned/empty
collections, shadowed iterator, nested break/continue, placement restoration,
pop success/empty/partial failure, return из handler, short-circuit и OOM sweep
во вложенном условии с reader guards. На выходе тесты проверяют не только heap
allocations, но и отсутствие reader frames и активного placement.

Стоимость проверена отдельно: iterate/read на 0/1/64/1024 элементах не вызывает
carrier allocator и не содержит strlen в source-emitted функциях; pop/push циклы
на 32/4096 обновлениях держат не более четырех live managed heap allocations.
Это structural counters/threshold checks, не whole-program timing benchmark.

Recovery checkpoint: `tests/unicode_recovery_lowering.rs`, 14 focused tests
Windows GCC O0/O2 и Linux GCC ASan/UBSan с leak detection. Покрыты все три формы
danger calls, Text/List/record/scalar results, NUL, ignored results, nested errors,
handler return/break/continue, parent placement, повторный вход в регион и OOM sweep
на каждой allocation позиции compound arguments/callee/results. Отдельно проверены
late assignment copy failure, exact parsed i64 ErrorCode identity, zero-status
compatibility и fatal bounds/placement с caller cleanup. После успешной recovery
проверяются нулевые heap allocations, reader frames, active placement и failure state.

Пример test seam:

```skadi
fn keep(Text snapshot, edit Text original) returns Text {
    original = concat("new", " value")
    return snapshot
}
new Text original = concat("old", " value")
new Text saved = keep(original, edit original)
output(saved, "|", original)
```

Expected output: `old value|new value`. Это исходный язык, не вручную написанный
C harness. Для включения в обычный workflow еще нужны remaining container types,
оставшиеся builtin methods/payload lowering, оставшиеся Path boundaries/producers и прочие fallible builtins,
единый scalar API rollout,
полный e2e gate и синхронизация пользовательских docs/tooling.
