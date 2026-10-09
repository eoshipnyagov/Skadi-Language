# Text metadata: known-input cost checkpoint

Дата: 2026-10-09. Baseline compiler `7c427bc`; Windows x86-64, MinGW GCC 15.2.
COST-03 known-input slice, без изменения source syntax или public external C ABI.

## Контракт

Internal Text/Path value parameter получает private pointer/length pair в одном
evaluation. Existing read guard защищает тот же pointer до прежней expression
boundary. Соседний аргумент может изменить owner до/после capture согласно прежнему
C argument evaluation contract; pointer и length не могут принадлежать разным
состояниям. Нет payload-copy или heap allocation ради передачи metadata.

View передаёт binding и live const owner metadata; view forwarding сохраняет
этот metadata pointer. View return остаётся independent snapshot, не передаёт
caller ownership. Task Text entry использует known exact heap capture size;
capture storage и destruction не менялись.

List(Text/Path) slot length извлекается из существующего managed allocation
header с правильным node offset/prefix. Header читается только у proven stored
slot, не у произвольной строки. Storage layout, prefix, refcount и region budget
прежние; parallel length array или metadata allocation не добавлены.
Invalid slot возвращает pair NULL/0 без header probe.

Known slot len/index — O(1), slice — O(k) по результату. Iteration использует
тот же stored length. Concat/join используют operand metadata. Initializers
exact concat/join/slice results используют exact allocation size вместо strlen.
Это ограниченный proof: file buffer capacity может превосходить first-NUL
logical length, поэтому read/file/unknown returns не используют эту shortcut.
Byte indexing, UTF-8 и first-NUL semantics сохранены.

## Измерения

`text_metadata_report` сохраняет generated C, counters и compiler version
в `target/text-metadata-report/{before,after}/`. Четыре сценария, размеры
32/128/512, O0/O2: 24 конфигурации на фазу. Before выполнен до изменения compiler;
phase guard не даёт переименовать current compiler в baseline.
Counters наблюдаемы, поэтому O2 не может скрыть scans от измерителя.
Это operation-count report, не universal CPU speedup или peak/RSS profiler.

Повторяется n операций над source длиной n; slice имеет result length 1.
O0/O2 дают одинаковые бюджеты:

| n | Value/view/slot len: scanned bytes до -> после | Slot slice: scanned bytes до -> после | Slice copied bytes после |
|---:|---:|---:|---:|
| 32 | 1024 -> 0 | 1056 -> 0 | 32 |
| 128 | 16384 -> 0 | 16512 -> 0 | 128 |
| 512 | 262144 -> 0 | 262656 -> 0 | 512 |

Value/view/len queries не выделяют память и не копируют payload.
Slice по-прежнему выделяет n independent results; экономия не получена отказом
от независимости. Дополнительные permanent contracts проверяют iteration и
concat/join/slice budgets: только необходимые result allocations/copies,
0 strlen для known operands и exact results.

## KR-047 и safety

Before `len(words[99])` на одноэлементном Text List проходил frontend,
но generated C вызывал strlen(NULL). GCC12 UBSan остановил программу:
`null pointer passed as argument 1`. Repro сохранён в docs/repros.
After direct len возвращает 0; contains missing element безопасно false,
find — -1; character query — NUL. Это согласование с существующими safe helper
paths и fail-soft read, не новая модель исключений.

`text_metadata_contracts` содержит 8 targeted tests: size-scaled value/view/
slot queries, iteration, sibling mutation, missing elements, view snapshot,
UTF-8/NUL/binary capacity distinction, region/Path reuse и concat/join/slice.
Пользовательские safety cases проверяются original/formatted, O0/O2.
Существующие lifetime, OOM, assignment и ownership tests не отключались.

## Остаток

Opaque C strings, literal arguments и unbound producer returns могут сохранять
strlen fallback. Producer/binding creation и некоторые assignment/copy paths
также ещё измеряют длину; нельзя объявлять весь Text strlen-free.
Find/contains имеют необходимый поиск по содержимому даже при 0 strlen.
Локальная pair representation немного увеличивает private value-call data;
для коротких строк universal CPU improvement не обещается.
General representation redesign, input/file metadata propagation и полный
межпроцедурный alias/effect analysis этим slice не добавлялись.

## Приёмка

Windows: 184 distinct selected tests passed. ASan/UBSan-enabled suites:
88 distinct passed с leak detection. TSan: 1 worker-local guard contract passed.
Числа включают semantic/shape guards внутри наборов. Before/after reports
отдельно выполнили по 24 configurations. Clippy -D warnings, owned rustfmt,
diff check и sanitizer script syntax check прошли.
Полный compiler suite, CLI reinstall, HTML/GUI и hardware smoke не запускались.
