# Стоимость struct: subtree replacement и Task adoption

Дата: 2026-10-09. Исторический COST-05 для прежнего byte backend.
Baseline compiler: `bd7bf3f`; Windows x86-64 / MinGW GCC 15.2.0.
Протокол владения и source syntax не изменены.

Текущий Unicode backend и большие вложенные records проверены отдельно:
[checkpoint от 29 октября](TYPE_COST_AUDIT_RU.md#nested-records-2026-10-29).
Числа этого отчёта не следует переносить на новую реализацию Text/struct.

## Что изменено

Nested text-bearing field assignment больше не клонирует всю root struct.
Helper готовит независимый replacement только для child, затем освобождает
соответствующие root owner slots, присваивает child и синхронизирует root metadata.
При partial-copy OOM подготовленные heap fields освобождаются, старый child,
его scalar fields и соседний parent storage остаются действительными.
Region allocation budget при неуспехе поэлементно не возвращается.

Свежий owning child result принимается без копии, если allocator совпадает.
Иначе copy выполняется в allocator назначения до освобождения incoming value.
Named child values по-прежнему копируются независимо. KR-042 read protection
сохраняет активный Text reader при release старого child payload.

Struct value parameters используют private take flag по тому же принципу,
что List parameters. Named values требуют snapshot; fresh owned results могут
быть приняты. Function/method definitions, method prototypes, Task entry
prototypes и calls согласованы. External C ABI не менялся; hidden flag не является
новым языковым маркером и не превращает named argument в implicit move.

Task создаёт independent heap capture до запуска worker. Fresh compatible heap
result может быть принят без ещё одного capture-copy; named/region input
сохраняет необходимый snapshot. Worker забирает capture в parameter ownership.
Context owner slots очищаются до вызова worker, поэтому последующий context drop
не освобождает payload повторно. Parameter replacement, return и discarded
Task result используют прежний cleanup. Text capture этим проходом не менялся.

## Методика

`struct_cost_report` opt-in сохраняет source, generated C, counters и compiler
version в `target/struct-cost-report/{before,after}/`. Два сценария, три размера,
O0/O2: 12 конфигураций на фазу. Before снят до изменения compiler; after — после.
Phase guard не позволяет запуском `before` переименовать текущий compiler
и перезаписать старые результаты. Для baseline нужна соответствующая старая
реализация; label сам по себе её не восстанавливает.

Counters в Task thread-local: отдельные metrics parent и worker, без общего
неатомарного массива. Worker фиксирует allocations/copies до возврата и cleanup.
Parent заканчивает interval после wait. `result` в Task CSV — worker
allocations/copied bytes; остальные columns относятся к parent.
Implicit C struct copies и OS/libc allocations не входят в explicit copy counters.
Это не RSS/peak profiler и не wall-clock speedup report.

## Subtree: до и после

Parent имеет неизменённый Text длиной n; Leaf — один однобайтовый Text.
Выполняется n замен Leaf named value. O0/O2 дают одинаковые budgets.

| n | Allocations до -> после | Scanned bytes до -> после | Copied bytes до -> после |
|---:|---:|---:|---:|
| 32 | 64 -> 32 | 1056 -> 32 | 1120 -> 64 |
| 128 | 256 -> 128 | 16512 -> 128 | 16768 -> 256 |
| 512 | 1024 -> 512 | 262656 -> 512 | 263680 -> 1024 |

Цена теперь зависит от заменяемого payload, не от размера неизменённых parent
fields. Количество операций всё ещё n; свежие неизвестные values не получают
бесплатную независимость без copy/adoption proof.

## Task: до и после

Один Task принимает Item с Text длиной n и читает его длину. Parent snapshots
named input; worker-specific метрики не смешаны с parent runtime allocations.

| Text length | Worker allocations до -> после | Worker copied bytes до -> после |
|---:|---:|---:|
| 32 | 1 -> 0 | 33 -> 0 |
| 128 | 1 -> 0 | 129 -> 0 |
| 512 | 1 -> 0 | 513 -> 0 |

Parent в обеих фазах делает 3 Skadi allocations (context, task state, payload)
и копирует n+1 bytes. Поэтому dynamic message payload копируется один раз, а не
дважды; OS thread launch этим не ускоряется автоматически.
Дополнительный permanent contract проверяет также fresh `run worker(make())`:
factory + runtime имеют тот же parent budget 3/n+1, worker — 0/0.
Отдельного paired before для fresh capture не снималось.

## Проверки и границы

`struct_cost_contracts` содержит 8 tests: subtree budgets, fresh parameter
adoption и независимость named values, partial OOM, fixed-region budget,
capture isolation/return/discard, TLS worker costs, scoped reader с сохранением
соседнего storage и deep Text/Path siblings. Native cases используют O0/O2;
пользовательские lifetime/OOM cases также original/formatted source.

Приёмка: Windows 118 distinct selected passed; ASan/UBSan-enabled suites
51 distinct passed с leak detection; TSan 3 selected passed, включая TLS
measurement и five-worker payload scenario. Числа включают semantic/shape guards.
Paired report — отдельно 12 before и 12 after configurations.
Clippy -D warnings, owned rustfmt, diff check и bash syntax check прошли.
Полный compiler suite, CLI reinstall, HTML/GUI build и hardware smoke не запускались.

Следующий пункт — COST-03 metadata для internal Text parameters и container
elements. Region block reuse и общий alias/effect checker остаются вне этого slice.
