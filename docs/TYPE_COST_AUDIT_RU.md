# Аудит стоимости типов и операций

Дата первого прохода: 2026-10-07. Расширенный проход: 2026-10-08.
Проверочный/lifecycle проход: 2026-10-09.
Внутренний документ разработки.
Приоритет: убрать лишнюю работу, не ослабляя владение, lifetime, bounds и OOM safety.

Документ накопительный. Проходы 7–9 октября описывают прежний byte Text backend,
а не текущую Unicode-модель. В частности, старые оценки индексации Text нельзя
переносить на UTF-8 Text. Актуальный desktop File/Path-проход:
[File/Path checkpoint](#file-path-2026-10-28) и
[Memory checkpoint](#memory-2026-10-28) от 28 октября. Следующий desktop slice:
[Task/Channel checkpoint](#task-channel-2026-10-28). Большие вложенные структуры:
[Unicode record checkpoint](#nested-records-2026-10-29).
Вложенные List: [Unicode nested-list checkpoint](#nested-lists-2026-10-29).
Внутренние C-копии и стек: [record ABI checkpoint](#record-abi-2026-10-29).
Helper carriers: [copy/empty/take checkpoint](#record-carriers-2026-10-29).
Резерв стека: [Unicode temporary guards](#unicode-guards-2026-11-04).
Передача кадра: [Win32 Window.present](#win32-present-2026-11-04).
Очереди под нагрузкой: [desktop Channel MPSC/MPMC](#channel-contention-2026-11-04).
Игровой срез: [копирование Cart/Route](#game-aggregates-2026-11-04).
Внешние данные: [границы Text и Path](#text-path-boundaries-2026-11-05).
Временные буферы ввода: [расход Memory до reset](#memory-io-scratch-2026-11-05).
Windows: [временные UTF-16 пути](#windows-path-scratch-2026-11-05).
Windows argv: [временные UTF-8 буферы](#windows-argv-scratch-2026-11-05).
Большие чтения: [рост scratch в Memory](#large-region-read-2026-11-05).
Прикладной checkpoint: [анализатор логов на Unicode Text](#log-analyzer-2026-11-06).

## Методика

Проверяются отдельно четыре источника расходов: повторные обходы, копирование/
аллокации, bookkeeping и изменение сложности с ростом входа. Наличие helper
или malloc само по себе не считается дефектом: независимая value-copy имеет цену.

`tests/type_cost_contracts.rs` запускает операции при n=32/128/512, без оптимизации
и с `-O2`. `tests/support/cost_probe.rs` считает вызовы malloc/calloc/realloc,
запрошенные heap bytes, strlen/просканированные bytes, explicit memcpy bytes,
итерации поиска snapshots, temporary frames и forget visits. Проверяется также
результат программы. Counters не потокобезопасны: concurrent probes ими не меряются.

Запрошенные bytes — сумма запросов, не peak RSS. Realloc может работать in-place;
его фактические копии libc не видны. Implicit C struct assignment, compiler spills,
ABI copies и системные аллокации не входят в explicit memcpy counter. Frame bytes
— сумма объявленных capacities, не измерение реального peak stack. Именно поэтому
счётчики дополнены uninstrumented whole-program measurements.

`tests/type_cost_report.rs` включается через `SKADI_COST_REPORT=1`. Он измеряет
три целые программы при n=256/1024/4096, O0/O2: Text scan, Text List construction,
Int List + Channel pipeline. Один warm-up, медиана трёх запусков; internal duration
из Skadi elapsed отделена от process-launch/I/O overhead. Время не является
flaky CI threshold. CSV и environment записываются в `target/type-cost-report/`.
Internal interval заканчивается до автоматического teardown root scope;
process duration включает teardown, запуск процесса и чтение output. В CSV
process duration относится к запуску с median internal interval, не является
независимой медианой. Слишком короткие сценарии особенно чувствительны к overhead.

## Историческая статическая карта byte backend

Обозначения: n — число элементов, b — объём payload, k — длина результата,
h — число retained snapshots, c — число Memory chunks, t — активные temp records.

| Тип / операция | Текущая стоимость | Что необходимо / что лишнее |
|---|---|---|
| Text binding len/index | O(1), без heap allocation | Cached length; bounds check необходим |
| Text binding slice | O(k) | Независимый результат необходим; full-source strlen уже удалён |
| Text unbound len/index/slice | Unknown raw C string: O(b), O(b), O(b+k); Text/Path List slots: O(1), O(1), O(k) | Stored-slot length берётся из существующего header, без поиска или новой metadata allocation |
| Text concat / join / input / read | O(b), новый payload | Копирование результата необходимо; повторные scans bookkeeping лишние |
| Text value/view argument | O(1) при известной metadata; fallback O(b) для opaque/literal inputs | Value использует private pointer/length pair с прежним reader guard; view передаёт live owner metadata |
| Int/fixed-size List len/get/set | O(1) | Bounds и mutable receiver; implicit value-copy не нужна |
| Fixed-size List push | Amortized O(1), рост O(n) | Geometric capacity; malloc/realloc при росте необходимы |
| List value-copy | O(n+b) | Независимость необходима; repeated membership search устранён |
| Text/struct-text List push/set | O(b) на новый snapshot; same-list index reuse без обхода/copy | Push дополнительно имеет geometric growth; для struct обходится фиксированное число полей |
| Text List pop | Snapshot O(b), heap slot release после snapshot | Heap history закрыта COST-04; region storage сохраняет bump lifetime |
| Memory allocation | Bump O(1); grow выделяет геометрические chunks | Host allocation при grow; fixed-region steady state без malloc |
| Memory clear/destroy | O(c), не O(1) | Освобождение growth chunks; root buffer clear сбрасывает offset |
| Struct ordinary copy | O(b + число текстовых полей) | Independent value semantics; лишние repeated scans устранены в этом проходе |
| Struct nested field replacement | Copy/adoption только заменяемого subtree | Неизменённые parent fields сохраняют storage/owners; prepare-before-commit сохраняет partial-copy OOM atomicity |
| Channel scalar send/receive | O(sizeof(T)) + synchronization/wait | Два memcpy через очередь необходимы; blocking latency не ограничена n |
| Channel Text/struct send | Snapshot O(b), heap allocation | Native steady-state closed/full try_send имеет fast reject; race после preflight ещё может потребовать copy/release |
| Channel receive/destroy | Transfer; unread backlog drop O(messages+b) | Не второй snapshot, если allocator подходит; drain необходим |
| Task Text/struct capture | Независимое значение до старта; struct capture передаётся worker без второй payload-copy | Named/region struct копируется в heap, fresh compatible heap result может быть принят; Text capture не менялся |
| Duration/ByteSize/Angle/label/tag | Fixed-size O(1), без dynamic payload | Range/overflow checks необходимы |
| Vec2/3/4 | Fixed-size O(1), без dynamic payload | Размерность фиксирована; scalar arithmetic/helper overhead измерять отдельно |
| Path/fs.list/args | Text costs; один snapshot на имя/аргумент | Промежуточный dup удалён; syscall/libc overhead вне счётчиков |
| File | System I/O + O(bytes) read/write, Text result allocation | Нельзя путать syscall latency и асимптотику; path conversion на Windows тоже работа |
| Canvas/Window | Pixel O(1), clear/checksum O(area); fills ограничены viewport, line — major axis viewport, large circle — O((width+height) log radius) | COST-08 реализован; Win32 present без изменений не передаёт пиксели, а при локальной правке передаёт ограниченную полосу строк |
| Temp bookkeeping | forget O(t) по frame chain; frames для owned results/read guards | Pure scalar/query frames закрыты COST-02; Text argument всё ещё требует reader record |

## Исходные наблюдения до оптимизации List

WSL x86-64, GCC 12.3.0. Это результаты конкретного окружения, не обещание времени.

| Операция | n=32 | n=128 | n=512 |
|---|---:|---:|---:|
| Text List build: membership visits | 496 | 8128 | 130816 |
| Text List copy: membership visits | 496 | 8128 | 130816 |
| Text List repeated set (len=1): membership visits | 528 | 8256 | 131328 |
| Int List view argument: heap allocations | 0 | 0 | 0 |
| Int List value argument: malloc / realloc | 1 / 3 | 1 / 5 | 1 / 7 |
| Scalar Channel round trips: payload allocations | 0 | 0 | 0 |
| Text Channel round trips: payload allocations | 32 | 128 | 512 |
| Text Channel strlen before small fix | 96 | 384 | 1536 |
| Text Channel strlen after small fix | 64 | 256 | 1024 |
| Memory grow: host malloc/calloc calls | 10 | 12 | 16 |
| Struct with two Text fields: snapshot allocations | 64 | 256 | 1024 |

Membership visits совпадают с n(n-1)/2: это реальная O(n²) работа на обычном
заполнении и копировании Text List. Рост списка с 1024 до 4096 строк в целой
программе дал 0.959 -> 14.223 ms (O0) и 0.946 -> 16.094 ms (O2), около 15–17x
при 4x входе. Точное время шумит; operation counter является основным доказательством.

Text scan: 1.230 -> 4.996 ms при 1024 -> 4096 и O0: нет прежнего hidden strlen
на символ. Cached Text/List reads не делают payload allocation/copy. Fixed Memory
allocation loop не вызывает host allocator после создания. Fixed-size domain
types также не выделяют dynamic payload. В этом историческом замере scalar calls
ещё создавали temp frames при Memory runtime; позднее COST-02 устранил эти frames.

## Устранено в первом проходе

- Managed temporary registration читает allocation provenance, не вычисляет длину.
- Text assignment измеряет source один раз и переносит известную длину после copy/
  adoption; OOM и release-before/after ordering сохраняются.
- Struct field snapshot использует уже вычисленную длину, не сканирует новую копию.

Это bounded изменения. List storage, обязательные snapshots и Queue/Task lifecycle
не перепроектировались во время измерений.

## List(Text): устранение поиска истории

Следующий точечный проход убрал membership scan из storage helper. Для явных
`words[i] = words[j]` и `words.push(words[j])` compiler доказывает общий storage
по receiver и переиспользует immutable snapshot. Для литералов, bindings,
результатов функций и элементов другого списка сразу готовится независимая копия.
Hash table, дополнительная аллокация metadata и чтение allocation headers у
произвольных строк не нужны. То же lowering действует для Path и конечных
struct с текстовыми полями. При неизвестной provenance оптимизация не применяется.

| Операция после изменения | n=32 | n=128 | n=512 |
|---|---:|---:|---:|
| Text List build/copy: membership visits | 0 | 0 | 0 |
| Repeated set новым значением: membership visits | 0 | 0 | 0 |
| Same-list set и push при свободной capacity: snapshot allocations/strlen/copy | 0 | 0 | 0 |

`tests/list_text_cost_contracts.rs` дополнительно проверяет build/copy при
n=256/1024/4096: не более одной проверки длины и одной payload-copy на новую строку,
линейный бюджет суммарно запрошенной памяти, ноль history visits. Repeated reuse
до 4096 операций не выделяет snapshot и не расходует fixed-region budget.
Проверяются foreign-region copy после clear источника, swap/growth/pop/value-copy,
nested struct fields, index evaluation order, fail-soft source index и injected OOM.
При failed foreign copy destination остаётся прежним; same-list reuse не
потребляет искусственно установленный отказ следующей heap allocation.

Повторный uninstrumented timing, WSL x86-64 / GCC 12.3.0, median internal interval:

| Text List build | n=1024 | n=4096 |
|---|---:|---:|
| До, O0 | 0.959 ms | 14.223 ms |
| После, O0 | 0.113 ms | 0.282 ms |
| До, O2 | 0.946 ms | 16.094 ms |
| После, O2 | 0.065 ms | 0.205 ms |

Это отдельные запуски, не точный speedup contract. Counters доказывают устранение
квадратичной работы независимо от шума времени и optimizer. Таймер заканчивается
до cleanup, как и в исходном замере. Teardown всё ещё проходит retained history.

**Состояние до COST-04:** новые значения при repeated replacement создавали
snapshots, живущие до уничтожения списка. Память пропорциональна всей сохранённой
истории, а не только текущей длине. Это COST-04, отдельная lifecycle-оптимизация;
сокращать lifetime без доказательства безопасности aliases нельзя.

[Исследование освобождения snapshots](LIST_SNAPSHOT_RECLAMATION_AUDIT_RU.md)
подтвердило потребность в call-scoped lifetime tracking и обнаружило KR-042:
whole-owner replacement уже сейчас может освободить активный Text argument.
Это наблюдение до фикса. KR-042 теперь закрыт scoped read protection в existing
temporary frames; строка не копируется на каждое чтение. Heap release с активными
readers проверяет их records, без readers имеет constant fast path. Lookup зависит
от активных expressions/call depth, не от длины текста или истории списка.
Консервативный stack budget учитывал аргументы/compound literals.
В этом историческом checkpoint оптимизация frame capacity (COST-02) и heap
reclamation (COST-04) ещё предстояли. Оба изменения теперь реализованы; текущие
статусы приведены ниже. Threshold сам по себе не делает очистку безопасной;
individual free не возвращает bump-region capacity.

## Следующий порядок работы

2026-10-08: COST-04 heap slice реализован. Heap chain заменена slot ownership;
prefix node снова 8 байт на x86-64, как в baseline. Region layout/budget прежние.
Подробные before/after measurements и tradeoffs:
[отчёт хранения List](LIST_STORAGE_COST_REPORT_RU.md). Same-list reuse немного
дороже по CPU из-за счётчика; build/copy не получили дополнительного heap overhead.

| ID | Приоритет | Работа | Приёмка |
|---|---|---|---|
| COST-01 | Закрыт для текущего lowering | Fresh/foreign snapshots без поиска; direct same-list index reuse доказывает compiler | Linear construction/copy counters; swap/index/pop lifetime и OOM tests зелёные |
| COST-02 | Избыточный AST-based резерв закрыт для byte и Unicode | В Unicode slots только для emitted Text/Path guards; C owned temporaries очищаются отдельно | [Unicode temporary guards](#unicode-guards-2026-11-04) |
| COST-03 | Known-input slice закрыт; desktop-границы проверены отдельным проходом | Internal metadata reuse; прямое создание слотов `args()`, копирование готового Path без повторного NUL-поиска | Zero query scans; одна первичная UTF-8 проверка; Text → OS проверки, binary/NUL и KR-042 сохранены |
| COST-04 | Heap закрыт; регионный scratch уменьшен | Короткий I/O и типовые Windows пути/argv не выделяют отдельный scratch в регионе; большой read расширяет последний буфер в текущем блоке | Bounded live/peak heap, shared slots/pop/partial OOM; контракт Memory.reset прежний |
| COST-05 | Закрыт для текущего struct lowering | Fresh struct/value-parameter/Task adoption и narrow nested-field replacement | Идентичность соседнего storage, independent named values, partial OOM, region budget и Task transfer закреплены |
| COST-06 | Native slice закрыт; ESP full queue отдельно | fs.list/args — один snapshot; native Text/struct try_send fast reject до copy | Zero rejected alloc/scan/copy; accepted snapshots и close/full races сохранены. Blocking/timed sends не менялись |
| COST-07 | Desktop-проходы дополнены прикладным Unicode log-analyzer checkpoint | Полная игра, другие схемы нагрузки и targets отдельно | Dedicated budgets + stage/whole-program timings, независимый oracle; без flaky timing assertions |
| COST-08 | Закрыт для Canvas rasterization | Clipping до raster loops, bounded line/circle traversal, checked geometry | Pixel coverage/alpha сравниваются с reference; operation budgets не зависят от requested extent |

Все COST IDs — performance backlog, не замена KR correctness registry. Первый
проход не объявляет аудит всех операций завершённым. Measurements остаются активными
tests, но не требуют навсегда сохранять сегодняшнюю квадратичную реализацию.

## Повторение

2026-10-08: typed temporary budgets реализованы; before/after и ограничения:
[temporary frame cost report](TEMPORARY_FRAME_COST_REPORT_RU.md). Global
max-fields multiplier удалён, explicit Text iteration guards сохранены.

```text
cargo test -p skadi-compiler --test type_cost_contracts -- --nocapture
cargo test -p skadi-compiler --test list_text_cost_contracts -- --nocapture
```

Для timing report задать `SKADI_COST_REPORT=1` в окружении и запустить:

```text
cargo test -p skadi-compiler --test type_cost_report -- --nocapture
```

`SKADI_COST_SCENARIO=text_list_build` ограничивает timing runner только списком;
без этого фильтра запускаются все три сценария. Неизвестное имя вызывает ошибку.

Sanitizers нужны для проверки safety после оптимизации, но не для сравнения времени.
O0/O2 counters, uninstrumented timings и compiler/version всегда фиксируются отдельно.

Приёмка первого прохода: полный compiler в WSL — 720 passed / 0 failed / 0 ignored;
ASan/UBSan cost/Text/payload/slice suites — 60 passed / 0 failed, leak detection
включён; Windows cost probes — 10 passed / 0 failed. Clippy -D warnings, rustfmt,
diff check и audit-script syntax check прошли. Timing runner выполнен отдельно:
18 комбинаций scenario/size/optimization. CLI/TUI и HTML build не проверялись.

Приёмка точечного List-прохода: 25 targeted tests на Windows, 82 разных targeted
tests в WSL под ASan/UBSan с leak detection; все зелёные. Это List copy/lifetime,
indexed OOM, payload ownership, новые List cost contracts и два List cost probes.
Shape/e2e guards также проверены. Clippy -D warnings, rustfmt, diff check и syntax
check sanitizer script прошли. Полный compiler suite повторно не запускался;
CLI/TUI, HTML build и остальные performance backlog items вне этого прохода.

## Расширенный проход 2026-10-08 {#extended-2026-10-08}

База: `7a5be63d0ccf5e4be18193b933232c2f544a9a3a`, Windows x86-64,
MinGW GCC 15.2.0. Compiler/runtime не изменялись. Здесь измеряется стоимость
операций и масштабирование, не процент CPU из sampling profiler. Для этого
использованы существующие operation counters, дополнительные probes и отдельно
неинструментированные программы. Инструментированное время не сравнивается с
обычным временем; O0/O2 counters специально наблюдаемы и могут мешать optimizer
устранять лишнюю работу. Время Task зависит от OS scheduler.

`tests/type_cost_extended_report.rs` включается через
`SKADI_TYPE_AUDIT_REPORT=1`: 10 operation scenarios × 3 размера × O0/O2 =
60 комбинаций. Счётчики не применяются к concurrent Task: для Task отдельный
timing probe без hooks. Compiler/library/syscall-internal allocation counters
не являются полным heap profiler.

### Подтверждённые расходы до исправлений этого прохода

В таблице b=n — длина строки, q=n — число операций; размеры 32/128/512.
Показанные счётчики одинаковы на O0/O2. Это фиксирует Q×b работу, а не
утверждает, что любой вызов имеет квадратичную сложность по одному аргументу.

| Операция / метрика | n=32 | n=128 | n=512 | Вывод |
|---|---:|---:|---:|---|
| `query(Text)` возвращает len: strlen scanned bytes | 1024 | 16384 | 262144 | COST-03: metadata параметра пересчитывается q раз; copies/allocations=0 |
| `len(words[0])`: scanned bytes одного элемента Text List | 1024 | 16384 | 262144 | COST-03: cache binding не распространяется на элемент контейнера |
| Закрытый/полный `Channel(Text).try_send`: allocations | 32 | 128 | 512 | COST-06: payload создаётся до заведомо отказавшего enqueue |
| Те же отказавшие sends: copied bytes | 1056 | 16512 | 262656 | q×(b+1), хотя ни одно сообщение не принято |
| Замена `item.leaf` с одним Text: copied bytes | 1120 | 16768 | 263680 | COST-05: q×(b+3), копируется неизменённый большой payload родителя |
| Та же замена: allocations | 64 | 256 | 1024 | Два snapshots на операцию; живой peak этим probe не измерен |
| `fs.list`: allocations при n именах по 10 байт | 65 | 257 | 1025 | COST-06: 2n snapshots + allocation массива; growth realloc отдельно |
| `fs.list`: copied bytes | 672 | 2688 | 10752 | Два копирования каждого имени, 21n bytes |
| Невидимый `fill_rect` n×n на Canvas 8×8: attempted pixels | 1024 | 16384 | 262144 | COST-08: результат неизменён, обходится вся requested geometry |

Для Canvas `storage_visits` slot probe намеренно переиспользован под число
вызовов `sk_canvas_blend_pixel`; это не поиск snapshots. Bounds rejection внутри
pixel недостаточен для большого offscreen primitive. Константные параметры
неинструментированного кода optimizer иногда может упростить; цифры не обещают
столько же CPU-инструкций в каждом release binary. Для runtime-параметров
отсутствие clipping остаётся алгоритмическим риском. `line`, `circle`,
`fill_circle` имеют аналогичную статическую проблему; количественно здесь
проверен только `fill_rect`.

`fs.list` hooks считают Skadi allocations/copies, не внутреннюю память
`opendir/readdir`. Closed/full channel probes однопоточные, без изменений
состояния очереди. При будущей оптимизации fast reject нельзя терять locking,
close races и ответственность за payload. Для struct narrowing необходима
OOM atomicity, а не простое удаление copy helper.

### Контрольные случаи без обнаруженного лишнего расхода

- Cached Text binding reads, scalar List reads/len, fixed Memory steady state
  и Duration/ByteSize/Angle/Vec2 metadata сохранили существующие budgets.
- Изменение scalar-only `Leaf` внутри Container с большим Text: **0**
  allocations, strlen и memcpy в каждом размере. Это важное отличие от
  text-bearing subtree; всю работу с nested struct нельзя объявлять дорогой.
- `normalize(Vec2)`/`length(Vec2)` в цикле: **0** heap allocations, strlen,
  copies и temp frames. Это проверка allocation/bookkeeping, не сравнение
  стоимости floating arithmetic с C/SIMD.
- File.read_all одного файла: один payload allocation и один strlen;
  scanned bytes = 32/128/512, без explicit memcpy. Нужная загрузка linear;
  скрытые libc/kernel copies не входят в счётчик. Сквозной syscall профиль
  отдельно не снимался.
- Growing Memory host allocations остаются геометрическими: 10/12/16
  при 32/128/512 allocations тестовых строк, а не по одному host malloc
  на каждое значение.

### Неинструментированные измерения

Повторён `type_cost_report`: warmup=1, median 3 runs, отдельно O0/O2.
Здесь O2 median внутреннего интервала в ms; teardown за пределами интервала.

| Сценарий | n=256 | n=1024 | n=4096 |
|---|---:|---:|---:|
| Text scan, 128 проходов | 0.0131 | 0.0493 | 0.1960 |
| Text List construction | 0.0273 | 0.0733 | 0.2464 |
| Int List + scalar Channel | 0.0191 | 0.0410 | 0.1329 |

Task probe: последовательные launch/wait, warmup=1, median 5 runs, без
потоконебезопасных counters. Это стоимость создания новых OS threads для
очень маленьких jobs, не throughput worker pool и не параллельное ускорение.

| Сценарий, O2 median ms | n=32 | n=128 | n=512 |
|---|---:|---:|---:|
| Task(Int), worker возвращает 1 | 4.134 | 14.581 | 54.192 |
| Task с text-bearing struct, worker возвращает len | 3.476 | 14.246 | 53.823 |

Длина payload второго сценария равна n. Малое отличие между рядами нельзя
использовать как доказательство бесплатной capture/copy: OS launch/wait и шум
доминируют в этом workload. Статически capture + value-parameter struct copy
остаётся COST-05. В эту таблицу не включены TSan и instrumented timings.

### Найденные correctness-дефекты

Полное описание, severity и reproducer paths находятся в
[реестре поведения](behavior-audit.md#defect-registry).

- **KR-043**: contextual struct literal в field assignment / Canvas Vec2
  argument проходит frontend, но генерирует bare `{.field=...}` вместо typed
  C compound literal. GCC отклоняет код. Workaround — отдельный typed binding.
- **KR-044**: outline Canvas повторно смешивает один pixel: `circle` radius=0
  рисует 8 раз, `rect` 1×1 — 4. На непрозрачном чёрном фоне белый alpha=128
  даёт RGB 128 для `pixel`, 255 для `circle`, 240 для `rect`. Это не только
  checksum difference: значения framebuffer подтверждены диагностическим C.
- **KR-045**: UBSan подтвердил unchecked geometry: `fill_circle` radius=4e9
  переполняет signed `r*r`; pixel coordinate=1e30 вызывает out-of-range
  float→int64 conversion. Backend не возвращает coded runtime failure до UB.

UBSan: WSL/GCC 12.3, `-O1 -g -fsanitize=undefined,float-cast-overflow
-fno-sanitize-recover=all`. Оба process exit=1 с конкретным sanitizer report.
В измерительном проходе эти дефекты не исправлялись; регистрация не означает
появления ошибки в последнем commit. Последующий fix checkpoint ниже закрывает
KR-043..KR-045 и часть performance backlog.

### Приоритет и границы прохода

1. KR-045 — диапазоны координат и checked geometry arithmetic до raster loops.
2. KR-043 — expected-type lowering literals в field/method argument contexts.
3. KR-044 — каждый покрытый pixel смешивается один раз на primitive.
4. COST-08: clipping до raster loops, совместимый с coverage и alpha blending.
5. COST-06: сначала fs.list/args, затем fast reject Channel с сохранением locking.
6. COST-05: narrow subtree ownership и fresh struct/Task adoption с OOM atomicity.
7. COST-03: metadata для internal Text parameters/container elements.

`args()` статически использует тот же dup-then-store путь, что `fs.list`.
Отдельные counters для args в расширенном проходе не снимались: это кандидат,
а не ещё один измеренный сценарий. Стоимость OS thread launch сама по себе
не считается дефектом и не обосновывает добавление worker pool в ядро языка.

Новые opt-in reports проверяют результат и собирают показатели, но не закрепляют
желаемые оптимизированные budgets. После каждого исправления нужны постоянные
contract tests по числу scans/copies/allocations/attempted pixels, вместе с
lifetime, bounds, OOM и concurrency guards. Timing остаётся отчётом, не CI threshold.

Это расширенный проход основных типов, а не завершение всего аудита языка.
Window/presentation/input, Interrupt/RTOS, arbitrary nesting и inter-thread
contention здесь не измерялись. Sampling CPU percentages и peak/live allocation
timeline также не снимались. Наличие helpers само по себе не объявлено дефектом.

Проверено: 26 существующих cost/List/frame contract tests; 2 новых opt-in
report tests; 1 whole-program timing test. Все 29 успешны. Новые reports
покрывают 60 operation combinations, 12 Task timing combinations и 18
whole-program combinations. Пять repro-программ демонстрируют три **открытых**
KR-класса; они не входят в утверждение «29 tests прошли». Полный compiler,
CLI/TUI, документационный сайт и все sanitizers повторно не прогонялись.

```powershell
$env:SKADI_REQUIRE_NATIVE_TESTS = "1"
$env:SKADI_TYPE_AUDIT_REPORT = "1"
cargo test -p skadi-compiler --test type_cost_extended_report -- --nocapture --test-threads=1
```

Evidence: `target/type-cost-audit-20261008/extended-counters.csv`,
`task-timings.csv`, `program-timings.csv`, `environment.json`, `repros.json`,
`alpha-pixels.txt`, `canvas-ubsan.json` и logs. Эти target artifacts игнорируются
Git; в документации сохранены сводные числа и tracked reproducers в
`docs/repros/`. Repro sources можно компилировать `skadi-compiler --emit-c`,
затем GCC с обычными флагами; KR-045 запускать с указанным sanitizer и timeout.

## Fix checkpoint 2026-10-08

KR-043..KR-045 исправлены; COST-08 закрыт для headless rasterization.
fs.list/args больше не создают промежуточный Text перед List snapshot.
См. [контракт и результаты](CANVAS_IO_COST_FIXES_RU.md).

Baseline CSV в target/type-cost-audit-20261008 описывает прежнюю реализацию,
а не расходы после исправлений. Для текущих budgets используются постоянные
canvas_geometry_contracts и io_snapshot_cost_contracts, не пороги по времени.
При 512 directory entries аллокации уменьшились с 1025 до 513, copied bytes
с 10752 до 5632. Невидимый fill_rect 512×512 делает 0 attempted pixels вместо
262144. Args имеет тот же проверенный one-snapshot budget.

Остаются COST-06 Channel fast reject, COST-05 narrow subtree/Task adoption,
COST-03 metadata passing и неохваченные части COST-07. В дополнительных
комбинациях найден отдельный KR-046: method call через view-параметр struct
генерировал некорректный C. Это исторический статус этого checkpoint;
следующий receiver/Channel checkpoint закрыл KR-046 и native try_send fast reject.

## Receiver/Channel checkpoint 2026-10-08

KR-046 закрыт без cast-away const или скрытого копирования receiver.
Native try_send(Text/struct) перед snapshot делает nonblocking lock-protected
проверку closed/full. Enqueue повторяет проверку: preflight не резервирует slot.
Конкурентная смена состояния после preflight может по-прежнему потребовать copy
и последующий release. Успешные sends имеют дополнительную попытку lock;
универсальный CPU speedup этим изменением не заявляется.

При 512 заведомо отказавших sends Text длиной 512: allocations 512 -> 0,
scanned bytes 262144 -> 0, copied bytes 262656 -> 0. Для text-bearing struct
также закреплён zero snapshot-work budget. Scalar sends и blocking/timed sends
не менялись. ESP-IDF preflight проверяет только closed; fast full-queue reject
до allocation остаётся отдельным платформенным пунктом, без новой RTOS API.

Подробности: [receiver и Channel contract](RECEIVER_CHANNEL_FIXES_RU.md).
Следующие работы: COST-05 narrow subtree/Task ownership, затем COST-03 metadata.

## Struct checkpoint 2026-10-09

COST-05 реализован: setters готовят только заменяемый subtree и после успешной
подготовки обновляют соответствующие root owner slots. Fresh compatible owned
результаты принимаются без копии; named values сохраняют independent snapshot.
Worker принимает sole-owner capture без повторного копирования; context owner
slots очищаются до вызова worker, чтобы cleanup не освобождал переданное значение.

При 512 заменах Leaf с одним коротким Text и неизменённым parent Text на 512 bytes:
allocations 1024 -> 512, copied bytes 263680 -> 1024. При одном Task с Item(Text)
на 512 bytes worker allocation/copy 1/513 -> 0/0; parent capture budget прежний.
Это operation counters, не универсальный CPU speedup или новый heap profiler.
Task counters thread-local, без races общего измерителя.

См. [paired report и контракт](STRUCT_COST_REPORT_RU.md). Сохранены partial-copy OOM,
region placement и KR-042 scoped readers. Region budget поэлементно не возвращается.
Следующий пункт — COST-03 internal/container Text metadata.

## Text metadata checkpoint 2026-10-09

Known-input COST-03 slice реализован: private Text/Path value parameters передают
pointer и length одной парой; view использует metadata caller binding. List slots
имеют O(1) length через proven managed allocation header; storage layout/budget
не менялся. Len/index/slice и iteration не обходят payload ради длины.
Concat/join используют известные operand lengths; exact-sized concat/join/slice
initializers не сканируют собственный результат повторно.

При 512 queries по Text длиной 512 scanned bytes 262144 -> 0 для value/view/slot len.
512 slices по одному byte: scanned bytes 262656 -> 0, необходимые copied bytes
остались 512. Binary file capacity не подменяет first-NUL logical length.
Opaque returns/literals и legacy C helpers сохраняют scan fallback; общая
representation/producer-metadata работа не объявлена завершённой.

KR-047 обнаружен и закрыт: direct len отсутствующего Text List element вызывал
strlen(NULL), подтверждённый UBSan. Query helpers теперь NULL-safe, как прежние
safe function/temporary paths. См. [контракт и paired report](TEXT_METADATA_COST_REPORT_RU.md).

## Проверочный и lifecycle проход 2026-10-09 {#lifecycle-2026-10-09}

База `4962b7c`. Windows x86-64/GCC 15.2; ASan/UBSan/TSan — WSL/GCC 12.3.
Compiler/runtime не изменялись. Повторены fixes KR-043..047 и cost checkpoints,
добавлены cross-feature stress и numerical boundary probes. Это не полное
sampling-профилирование и не аудит всех возможных schedules/типов.

### Повторные измерения исправлений

`type_cost_extended_report`: 60 combinations (10 scenarios × 32/128/512 ×
O0/O2), semantic outputs проверены. Для всех строк ниже O0/O2 operation counts
совпадают. «До» — 8 октября, `7a5be63`; «после» — текущий commit. Это counts,
не время; allocator/syscall internals и implicit compiler copies не учитываются.

| Сценарий, n=512 | До | После | Что сохранено |
|---|---:|---:|---|
| Text parameter len: scanned bytes | 262144 | **0** | 512 scoped reader frames; payload copies/allocations=0 |
| Text List element len: scanned bytes | 262144 | **0** | Bounds/default checks |
| Full/closed Channel(Text): snapshot allocations | 512 | **0** | Все 512 sends отклонены, queue contents прежние |
| Те же sends: copied bytes | 262656 | **0** | OOM/preflight/enqueue race contracts отдельно зелёные |
| Малый Text subtree: copied bytes | 263680 | **1024** | Independent named Leaf snapshot |
| Малый Text subtree: allocations | 1024 | **512** | Parent payload не копируется; atomic failure сохранён |
| fs.list: allocations | 1025 | **513** | n names + array allocation; realloc=7 отдельно |
| fs.list: copied bytes | 10752 | **5632** | Одна независимая copy имени |
| Offscreen fill_rect 512×512: attempted pixels | 262144 | **0** | Canvas checksum не изменён |

Scalar-only subtree и Vec2 normalize/length allocation probes остались zero
heap/scan/copy/frame. File.read_all одного 512-byte файла: 1 allocation и 1
logical-length scan на 512 bytes; first-NUL contract не разрешает автоматически
приравнивать logical length к capacity. При successful Text Channel roundtrip
остаётся producer/receive bookkeeping: два strlen на `"payload"` в существующем
probe. Нулевой бюджет failed send нельзя переносить на accepted transfer.

Task timing отдельно повторён без counters и перекрывающихся sanitizer runs:
1 warmup, median 5 measured runs, O0/O2. O2 ms:

| Новый Task + wait на каждый элемент | n=32 | n=128 | n=512 |
|---|---:|---:|---:|
| Scalar result | 3.422 | 13.037 | 50.449 |
| Struct(Text), payload length=n | 3.312 | 13.016 | 50.295 |

Это примерно 0.10 ms/job для тривиальных OS-thread jobs на данном хосте.
Не worker-pool throughput, не promised latency, не доказательство zero copy
Task capture. Небольшое отличие рядов находится на уровне scheduler noise.

### Стресс-прогоны и safety

Обычные suites: 119 tests / 0 failures в 14 native modules. Подтвердились
contextual literals, Canvas geometry/alpha/range, borrowed receivers, fast reject,
I/O snapshots, narrow struct/Task ownership, Text metadata, Memory frontend/examples,
File и Task timeout/stop/close runtime. Это targeted suites, не полный compiler/CLI.

`tests/lifecycle_stress_audit.rs`:

- Четыре producers, 512 Message(Int,Text), capacity 1/8/64. Для каждого ID
  проверяются диапазон, отсутствие дубля, ожидаемый payload и полное покрытие.
  Blocking send — 8 повторов каждого O0/O2 binary; retry try_send с backoff —
  4 повтора. Итого последняя версия delivery probe: 72 process runs и 36864
  messages на каждый режим Native/ASan/TSan. Проверка — exact oracle, не только
  сумма ID. Worker-local scratch clear выполняется каждый шаг; очередь получает
  heap-owned Message, а не нелегально escaped region data.
- Отдельный negative frontend case сохраняет запрет отправки local-region
  owned Message: SC-SEM-080. Первоначальный region-send вариант стресс-сценария
  корректно отклонён и не назван runtime-дефектом.
- 128 циклов grow + child region + Text List + scalar List + clear; проверяется
  независимый checksum 1050624. O0/O2, по 3 запуска; LSan без leaks.
- 32 последовательных cancellation cycles: blocked Text send отменяется,
  pending snapshot освобождается, ранее принятый `"occupied"` остаётся в очереди.
  O0/O2, по 8 запусков; повторные stop/wait/close безопасны.

Windows native: 4 новых positive/negative tests зелёные. WSL selected
ASan/UBSan matrix: 120 tests / 0 failures, включая эти 4; positive sanitizer
control отдельно прошёл, leak detection включён. Existing TSan script:
48 tests / 0 failures (включая control обнаружения намеренной race); 4 новых
lifecycle tests отдельно прошли. Финальный retry delivery variant дополнительно
прогнан Native, ASan и TSan. Эти filtered rechecks не добавляют уникальных tests.

Новые positive stress cases включены в ASan contracts и TSan runtime списка
`scripts/run_sanitizer_audit.sh`. Полный script после добавления строки повторно
не запускался: те же cases проверены отдельно в требуемых режимах. Измерения
скорости не используют sanitizer binaries.

### Находки и текущее состояние

**KR-048, high memory safety.** Межпроцедурный Memory.clear был отмечен как
ограничение модели; теперь подтверждены два конкретных failing сценария:

Checkpoint 2026-10-12: закрыт frontend-анализом clear effects, без GC или новых
runtime checks. Active suite `memory_clear_effects` проверяет caller invalidation,
active placements, транзитивные/рекурсивные вызовы, методы, временные factory
readers, recovery, aliases и повторение циклов. Ниже сохранены исходные
наблюдения аудита. [Текущий контракт](internal/MEMORY_CLEAR_EFFECTS_RU.md).

1. `reset(arena_memory)` внутри active `place`, затем чтение local Text.
2. Region Text возвращается factory, clear через `reset` выполняется уже вне
   placement, затем caller читает возвращённое значение.

Оба проходят frontend. Growth buffer освобождается, metadata/value caller
остаётся доступной; ASan фиксирует heap-use-after-free. Два tracked reproducers
в `docs/repros/memory-clear*.skd` подтверждены при O0 и O2: 4 failures, exit=1.
Два ignored safety tests ожидают frontend rejection либо controlled Memory
failure до invalid access; их явный запуск сейчас **красный**. Только guard
active-region clear недостаточен: необходимо закрыть второй вариант и
transitive clear effects/aliases, не сломав legitimate clear/reuse и cleanup.

**KR-049, numerical correctness; не UB.**
Checkpoint 2026-10-12: дефект закрыт shared hypotf/scaled normalization;
описание ниже сохраняет исходные наблюдения аудита. Active regression в
unicode_vector_sources, O0/O2 и ASan/UBSan; numeric_range_audit explicit repro зелёный.

Исходно векторы с компонентами
`(3e20,4e20,0,0)` либо `(3e-30,4e-30,0,0)` конечны, ненулевые; их нормы
`5e20`/`5e-30` и unit components ~0.6/0.8 представимы в f32.
Текущий `sqrtf(dot(v,v))` получает Inf/0 на промежуточном f32 square,
normalize выдаёт zero. Все 6 independent direction predicates false на O0/O2.
Tracked `repros/vector-norm-range.skd`, ignored `numeric_range_audit`.
Нужен scaled norm/normalization или явно ограниченный checked domain.
Это не требование, чтобы `length_sq` возвращал непредставимое значение,
и не blanket запрет IEEE overflow в scalar math.

Реестр/приоритет: [behavior audit](behavior-audit.md#defect-registry).
KR-001..049 закрыты соответствующими suites и последующими checkpoints.
Known-defect repro failures не входят в «зелёные» counts выше.

### Evidence и повторение

Raw logs/counts/timings и snapshots существующих TSan logs:
`target/audit-20261009/`. `summary.json` отделяет success suites, filtered
повторы и expected failing KR tests. `kr048-variants.json` содержит полные
ASan reports и source hashes; `vector-norm-range.json` — actual/expected
predicates. Target artifacts игнорируются Git; сводные числа и repro sources
сохранены в tracked документации. Результаты 8 октября не перезаписаны.

```powershell
$env:SKADI_REQUIRE_NATIVE_TESTS = "1"
cargo test -p skadi-compiler --test lifecycle_stress_audit -- --nocapture --test-threads=1
$env:SKADI_TYPE_AUDIT_REPORT = "1"
$env:SKADI_TYPE_AUDIT_OUTPUT_DIR = "target/audit-20261009"
cargo test -p skadi-compiler --test type_cost_extended_report -- --nocapture --test-threads=1
```

Для positive sanitizer gates — existing script inside WSL. Для KR-048 явно
задать `SKADI_AUDIT_SANITIZERS=address,undefined`, working CC/require flags,
ASAN_OPTIONS и выполнить `--test lifecycle_stress_audit -- --ignored --nocapture`.
Для KR-049 — `--test numeric_range_audit -- --ignored --nocapture`.
Эти ignored tests сохраняют исторические repro аудита; текущие обязательные
регрессии активны в `memory_clear_effects` и `unicode_vector_sources`.

Не проверялись физический Window/presentation/input, embedded RTOS/Interrupt,
все возможные schedules, полное live-allocation timeline и все numerical domains.
Сохраняются отдельные gaps, перечисленные в COST-07; этот проход не объявляет
язык полностью безопасным или весь аудит завершённым.

## Unicode File/Path checkpoint 2026-10-28 {#file-path-2026-10-28}

Порядок: статический аудит → исходные counters/timings → небольшие исправления
подтверждённых расходов → повторные измерения и проверки отказов. Только desktop
Windows и POSIX; embedded и остальные части COST-07 этим не закрываются.

### Статическая карта текущей реализации

Обозначения: b — байты файла/Text; p — байты пути; e — число имён;
s — сумма байтов имён. Это работа runtime, не обещание времени ответа ОС.

| Операция | Необходимая работа | Результат аудита |
|---|---|---|
| `read`, `File.read_all` | O(b), чтение, проверка UTF-8 и построение owning Text; геометрический scratch | Устранена промежуточная копия блока, когда в scratch уже есть место. Число/размер аллокаций не изменены |
| Повторный `File.read_all` | Новое чтение с начала файла | Контракт, не кеш: сохраняйте полученный Text для повторной обработки |
| `write`, `File.write` | Запись известных байтов без копии payload/UTF-8 scan | Лишней работы с Text не обнаружено. `File.write` сохраняет flush как границу сообщения об ошибке; это не fsync и не транзакция |
| `fs.open`, `fs.is_dir` | O(p) boundary validation; Windows UTF-8 → UTF-16; обращение к ОС | Удалён дублирующий NUL scan Windows-пути. Одна проверка сохраняется; POSIX не получает Unicode-конверсию |
| `fs.join` | O(p_left+p_right), один независимый Path | По одному NUL scan и копии каждой части; одна аллокация результата. OS calls и Unicode scans отсутствуют |
| `fs.list` | O(e+s), независимые имена и геометрический backing | На Windows два временных wide-буфера заменены одним с местом для суффикса. Удалены copy/wcslen каталога и повторный NUL scan; owning snapshot каждого имени сохранён |
| Передача Path в query/I/O | Guard + сохранённая byte length | Измерения с заранее созданным Path не обнаружили payload copy/UTF-8 scan аргумента |

Windows-конверсия всё ещё имеет query-size и conversion calls: размер UTF-16
не равен числу UTF-8 байтов. Проверка NUL и кодировки на границе ОС необходима.
Кеширование результатов `stat`/directory listing не вводится: файловая система
может измениться. Отказ не подменяется частичным успешным результатом.

### Счётчики до и после

`tests/file_path_cost_contracts.rs` использует текущий checked Unicode backend
и обычные source-программы. 24 сценария при O0/O2: чтение/запись через оба API,
join, open/close, is_dir и list; размеры файлов 4 КиБ/64 КиБ/1 МиБ, части пути
32/128/512 байт, 1/64/1024 повторов query/open, 0/16/128 имён каталога.
Подготовка аргументов и вывод показателей вынесены за измеряемый интервал.

`tests/support/file_path_probe.rs` считает запросы Unicode allocator (включая
region context), сумму requested bytes, explicit memcpy, размеры диапазонов
memchr, strlen/wcslen, UTF-8 measure и checkpoint traversal. Это **не peak RSS**,
не все malloc libc/ОС и не физический трафик памяти. Для memchr учтён весь
запрошенный диапазон; на валидных путях без NUL он просматривается полностью.
Implicit struct/ABI copies не учитываются. Counters однопоточные, timing-программы
собираются отдельно без instrumentation.

| Чтение ASCII, оба API/ОС, O0/O2 | memcpy до, байт | memcpy после, байт | Изменение |
|---|---:|---:|---:|
| 4 КиБ | 8 192 | 8 192 | Без изменения: свободной capacity ещё нет |
| 64 КиБ | 192 512 | 147 456 | −23,4% |
| 1 МиБ | 3 141 632 | 2 129 920 | −32,2% |

Аллокации чтения не выросли: `File.read_all` — 2/6/10, builtin `read` на Windows
добавляет один временный wide-path buffer. Сумма requested bytes `File.read_all`
на x86-64 — 8 249/192 569/3 141 689, до и после одинакова.
Нулевой копии, меньшего peak heap или меньшего region budget это исправление
**не обещает**: scratch growth и построение финального Text остаются.

Windows, каталог с ASCII-именем длиной 11 и именами entries длиной 10:

| Операция | До | После |
|---|---:|---:|
| `fs.is_dir`, 1024 повторения: NUL scan bytes | 22 528 | 11 264 |
| `fs.open`, 1024 повторения: NUL scan bytes | 24 576 | 12 288 |
| `fs.list`, пустой каталог: allocations / requested bytes | 2 / 52 | 1 / 28 |
| `fs.list`, 16 имён: allocations / memcpy bytes | 21 / 214 | 20 / 192 |
| `fs.list`, 128 имён: allocations / memcpy bytes | 136 / 2 006 | 135 / 1 984 |

У всех вариантов записи explicit Text copy и UTF-8 scan равны нулю. `File.write`
не выделяет Unicode storage; whole-file `write` на Windows выделяет только
временный путь. `fs.join` остаётся одной аллокацией и копией каждого операнда
один раз. POSIX fs.list/open/is_dir budgets не изменились.

### Полные программы и границы вывода

Среда: Windows x86-64, MinGW GCC 15.2.0; Linux x86-64 в WSL, GCC 11.4.0.
По одному warm-up и медиане трёх запусков. Каждый read_batch читает суммарно
16 МиБ файла выбранного размера. Workflow дополнительно пишет результат,
получает 16 имён, выполняет join и is_dir. Наименьший файл означает больше
системных вызовов, а не только другой размер буфера. Это тёплый файловый кеш,
не замер холодного диска. Всего 6 сценариев на один процесс; process duration
в CSV относится ко всему процессу, не отдельному внутреннему интервалу.

Медианы O2, миллисекунды, до → после:

| Сценарий / размер файла | Windows | WSL Linux |
|---|---:|---:|
| Read batch / 4 КиБ | 199,55 → 176,45 | 58,26 → 61,17 |
| Read batch / 64 КиБ | 62,72 → 52,77 | 56,27 → 54,77 |
| Read batch / 1 МиБ | 33,21 → 33,61 | 65,15 → 66,22 |
| Workflow / 4 КиБ | 3 395,51 → 3 002,10 | 945,39 → 839,70 |
| Workflow / 64 КиБ | 281,97 → 245,63 | 112,49 → 92,04 |
| Workflow / 1 МиБ | 51,97 → 49,39 | 83,38 → 80,64 |

Это наблюдения одного окружения, не доказательство универсального ускорения:
соседние процессы/кеш/ОС вносят шум; часть read-only сценариев не ускорилась.
Подтверждённый результат — меньше копий и повторных проходов, без ухудшения
асимптотики и без новых аллокаций. Timing thresholds в CI не добавлены.

### Гарантии и оставшиеся расходы

Чтение сначала готовит отдельный результат. Невалидный UTF-8, I/O failure,
ошибка закрытия, превышение profile limit и OOM не заменяют destination частично.
До роста capacity по-прежнему читается пробный блок: EOF на границе capacity
не требует новой аллокации. Win32/errno причина фиксируется до освобождения
временных буферов. Все ветки сохраняют прежнее владение handles и cleanup.

Дополнительные регрессии проверяют 14 размеров около границ 4/8/16/64 КиБ,
UTF-8 с многобайтными символами и NUL, побайтовый write roundtrip, supplementary
Unicode в пути, trailing separator и неизменность исходного Path. Существующие
I/O/resource/filesystem/write/error-details suites проверяют partial read,
allocation failures, region escape/reset, ограничения профиля и ErrorInfo.

Итог targeted run: Windows — 65 содержательных тестов, Linux/WSL с
ASan+UBSan и leak detection — 69; все зелёные, C cases выполняются при O0/O2.
Разница включает POSIX-only проверки. Дополнительно в каждом запуске есть
зарегистрированный timing-report test, который без report directory сразу
возвращается (итоги Cargo: 66 и 70 passed соответственно). Timing-прогоны
до/после выполнены отдельно без санитайзеров. Полный suite языка не запускался.

Остаются намеренные расходы: финальный owning Text, промежуточный scratch,
индекс Unicode для не-ASCII текста, снимки имён каталога. Bump-region allocations
не возвращают бюджет при individual release: scratch и временные пути, выделенные
в регионе, занимают его до `Memory.reset()`/выхода. Этот проход не меняет allocator
или регионный контракт и не вводит GC/скрытый кеш.

Raw evidence: `target/file-path-cost-audit/{windows,linux}-{before,after}/`:
operations/timings CSV, source Skadi/C и compiler environment. Эти artifacts
игнорируются Git; существенные числа сохранены выше.

Повторение (значение report directory выбирайте новым, чтобы не затереть baseline):

```powershell
$env:CARGO_TARGET_DIR = "target/file-path-cost-dev"
$env:SKADI_REQUIRE_NATIVE_TESTS = "1"
$env:SKADI_FILE_PATH_REPORT_DIR = "target/file-path-cost-audit/local"
cargo test --test file_path_cost_contracts -- --nocapture --test-threads=1
Remove-Item Env:SKADI_FILE_PATH_REPORT_DIR
```

Обычный тестовый запуск без report directory выполняет budgets и correctness,
но не долгие timing-прогоны. Для ASan/UBSan в WSL задайте
`SKADI_AUDIT_SANITIZERS=address,undefined`, `ASAN_OPTIONS=detect_leaks=1:halt_on_error=1`
и `UBSAN_OPTIONS=halt_on_error=1:print_stacktrace=1`; report directory не задавать.

## Unicode Memory checkpoint 2026-10-28 {#memory-2026-10-28}

Статический аудит → исходные measurements → подтверждённые исправления →
повторные measurements и safety checks. Измерения desktop Windows и WSL Linux;
hardware/embedded execution и остальные части COST-07 этим не закрываются.

### Статическая карта и подтверждённые расходы

| Участок | Стоимость и вывод |
|---|---|
| Fixed/static allocation | Bump + header/alignment, O(1); нет host allocation при наличии места. Static занимает static storage, а не «нулевую память» |
| Child | Резерв в parent через его allocator; parent может вырасти. Child reset/destroy не перематывает parent |
| Dynamic init | Один malloc начального буфера; сами region metadata остаются scope-local |
| Growth, до | Два host allocation на chunk: calloc metadata + malloc buffer. Повторное удвоение от `max(first.capacity, minimum)` может дать больший резерв, чем `max(2*current.capacity, minimum)` |
| Growth, после | Один malloc для metadata + выровненного buffer; расчёт capacity O(1), без обхода chunks. Старые buffers не копируются/не перемещаются |
| Text assignment/concat | Новый owning immutable Text. Повторный rebind расходует регион до reset; не объявлен дефектом allocator |
| Text transfer region/heap | Одна независимая clone metadata/checkpoints/payload, без повторной UTF-8 проверки; необходима для lifetime |
| Text List copy в одном регионе | Отдельный mutable backing, immutable payload reuse; новых копий payload не обнаружено |
| List growth | Новый backing и копия старых слотов; old backing остаётся в bump budget. Geometric growth даёт линейную суммарную работу |
| Reset/destroy | O(chunks), без обхода отдельных значений. Reset освобождает growth allocations, сохраняет first buffer и сбрасывает offset/failure |

Объединённый growth allocation имеет выровненный prefix `SkMemoryGrowth`.
На x86-64 это 48 байт вместо прежних 40 байт отдельного SkMemoryChunk; layout
inline chunk/SkMemoryRegion не вырос. Две возможности отказа при создании
одного growth-chunk сведены к одной. Fault suite теперь проверяет отказ первого
и следующего growth allocation, а не больше не существующий «второй malloc
одного chunk». Неудачный рост не публикует chunk и не портит старые данные.
Overflow capacity+prefix отклоняется до malloc.

### Методика и счётчики

`tests/memory_cost_contracts.rs`, текущий checked Unicode backend, O0/O2:
24 source-сценария — fixed/static/grow concat, regional Text List construction/copy,
heap↔region и region↔region Text transfers при n=32/128/512, а также три цикла
read/reset для файлов 4 КиБ/64 КиБ/1 МиБ. Подготовка аргументов, initial Memory
и вывод counters находятся вне измерительного интервала.

`tests/support/memory_probe.rs` считает malloc/calloc calls, requested bytes,
peak дополнительных live host bytes, Unicode regional requests, bump increments,
explicit memcpy, growth calls и старые growth-loop iterations. Все runtime
host allocations/free отслеживаются и вне интервала; exit guard требует нулевой
остаток. Выравнивание probe wrapper сохраняется через max_align_t.

Peak — сумма одновременно живых **запрошенных** размеров инструментированных
runtime host allocations сверх baseline, не RSS и не allocator internal overhead.
Probe headers в цифры не входят. Системные/CRT allocations внутри библиотек
не перехватываются. Bump increments включают header/alignment, но не unused tails
chunks; это сумма потребления, не live пользовательские данные. Counters
однопоточные. Перехватчик меняет стоимость malloc, поэтому timings снимаются
другой, неинструментированной программой.

Обе x86-64 среды дали одинаковые operation counters при O0/O2.

| Growing concat: число значений | Host calls до → после | Requested/live peak bytes до → после | Growth loop steps до → после |
|---|---:|---:|---:|
| 32 | 8 → 5 | 3 970 → 4 208 | 10 → 0 |
| 128 | 12 → 7 | 16 242 → 16 592 | 21 → 0 |
| 512 | 16 → 9 | 65 090 → 65 840 | 36 → 0 |

Компромисс: новая capacity sequence может использовать на один chunk больше.
В этих небольших uniform-сценариях резерв вырос на 6,0%/2,2%/1,2%, хотя host
calls стало меньше. Нет обещания, что каждый workload занимает меньше памяти
или что суммарные calls уменьшаются ровно вдвое. Один host allocation на каждый
новый chunk закреплён тестом.

| Read/reset, три цикла | Host calls до → после | Peak extra live bytes до → после |
|---|---:|---:|
| 4 КиБ | 12 → 6 | 12 674 → 12 576 |
| 64 КиБ | 24 → 18 | 349 024 → 262 368 |
| 1 МиБ | 36 → 30 | 5 592 496 → 4 256 160 |

Для 1 МиБ снижение пика — 23,9%. Суммарно requested за три цикла:
16 777 488 → 12 768 480 байт. Bump consumption и копируемые bytes не изменились:
буферы чтения всё ещё занимают регион до reset, исправлена избыточная capacity
growth-chunks, а не lifetime allocator. Это не zero-copy и не возврат временных
данных в процессе placement.

Fixed/static concat не делают host allocations после инициализации. Для
32/128/512 значений потребляется 3 583/14 335/57 343 bump bytes, хотя сам UTF-8
payload каждого значения — 6 байт. Заголовки, metadata и alignment существенны
для множества крошечных Text; их изменение требует отдельного обоснования.

Самостоятельный перенос Text длиной 33/129/513 scalars делает соответственно
69/277/1 093 байта explicit memcpy для checkpoints/payload/NUL ровно один раз;
заголовок присваивается отдельно. Heap destination
делает одно host allocation, заранее созданный fixed-region destination — ноль.
Regional Text List на 32/128/512 слотов с одним текстом и отдельной копией List
делает 6/8/10 региональных запросов; payload копируется только при первоначальном
concat, остальные memcpy относятся к растущему backing.

### Полная программа

128 циклов build Text List → scope exit → reset, размер партии 64/512/4096.
Один warm-up, медиана трёх запусков, отдельные internal/process intervals.
Process time включает все шесть сценариев, запуск и teardown. Windows x86-64
MinGW GCC 15.2.0; WSL Linux x86-64 GCC 11.4.0. Санитайзеры и probe выключены.

O2, миллисекунды, до → после:

| Сценарий / размер партии | Windows | WSL Linux |
|---|---:|---:|
| Fixed / 64 | 0,960 → 0,921 | 0,517 → 0,521 |
| Grow / 64 | 1,099 → 1,085 | 0,605 → 0,579 |
| Fixed / 512 | 7,218 → 7,086 | 4,052 → 4,121 |
| Grow / 512 | 10,293 → 9,850 | 4,206 → 3,871 |
| Fixed / 4096 | 58,458 → 55,147 | 32,363 → 32,006 |
| Grow / 4096 | 71,825 → 65,186 | 32,591 → 31,189 |

Fixed не получил нового алгоритма, но его времена тоже изменились: окружение
шумит. Эти observations не доказывают универсальный процент ускорения и не
являются CI thresholds. Достоверные выводы — устранение второго allocation
на chunk и growth loop, уменьшение excess reservation в read/reset и явный
компромисс для маленьких uniform allocations.

### Safety и повторение

Native regression проверяет alignment, двадцать живых буферов после многократного
роста, сохранность active child, injected malloc failure, overflow rejection,
reset/reuse и нулевой live остаток. Существующие Unicode Memory/region и reset
effects suites проверяют copy lifetime, partial OOM, failed List reserve, stale
values и active placements. Shared runtime используется обоими backend:
legacy fault suite и emitted-C fingerprint обновлены под новую реализацию,
не отключены. Full language suite не запускается на каждый cost checkpoint.

Пять targeted suites (`fault_contracts`, `memory_clear_effects`,
`memory_cost_contracts`, `unicode_memory_regions`, `unicode_text_memory`) зелёные
на Windows и Linux/WSL с ASan/UBSan/leak detection: по 57 содержательных tests
и одному отключённому без report directory timing-test (Cargo reports 58 passed).
Отдельно зелёные shared runtime fingerprint и прежний geometric growth budget.
Все native C случаи выполняются при O0/O2. Полный language suite не запускался.

Evidence: `target/memory-cost-audit/{windows,linux}-{before,after}/` с CSV,
Skadi/C source и compiler environment; safety logs рядом. Target artifacts
игнорируются Git, существенные результаты сохранены здесь.

```powershell
$env:CARGO_TARGET_DIR = "target/memory-cost-dev"
$env:SKADI_REQUIRE_NATIVE_TESTS = "1"
$env:SKADI_MEMORY_REPORT_DIR = "target/memory-cost-audit/local"
cargo test --test memory_cost_contracts -- --nocapture --test-threads=1
Remove-Item Env:SKADI_MEMORY_REPORT_DIR
```

Без report directory timing-test сразу возвращается; operation budgets и native
safety test выполняются обычно. Для ASan/UBSan в WSL включить
`SKADI_AUDIT_SANITIZERS=address,undefined`, leak detection и halt-on-error,
а report directory не задавать. Embedded hardware, arbitrary concurrency
schedules и performance больших nested aggregates остаются отдельной работой.

## Desktop Task/Channel checkpoint 2026-10-28 {#task-channel-2026-10-28}

Memory checkpoint закоммичен отдельно как `b3d3298`. Ниже — следующий проход:
статический анализ → исходные замеры → исправления подтверждённых расходов →
повторные замеры, ownership/failure/cancellation проверки и санитайзеры.
Без worker pool, скрытой очереди Task, нового scheduler или изменения snapshots.

### Статическая карта

| Операция | Необходимая работа | Подтверждённое лишнее / результат |
|---|---|---|
| Task launch | Owning envelope, captures, native thread, synchronization state | Desktop выделял отдельный 16-byte SkTaskLaunch для task/entry. Entry теперь хранится в уже существующем SkTask; одна allocation/free пара удалена |
| Text capture | O(bytes + checkpoints), independent heap clone | Один payload allocation, без UTF-8 revalidation; сохранено |
| List capture | O(elements + нужные managed payloads), independent mutable backing | Named Int List копируется один раз; fresh storage может передаваться. Existing payload suites проверяют compound ownership |
| Wait | Native join, распространение failure, получение результата | Same-allocator owning result может быть принят без копии; региональный результат копируется. Join не заменяется detach |
| Scalar queue send/receive | Lock, два memcpy payload через кольцевой buffer, notification | Steady-state host allocations и Unicode scans отсутствуют |
| Scalar try_send | Один try-lock и попытка публикации | Удалён preflight try-lock, не защищавший snapshot: у POD его нет |
| Managed try_send | Evaluate argument, preflight, snapshot, публикация | Preflight сохранён; full/closed/busy reject existing payload не копирует. Race после preflight может потребовать snapshot/drop |
| Blocking/timed managed send | Prepare owning snapshot, wait/publication, cleanup при отказе | Подготовка перед timeout/closed — текущий контракт; не «оптимизирована» ценой смены порядка эффектов |
| Queue timeout 0ns | Проверка queue state под lock, немедленный status при отсутствии места/данных | Удалено построение deadline и чтение часов. Positive timeout и budget до lock acquisition не сдвинуты |
| Channel create/destroy | Два calloc, sync primitives; очистка unread owning messages | Отдельного constructor benchmark в этом проходе нет; не заявляем его оптимальным или allocation-free |

Desktop entry/context публикуются до CreateThread/pthread_create, остаются по
стабильному адресу до join. Удаление launch allocation не меняет ownership.
SkTask вырос на один указатель (8 байт x86-64): он остаётся до завершения Task,
тогда как прежний launch-object освобождался в начале worker. Общая сумма
requested bytes в измеренных envelope уменьшилась на 8 байт/Task; steady-state
envelope стал на 8 байт больше. OS thread stacks/TCB и CRT internals не измерены.
ESP task launch implementation не менялась.

### Измерения операций

`tests/concurrency_cost_contracts.rs` и `tests/support/concurrency_probe.rs`:
30 source-сценариев при O0/O2, n=32/128/512. Task captures scalar/Text/Int List,
scalar try-send/receive, zero-timeout send/receive, Text/List snapshots и
full/closed/zero-timeout full reject. На payload размер выполняется 8 Task или
8 успешных managed message pairs; число scalar/reject повторений равно n.

Counters atomic, включая host allocation/free/live peak, memcpy, UTF-8 measure,
preflight/raw operations, clock API calls и launch attempts. Begin/end вызываются
controller после join предыдущих workers; сами snapshots counters не используются
конкурентно. Exit guard проверяет нулевой остаток runtime host allocations.
Peak — дополнительные live requested bytes сверх исходных значений, не RSS,
не все OS allocations, не thread stack reservation. Probe сохраняет max_align_t
alignment; его tracking headers исключены из отчёта. Timings без instrumentation.

Windows x86-64 MinGW GCC 15.2.0 и WSL Linux GCC 11.4.0 дали одинаковые counts
в этих сценариях; envelope requested bytes/peak отличаются по platform layout.
Ниже requested bytes и peak для Windows, n=512:

| Восемь Task | Host allocations до → после | Requested bytes до → после | Peak extra bytes до → после |
|---|---:|---:|---:|
| Scalar | 16 → 8 | 1 216 → 1 152 | 152 → 144 |
| Text, 512 Unicode scalars | 24 → 16 | 10 888 → 10 824 | 1 361 → 1 353 |
| Int List, 512 элементов | 24 → 16 | 18 240 → 18 176 | 2 280 → 2 272 |

Размеры 32/128/512 не меняют число capture/envelope allocations; requested
storage и payload copy bytes растут линейно. UTF-8 revalidation bytes во всех
измеренных операциях равны нулю.

| Queue, 512 попыток или 8 managed pairs | До | После |
|---|---:|---:|
| Scalar try-send preflight calls | 512 | 0 |
| Scalar raw try-send calls | 512 | 512 |
| Zero-timeout scalar pair clock API calls | 1 024 | 0 |
| Text send_for(0ns), full queue, clock API calls | 512 | 0 |
| Existing Text full/closed try_send allocations/copy bytes | 0 / 0 | 0 / 0 |
| Text successful pairs, payload allocations | 8 | 8 |
| Int List successful pairs, backing allocations | 8 | 8 |

Full queue send_for(0ns) с Text по-прежнему создаёт 512 snapshots и освобождает
их при отказе; maximum одновременно живого snapshot один, не 512. Для n=512
это 606 720 requested bytes суммарно и 1 185 peak extra bytes. Threshold/GC не
добавлены, ошибка не становится скрытым изменением порядка вычисления аргумента.

### Полные программы

Четыре сценария, n=64/512/4096, O0/O2, warm-up + медиана трёх запусков:
native run/wait n раз; 32*n scalar try-send/receive pairs; 32*n zero-timeout pairs;
producer Task и caller-consumer с channel capacity 16 и n сообщений.
Process duration включает все 12 сценариев и teardown; internal duration
снимается отдельно. Это не одинаковое число сообщений во всех сценариях.

O2, n=4096, миллисекунды, до → после:

| Сценарий | Windows | WSL Linux |
|---|---:|---:|
| 4096 Task run/wait | 417,717 → 412,067 | 370,447 → 348,964 |
| 131072 scalar try pairs | 5,523 → 4,087 | 4,819 → 3,474 |
| 131072 scalar zero-timeout pairs | 4,618 → 4,304 | 9,504 → 4,256 |
| 4096 сообщений producer/consumer | 0,546 → 0,541 | 15,000 → 14,658 |

Это наблюдения одного окружения, не универсальная гарантия ускорения. Для
маленьких сценариев scheduler noise особенно заметен; native thread creation
остаётся намного дороже удалённого malloc. Queues не объявляются lock-free,
fairness и latency не выводятся из этих throughput measurements.

### Regression coverage и обнаруженный frontend gap

Дополнительный stress запускает пять producers на одном канале capacity 1:
проверяются все 320 сообщений, порядок/отсутствие дублей внутри каждого producer,
сумма и cleanup leases/allocations. Это safety
coverage, не сравнительный MPSC benchmark. Другой regression фиксирует
однократное вычисление scalar try_send argument, full/closed/drain status,
zero-timeout receive/send и ErrorReason. Существующие source suites покрывают
partial captures, envelope/native creation failures, timeout/retry/stop, blocked
send cancellation, failed publication race, region receive, compound snapshots
и отдельные Text/List value semantics.

Финальная сверка 2026-10-29: пять targeted suites зелёные на Windows и WSL
ASan/UBSan с leak detection — по 54 содержательных tests, плюс возвращающийся
без report directory timing-test (Cargo reports 55 passed). Отдельный TSan
прогон новых budgets и safety cases зелёный, включая пять producers, вместе
с отрицательным контролем. Shared emitted-runtime fingerprints обновлены и
проверены; ESP runtime fingerprints при этом не изменялись этим проходом.
Отдельный regression после этого прогона проверяет отказ native thread creation
после sync setup с owning Text/List captures и Channel owner: Windows и WSL
ASan/UBSan зелёные, worker не стартует, runtime allocations освобождаются.

**TC-FRONTEND-01 (закрыт 2026-10-29, отдельным frontend fix после cost pass).**
Исходно `new Int value = queue.receive_for(0ns) on error { return 1 }` отвергалось как
SC-SEM-030 «unknown function ... in fallible declaration». Раздельные declaration
и assignment поддерживаются и используются в benchmark. Это несовпадение
поверхностей, не запрет timeout для scalar payload. Tracked repro:
`docs/repros/channel-scalar-receive-declaration.skd` теперь является активной
positive regression. Checked declaration и assignment используют общий validator
receive/receive_for: receiver ownership, arity и Duration проверяются одинаково.
Для receive_for handler получает timed context и ErrorInfo; существующие explicit
type/terminating-handler и scope rules checked-деклараций сохранены. Поддержка
включена в текущем Unicode backend, без расширения тестового legacy ABI.

`tests/checked_channel_declarations.rs` проверяет исходный repro и formatter,
scalar/Float/f64, borrowed receivers, Text/Path/List/struct ownership, regional
copy/OOM, timeout/closed, typed user error propagation и отрицательные формы.
Отдельный CLI regression покрывает format/check/build/run/quick-run и import.
Runtime очереди и модель таймаутов не менялись этим frontend исправлением.

Проверка fix: 79 distinct selected core tests зелёные Windows и WSL
ASan/UBSan с leak detection (10 новых + соседние Channel/recovery/ErrorInfo/
Memory effects suites). Дополнительно зелёные один official CLI regression,
TSan worker regression, `cargo clippy --lib -- -D warnings` и strict HTML build.
Полный language/CLI suite не запускался. Логи: `target/checked-channel-declarations*`.

### Evidence и границы

Raw CSV, generated Skadi/C и environment:
`target/concurrency-cost-audit/{windows,linux}-{before,after}/`.
Логи targeted tests и sanitizers рядом. Значимые результаты сохранены здесь;
target artifacts игнорируются Git.

```powershell
$env:CARGO_TARGET_DIR = "target/concurrency-cost-dev"
$env:SKADI_REQUIRE_NATIVE_TESTS = "1"
$env:SKADI_CONCURRENCY_REPORT_DIR = "target/concurrency-cost-audit/local"
cargo test --test concurrency_cost_contracts -- --nocapture --test-threads=1
Remove-Item Env:SKADI_CONCURRENCY_REPORT_DIR
```

Без report directory timing-test сразу возвращается, budgets и safety tests
выполняются. ASan/UBSan и TSan запускать в WSL раздельно, без report directory,
с соответствующим `SKADI_AUDIT_SANITIZERS` и halt-on-error. TSan negative control
теперь использует startup barrier и повторные намеренно несинхронизированные
записи: прежняя one-shot гонка один раз не была обнаружена. Контроль не отключён
и по-прежнему требует настоящий `ThreadSanitizer: data race` report.

Остаются отдельные измерения constructor/large queue capacity, timed positive
contention, sustained MPSC/MPMC throughput и Task return-heavy workloads. Большие
nested managed records рассмотрены следующим отдельным checkpoint. Embedded
hardware не проверялся; full language suite не запускался. Этот desktop slice
не закрывает весь COST-07.

<a id="nested-records-2026-10-29"></a>
## Unicode nested records: 2026-10-29

Статический аудит → paired measurements → исправление подтверждённых расходов.
Текущий Unicode backend, не исторические byte backend numbers из
[struct report от 9 октября](STRUCT_COST_REPORT_RU.md). Syntax, public C carrier
layout и самостоятельность значений не менялись; GC/refcount для struct не добавлены.

### Подтверждённая лишняя работа

Вложенный record хранился inline. Его `empty` сначала обнулял root целиком, затем
повторно создавал пустые дочерние records. Публичный transactional `copy` делал
это снова на каждом уровне, хотя внешний fresh результат уже готов и владеет
cleanup. На цепочке глубины d рекурсивный `empty` имел квадратичный номинальный
объём обнуления inline поддеревьев. Поскольку `copy` повторял `empty` на каждом
уровне, суммарный nominal volume в этой форме рос кубически; helper calls и
cleanup — квадратично. Это оценка generated C до optimizer, не физических записей
памяти или времени исполнения. Для вложенных literals добавлялись временные
owners и `take` каждого поддерева. POD-only records также проходили рекурсивный
cleanup без освобождаемого payload.

Теперь root обнуляется один раз, приватный `init` только устанавливает allocator
metadata по managed полям. Приватный `copy_fields` заполняет уже подготовленный
fresh record; одна внешняя транзакция освобождает частичный результат при отказе
и заменяет target только при успехе. POD-only copy — carrier assignment, drop —
пустая операция. Вложенные literals сразу заполняют свои поля в свежем root,
без промежуточных owners. Порядок вычисления полей не изменён.

Необходимые payload snapshots сохранены. Обычный параметр по значению не стал
скрытым borrow; named argument снимает свой снимок до вычисления последующих
аргументов. `view` использует прежний pointer ABI без owning-копии. Fresh results
могут передаваться без payload-copy при совместимом allocator; переход между
регионами по-прежнему требует независимого хранения. Это не обещание отсутствия
implicit C struct/ABI copies или constant-time передачи большого carrier.

### Operation budgets

`tests/nested_record_cost_contracts.rs` и `tests/support/record_probe.rs`:
114 source-сценариев при O0/O2. Цепочки глубины 1/4/16 с Text и Int на каждом
уровне, payload 16/256/4096 bytes; POD-only цепочки; широкие records с 4/16/64
дочерними Text-bearing records. Операции: copy, value/view argument, owned return,
factory, fresh factory argument, edit одного leaf, cross-region copy.
Fixtures создаются до measured interval, результаты операций проверяются.

Counters измеряют Unicode allocation requests (heap **или** регион), requested
bytes, explicit memcpy bytes, UTF-8 measure bytes и вызовы record helpers.
`empty_object_bytes` — сумма `sizeof(record)` при входах в `empty`: номинальный
объём aggregate zero-initializations в generated C. Это **не** измеренные физические
записи памяти, не peak stack и не implicit carrier copies; optimizer может
устранить часть работы. Probe однопоточный; concurrent workloads им не измеряются.
Exit guard отдельно проверяет отсутствие оставшихся tracked heap allocations.

Windows x86-64 / MinGW GCC 15.2.0 и WSL Linux x86-64 / GCC 11.4.0 дали одинаковые
counts в этой матрице. Копия цепочки с 256-byte Text в каждом узле, до → после:

| Глубина | `empty` calls | Номинальные empty bytes | `drop` calls | Public `copy` calls | Payload allocations |
|---|---:|---:|---:|---:|---:|
| 1 | 2 → 2 | 80 → 80 | 1 → 1 | 1 → 1 | 1 → 1 |
| 4 | 14 → 2 | 1 200 → 320 | 10 → 4 | 4 → 1 | 4 → 4 |
| 16 | 152 → 2 | 38 080 → 1 280 | 136 → 16 | 16 → 1 | 16 → 16 |

Для глубины 16 по-прежнему нужны 5 008 requested bytes и 4 112 explicit copied
bytes, без UTF-8 revalidation. После исправления дополнительно видны 32 `init`
и 16 `copy_fields`: прежние обходы не «исчезли из счётчика», а заменены двумя
линейными initialization passes и одним fill pass. Для value argument nominal
empty volume снизился с 43 520 до 1 920 bytes, для factory — с 87 040 до 3 840.
Factory `take` calls: 17 → 2. Во всех размерах `view` имеет нулевые owning/helper
counters; изменение leaf делает одну payload allocation независимо от depth/width.
Factory использует статические Text literals: ноль allocations здесь не является
обещанием для constructors с динамическими строками.

### Uninstrumented программы

Один warm-up и медиана трёх запусков, O0/O2. Каждая из 15 операций-сценариев
(depth 1/4/16 × copy/value/view/echo/factory) выполняется 2 000 раз с payload
256 bytes/поле. Internal timer включает loop и cleanup локальных результатов;
начальный fixture создаётся до timer. Process duration включает все 15 сценариев,
их setup, output и teardown. В CSV это process duration запуска с median internal
interval, а не отдельная медиана process duration.

O2, depth 16, миллисекунды, до → после:

| 2 000 операций | Windows | WSL Linux |
|---|---:|---:|
| Copy | 7,627 → 2,613 | 8,971 → 1,426 |
| Value argument | 8,237 → 2,755 | 10,274 → 1,810 |
| Value argument + owning return | 11,098 → 3,259 | 15,463 → 2,662 |
| Factory с вложенными literals | 11,459 → 0,649 | 17,205 → 1,111 |

Process duration этих O2 запусков: примерно 51,6 → 23,7–24,6 ms Windows и
56,4–56,6 → 10,6 ms WSL. Это один synthetic workload, не универсальный speedup.
Для depth 1 заметного ускорения нет: Windows copy 0,376 → 0,390 ms. `view` loop
занимает около 0,004–0,005 ms для depth 16, но optimizer может сворачивать
неизменные чтения; из этого нельзя вывести нулевую стоимость произвольной функции.
CI фиксирует operation budgets, не wall-clock thresholds.

### Безопасность и воспроизведение

Отдельные cases перебирают отказ каждой из 16 payload allocations при deep copy:
старый target и source не меняются, частичный heap результат освобождается.
Проверяются self-copy, embedded NUL/Unicode metadata, fixed-region OOM,
grow-region copy → независимый heap результат → reset региона.
В bump-регионе неудачные allocations не возвращают budget поэлементно: cleanup
сохраняет lifetime, reclaim происходит при `reset`, как и раньше.

Constructor regression проверяет прежний порядок эффектов, RHS aliases старого
значения и восемь точек allocation failure: подготовка четырёх Text и их перенос
между allocators. Ещё один regression фиксирует value snapshot до последующего
mutating argument, независимость полей и owning return. Соседние suites проверяют
List/record composition, методы/borrows, recovery, регионы и Task/Channel snapshots.

Проверка: 91 distinct содержательный core test зелёный и на Windows, и на WSL
ASan/UBSan с leak detection; отдельно зелёный sanitizer negative control. Один
opt-in timing-test без report directory возвращается сразу и не включён в эти 91.
TSan: три выбранных aggregate Task/Channel tests и отрицательный контроль зелёные.
Library Clippy и strict HTML build также зелёные. Эти проверки не заменяют полный
language/CLI suite; последний в этом проходе не запускался.

Raw CSV, Skadi/C и environment:
`target/nested-record-cost-audit/{windows,linux}-{before,after}/`.
Значимые результаты сохранены здесь; ignored target artifacts не входят в Git.

```powershell
$env:CARGO_TARGET_DIR = "target/nested-record-cost-dev"
$env:SKADI_REQUIRE_NATIVE_TESTS = "1"
$env:SKADI_RECORD_REPORT_DIR = "target/nested-record-cost-audit/local"
cargo test --test nested_record_cost_contracts -- --nocapture --test-threads=1
Remove-Item Env:SKADI_RECORD_REPORT_DIR
```

Без report directory timings не запускаются; operation budgets и safety cases
остаются активны. Sanitizer-прогоны выполнять без report directory.
Фикс не измеряет peak stack, крупные рекурсивные графы через Lists, heterogeneous
dynamic List payloads или end-to-end игровой workload. Изменение carrier ABI,
скрытые borrows и ослабление OOM/lifetime гарантий не входят в этот checkpoint.
Embedded hardware и полный language suite не запускались.

<a id="nested-lists-2026-10-29"></a>
## Unicode nested List: 2026-10-29

Порядок: статический анализ → исходные measurements → bounded fix → повторные
measurements и safety checks. Следующий шаг после nested-record checkpoint;
текущий Unicode backend, не исторические byte List numbers.

### Статическая карта и исправление

| Поверхность | Контракт / необходимая работа | Результат прохода |
|---|---|---|
| `matrix[i][j]`, `len(matrix[i])` | Непосредственное чтение и bounds checks по уровням | Без owning-копии строки и allocation |
| `new Int List row = matrix[i]` | Самостоятельное изменяемое значение | Один snapshot строки, не всего matrix |
| Value argument / whole List copy | Независимые изменяемые backing arrays всех скопированных контейнеров | Линейный обход содержимого, необходимые allocations сохранены |
| `view` argument | Временный читающий доступ | Owning allocations/copy отсутствуют |
| `values.push(named)`, `values[i] = named` | Сохранить живой named source самостоятельным | Одна необходимая копия элемента; внешние соседи не копируются |
| Push/set из indexed value | Index expression уже готовит owning snapshot | Удалена вторая копия этого временного snapshot |
| Push/set из fresh factory | Фабрика уже вернула owning result | Используется take при совместимом allocator; cross-region copy сохранена |
| Outer growth | Geometric capacity и перенос carriers | Нельзя повторно копировать owned payload каждого элемента ради роста backing |
| Pop | Передача элемента, освобождение прежнего target | Same-allocator без новых payload allocations/copies; cleanup старого target всё ещё имеет стоимость |
| `iterate values as row` | Самостоятельное значение каждого aggregate item | Копия каждого row остаётся намеренной; скрытый borrow не вводился |

Lowering ранее отправлял owning temporary в обычные `push`/`set`, которые
снова создавали snapshot, хотя временное значение больше никому не нужно.
Теперь aggregate push использует существующий `push_take`, а для индексной
замены добавлен приватный `set_take`. Обычные живые bindings через take не
передаются. Source syntax, mutable ownership, C carrier layout и регионы не менялись.

`set_take` готовит replacement до drop старого slot. При разных allocators
partial-copy failure сохраняет source и старый slot. Push принимает временный
результат до reserve; если последующий growth откажет, принятый temporary
освобождается, а List сохраняет прежние backing/length/elements. Это допустимо
для compiler-owned temporary, не разрешение потреблять живой named source.
Внешние эффекты RHS не откатываются, как и до этого прохода.

### Методика и budgets

`tests/nested_list_cost_contracts.rs`, `tests/support/nested_list_probe.rs`
(повторно использует host/region tracking из `memory_probe.rs`). Матрица:
180 source-сценариев при O0/O2, три формы — Int List List, Text List List и
Row List с полями Text/Int List. Пары rows/width: 4/4, 16/4, 64/4, 4/64 и
4/256; последний случай имеет 256-byte Text, остальные — 16-byte Text.
12 операций: copy/value/view, извлечение элемента, named/index/factory push/set,
pop, iterate. Push fixtures имеют свободный slot: outer growth не смешан
со стоимостью snapshot. Growth safety проверяется отдельно.

Counters: host allocation requests/bytes, peak additional live host bytes,
regional requests/bump consumption, explicit memcpy, UTF-8 measure и aggregate
helper calls. `carrier_growth_bytes` считает reserve memcpy в POD/aggregate
helpers; Text List reserve входит в общий memcpy counter, не в этот частный
счётчик. Wrapper headers сохраняют max_align_t alignment и исключены из объёма;
runtime allocation headers включены. Peak — tracked requested bytes сверх
исходного уровня, не RSS/stack/CRT internals. Все allocations отслеживаются
и вне measured interval; exit guard требует нулевой остаток. Probe однопоточный.
Initial fixtures и вывод counters вне интервала; cleanup локальных результатов
операции внутри. Implicit C carrier copies не входят в explicit memcpy.

Дополнительные cases: рекурсивный Node с Node List children глубины 1/4/16,
копирование/value/view и scalar read/write через поле Grid.rows. Node copy/value
делает ровно `2*depth+1` allocations для Text и непустых child arrays; view — 0.
Прямая числовая запись и чтение Grid.rows не создают owning-копий. Это линейный
тест цепочки, не доказательство ограниченного стека для произвольного дерева.

Windows x86-64 / MinGW GCC 15.2.0 и WSL Linux x86-64 / GCC 11.4.0 дали одинаковые
operation counts. Замена `values[0] = values[1]`, width=256, до → после:

| Элемент | Host allocations | Explicit copied bytes | Peak extra host bytes |
|---|---:|---:|---:|
| Int List | 2 → 1 | 2 048 → 1 024 | 2 144 → 1 072 |
| Text List | 2 → 1 | 0 → 0 | 4 192 → 2 096 |
| Row с Text и Int List | 4 → 2 | 2 564 → 1 282 | 2 868 → 1 434 |

Text List copies сохраняют независимый slot array, но могут разделять immutable
UTF-8 blocks. Поэтому ноль memcpy здесь не означает нулевую работу: остаётся
обход/retain/release slots. Вторая такая работа удалена вместе со вторым array.
Новое разделение mutable Lists или новый GC/refcount layer не вводились.

Factory replacement с width=256: Int List allocations 8 → 7, memcpy 2 032 →
1 008, peak 2 144 → 1 632 bytes. Для Row allocations 10 → 8, memcpy 2 547 →
1 265, peak 2 868 → 1 632. Text List factory 264 → 263 allocations, memcpy
67 808 → 67 808: её исходное построение по-прежнему создаёт snapshots строк и
расширяет backing; нельзя объявлять всю factory allocation-free. Полные value
copies и iterate budgets не изменились. UTF-8 revalidation отсутствует во всех
измеренных операциях. Exact allocation budgets закрепляют одну нужную копию
indexed value вместо двух; `view` и same-allocator pop имеют ноль allocations/copy.

### Uninstrumented измерения

36 сценариев: три формы × width 4/64/256 × index/factory push/set. Каждый
выполняется 1 000 раз; один warm-up и медиана трёх запусков при O0/O2.
Три исходных элемента List и named value создаются до internal timer.
Push включает парный pop, чтобы длина и capacity не росли между итерациями;
cleanup последнего named результата происходит после timer. Process duration
охватывает все 36 сценариев, setup, output и полный teardown. CSV сохраняет
process duration запуска с median internal interval, не отдельную медиану.

O2, width=256, миллисекунды, до → после:

| 1 000 операций | Windows | WSL Linux |
|---|---:|---:|
| Int List indexed push + pop | 0,425 → 0,269 | 0,156 → 0,096 |
| Text List indexed set | 4,616 → 2,731 | 4,371 → 2,532 |
| Row indexed set | 0,330 → 0,191 | 0,275 → 0,137 |
| Text List factory set | 24,794 → 22,123 | 19,326 → 15,182 |

Process duration: около 110–113 → 91–94 ms Windows, 72–77 → 57–67 ms WSL.
Ускорение не универсально: Windows Int List indexed set 0,232 → 0,292 ms,
factory push 1,796 → 2,023 ms, хотя counters снизились. Короткие интервалы,
allocator/compiler и шум окружения влияют на timing. Это не CI threshold;
основное доказательство — удалённые allocations/copies/temporary live storage.

### Safety, evidence и оставшиеся границы

Cases фиксируют самостоятельность indexed/named sources, outer growth, запись
через owning field path, порядок index/RHS, повторное разрешение live backing
после RHS mutation, Unicode/NUL и cross-region factory после reset источника.
Injected failure перебирает обе allocations Row cross-region set_take, проверяя
старые storage pointers, source и live heap. Отдельно проверены bounds без
потребления source и повторные reserve failures после принятия fresh heap row.

Итоговая проверка: 78 distinct содержательных core tests зелёные Windows и WSL
ASan/UBSan с leak detection. Opt-in timing-test без report directory возвращается
сразу и не включён в эти 78 (обычный Cargo total — 79). ASan/UBSan negative
control также зелёный. Отдельно зелёные три aggregate Task/Channel tests под
TSan вместе с negative control. Проверены Clippy для library и нового test target,
docs consistency и strict HTML build. Полный language/CLI suite не запускался.

Raw source/C, CSV и environment:
`target/nested-list-cost-audit/{windows,linux}-{before,after}/`.
Значимые числа сохранены здесь; ignored target artifacts не входят в Git.

```powershell
$env:CARGO_TARGET_DIR = "target/nested-record-cost-dev"
$env:SKADI_REQUIRE_NATIVE_TESTS = "1"
$env:SKADI_NESTED_LIST_REPORT_DIR = "target/nested-list-cost-audit/local"
cargo test --test nested_list_cost_contracts -- --nocapture --test-threads=1
Remove-Item Env:SKADI_NESTED_LIST_REPORT_DIR
```

Без report directory timings не выполняются; budgets и safety tests активны.
Sanitizer-прогоны делать без report directory. Full language suite и embedded
hardware не запускались. Peak stack, C carrier ABI, широкие рекурсивные деревья,
реальные игровые workloads и оставшиеся Window/queue scenarios — отдельные проходы.

Побочное статическое наблюдение: `Lexer::starts_with` в `src/lexer/core.rs`
собирает весь оставшийся source в новый String для prefix check. Это кандидат
на отдельный frontend cost pass, а не runtime List defect. Стенд разделён на
небольшие source batches; время компиляции не включено в runtime measurements.
Lexer этим изменением не исправлялся.

<a id="record-abi-2026-10-29"></a>
## Unicode record ABI и стек: 2026-10-29

Baseline после nested List checkpoint: `849e759`. Desktop x86-64, Windows
MinGW GCC 15.2.0 и WSL Linux GCC 11.4.0. Статический анализ → paired source/C
captures → stack/timing measurements → bounded fix → повторные проверки.
Это изменение **приватного** соглашения вызовов Skadi-функций, не source syntax
и не native C ABI. Layout обычного record не изменён. `external struct`,
`external fn`, scalar/Vector/List ABI и смысл view/edit/move этим не меняются.

### Статический анализ

Обычный record-параметр уже получал необходимый самостоятельный snapshot до
вычисления последующих аргументов. Затем lowering перекладывал carrier в ещё
одну C-переменную, обнулял прежнюю и передавал carrier по значению. На SysV это
может дополнительно требовать stack argument copy; Win64 также сохраняет
самостоятельность C by-value параметра через ABI-dependent caller storage.
Эти дополнительные carriers не нужны для самостоятельности source значения.

Return уже использовал out-pointer, но сначала готовил ещё один локальный
record, а после cleanup копировал его в out-slot. Простое присваивание результата
`empty()` в out-slot также могло создавать полный aggregate temporary при O0.
Task adapter перекладывал record из owning envelope в локальный carrier перед
обычным вызовом worker. Это те же лишние границы, не новые payload snapshots.

### Исправленный private contract

1. Caller по-прежнему готовит независимый snapshot каждого ordinary record
   argument. До завершения подготовки **всех** аргументов cleanup принадлежит caller.
2. После подготовки callee получает адрес этого приватного owning-slot, не
   адрес пользовательского оригинала. Cleanup снимается с caller и становится
   обязанностью callee на всех success/failure/return paths.
3. Параметр остаётся ordinary value и может меняться независимо от оригинала.
   Это не view/edit, не сохраняемая ссылка и не разделение mutable values.
4. Record return готовится непосредственно в пустом caller-owned out-slot.
   Приватный `init` меняет allocator metadata без повторного aggregate zero/copy;
   copy/take сохраняет прежнюю политику allocator результата и failure cleanup.
5. Task worker передаёт owning-slot уже подготовленного heap capture из envelope;
   snapshots до запуска, worker cleanup, join и lifetime envelope не ослаблены.

Private out-slot при входе пустой: synchronous call создаёт его через обычный
temporary planner, Task result storage обнулён при создании envelope. Это не
разрешение передавать живой произвольный C record в качестве out-параметра.
Новый код не вводит malloc/envelope для синхронных вызовов и не выбирает скрытый
borrow по размеру структуры. Обычная value-copy всё ещё имеет стоимость.

### Измерение стека

`tests/record_abi_cost_contracts.rs`: Packet с 8/64/256 Int-полями, отдельно
POD-only и managed вариант с Text. Packet с 256 полями занимает 1 032 bytes,
managed Packet — 1 056 bytes в этих x86-64 layouts. Generated C и assembly
сохраняются вместе с GCC `-fstack-usage` reports и CSV.

Stack build: O0/O2 **с** `-fno-inline -fno-optimize-sibling-calls`, чтобы сохранить
видимые границы функций. Native helper сохраняет адрес volatile local как
uintptr_t и измеряет максимальное расстояние от baseline до sample в Skadi callee.
Sample берётся в user function, не на каждой инструкции/каждом runtime helper.
Это не точный peak stack/RSS, не доказательство отсутствия stack overflow и не
обещание такого же стека у обычной release-сборки с inlining/TCO. GCC frame bytes
относятся к одной функции, не ко всей рекурсивной цепочке; `dynamic,bounded` не
означает, что рекурсия ограничена этим числом.

Рекурсивный сценарий: depth=16, начальный вызов плюс 16 рекурсивных, результат 17.
Sampled call-chain stack distance, bytes, до → после:

| Packet | Оптимизация | Windows | WSL Linux |
|---|---|---:|---:|
| POD | O0 | 77 536 → 42 176 | 91 408 → 38 640 |
| POD | O2 | 73 712 → 38 080 | 72 896 → 37 808 |
| Managed | O0 | 78 352 → 42 448 | 92 496 → 38 912 |
| Managed | O2 | 74 528 → 38 352 | 73 712 → 38 080 |

Для managed Packet, GCC frames, bytes:

| Функция | Оптимизация | Windows | WSL Linux |
|---|---|---:|---:|
| Recursive worker | O0 | 4 608 → 2 496 | 5 440 → 2 288 |
| Recursive worker | O2 | 4 384 → 2 256 | 4 336 → 2 240 |
| Identity return | O0 | 1 488 → 432 | 1 472 → 416 |
| Identity return | O2 | 1 504 → 448 | 1 472 → 416 |
| Synthetic main | O0 | 13 008 → 9 952 | 13 232 → 9 136 |
| Synthetic main | O2 | 23 024 → 18 768 | 28 336 → 19 952 |

Большой local carrier в transactional `_copy`, return-by-value `_empty` и
некоторые same-allocator `_take` temporaries остаются: например, WSL managed
`_copy` O0/O2 — 1 104/1 120 bytes, `_empty` — 1 104/1 088. Они не входят в
sample каждой инструкции, но видны в `.su`/assembly. Этот проход не объявляет
все struct assignments устранёнными или helper-stack оптимальным. Подготовка
снимка, producer storage и cross-region copy всё ещё могут требовать места.

### Uninstrumented программы

Отдельная time-сборка использует обычные O0/O2, без запрета inlining/TCO.
Stack ticks удалены; sampling helpers для трёх начальных recursive scenarios
заменены пустыми stubs. Пять measured интервалов: value read, view read,
value argument + owning return, два value arguments, fresh factory argument.
Каждый содержит 2 000 вызовов; один warm-up и медиана трёх запусков. Cleanup
локальных результатов внутри loop включён, исходный Packet создаётся до timer.

Первичный Windows timing совпал с соседними C/sanitizer builds и местами дал
ухудшение времени при меньшем стеке. Поэтому сохранённые before/after C captures
повторно скомпилированы и измерены **последовательно** после этих проверок, через
replay mode. Ниже именно этот прогон; не только удачно выбранный отдельный sample.
Compiler stack reports воспроизвелись. Timings всё равно зависят от окружения,
optimizer и allocator: уменьшение carriers не является гарантией ускорения.

O2, width=256, миллисекунды, до → после:

| 2 000 вызовов | Windows | WSL Linux |
|---|---:|---:|
| POD value read | 0,082 → 0,046 | 0,347 → 0,136 |
| POD two value arguments | 0,205 → 0,096 | 0,674 → 0,230 |
| Managed value read | 0,409 → 0,355 | 0,606 → 0,425 |
| Managed value + owning return | 0,778 → 0,609 | 1,403 → 1,016 |
| Managed two value arguments | 0,870 → 0,651 | 1,341 → 0,766 |
| Managed fresh factory argument | 0,813 → 0,747 | 1,334 → 0,872 |

View path не менялся: Windows managed view 0,038 → 0,039 ms; WSL 0,017 →
0,023 ms. Малые интервалы и fluctuation не доказывают изменение его сложности.
Нет flaky timing thresholds. Основной regression target — private signature,
необходимые allocations/copy и ownership, а stack evidence сохраняется отдельно.

Process measurement охватывает setup, все пять интервалов, три recursive cases,
stdout, teardown и launcher. В CSV это wall duration запуска с median внутренним
интервалом, не отдельная process median. Launcher poll interval до 5 ms особенно
заметен для коротких программ: Windows managed process остаётся около 14 ms,
WSL в этих запусках около 5,6–10,9 → 5,6–5,9 ms. Это не измерение чистого CPU
time child и не доказательство такого же end-to-end выигрыша у приложения.

### Runtime budgets и safety

Новые normal tests проверяют размеры 8/64/256 и private C signatures: ordinary
record params идут через owning-slot pointer, view остаётся const pointer.
Для managed Packet один named value argument по-прежнему делает одну Text
allocation и копирует 7 payload bytes (`Я🙂` + NUL); POD — ноль heap requests.
View — ноль owning allocations/copy. Counter не считает implicit C assignments;
для них используются source/assembly и stack reports, не ложный memcpy counter.

Изменение параметра не меняет original. Snapshot передаётся до позднейшей
мутации original в следующем аргументе. Четыре injected failures при подготовке
двух Row arguments не запускают callee и освобождают уже готовые поля. При
полной подготовке body запускается и при user error сам освобождает оба slots;
прежний assignment destination остаётся прежним. Отдельно проверяются view return,
self-rebind через identity, producer в grow-region, перенос в heap и reset
источника. Соседние suites покрывают методы, borrowed receivers, partial return
OOM, recovery, recursive Lists, Task captures/results и native C compatibility.

94 distinct содержательных core tests зелёные Windows и WSL ASan/UBSan с leak
detection. Cargo totals включают ещё два opt-in report tests, возвращающихся
без report directory; в эти 94 они не включены. ASan/UBSan negative control
также зелёный. Дополнительно 23 debug/task-source tests зелёные Windows.
TSan: три выбранных aggregate Task/Channel tests и negative control зелёные.
Clippy для library/new test target, formatting и docs consistency проверены;
полный language/CLI suite не запускался.

### Evidence и повторение

Raw artifacts:
`target/record-abi-cost-audit/{windows,linux}-{before,after}/`:
source Skadi, stack/time C, assembly, `.su`, frames/stack/timings CSV и compiler
environment. Это ignored target data; основные stack numbers сохранены здесь.

```powershell
$env:CARGO_TARGET_DIR = "target/nested-record-cost-dev"
$env:SKADI_REQUIRE_NATIVE_TESTS = "1"
$env:SKADI_ABI_REPORT_DIR = "target/record-abi-cost-audit/local"
cargo test --test record_abi_cost_contracts -- --nocapture --test-threads=1
Remove-Item Env:SKADI_ABI_REPORT_DIR
```

Без report directory stack/timing test сразу возвращается; signature/budget/
ownership regressions остаются активны. Sanitizers запускать без report directory.
Для повторной компиляции уже сохранённых C captures без текущего lowering можно
добавить `SKADI_ABI_REPLAY=1`; Skadi fixture должен совпадать с сохранённым.
При replay compiler reports и measurements обновляются, сами C captures сохраняются.

Остаток: helper-stack/полные carrier moves, реальные вызовы из игровых workloads,
platform-specific alignment и hard stack budgets на маленьких targets требуют
отдельного прохода. Embedded hardware и полный language/CLI suite не запускались.

<a id="record-carriers-2026-10-29"></a>
## Record helper carriers: 2026-10-29

Baseline: `68267f7`, предыдущий private ABI checkpoint. Desktop x86-64,
Windows MinGW GCC 15.2.0 и WSL GCC 11.4.0. Статический анализ → baseline
captures/measurements → исправления → повторные measurements и safety.
Source syntax и native C ABI не менялись; новые helper names приватные.

### Необходимые и лишние carriers

У live-target `copy` остаётся локальная транзакция: старое значение должно
сохраниться при OOM, а source может находиться внутри принадлежащих target данных.
Уничтожить target до подготовки результата нельзя. Но та же транзакция лишняя,
если caller уже подготовил пустой slot с корректным allocator и cleanup.

`empty()` возвращал полный C record; очистка moved-from source через присваивание
этого результата могла создавать ещё один record-sized temporary. Проверен и
вариант `*value = (Record){0}`: при O0 он тоже имеет большой scratch. Простая
замена записи не является решением.

- Новый приватный `reset` обнуляет типизированные поля на месте и восстанавливает
  canonical empty state/allocator identity. Он **не освобождает** живые payloads:
  допустим для uninitialized/dropped/moved-from storage. C typed stores не требуют
  предположения, что все pointer/float representations равны raw zero.
- Skadi declarations/temporaries и record elements в List/Channel инициализируются
  на месте. Возвращающий record по значению `empty` сохранён для совместимости
  внутренних C probes, но в проверенных hot source paths не вызывается.
- `copy_fresh`/`take_fresh` заполняют доказанно пустой slot без второй локальной
  транзакции. При partial-copy failure поля освобождаются, slot возвращается
  в canonical empty state. Неудачный cross-region take не потребляет source.
- Эти пути используются в новых bindings, indexed snapshots, constructor fields,
  value-arguments/returns, iteration и подготовке Task/Channel captures. Live
  assignment, receive в существующий target и финальный pop в возможного
  ancestor-owner сохраняют обычный transactional copy/take.
- В `take` source очищается на месте. Same-allocator transfer по-прежнему
  копирует carrier и обнуляет source: он не объявлен O(1) по размеру inline record.
  Cross-region transfer по-прежнему требует payload copies.

### Win64 SLP spills

GCC 15.2 при O2 превращал длинный ряд присваиваний Int-полей в широкий набор
vector loads, сохраняя часть registers на стеке. Для Packet с Text и 256 Int
`copy_fields` получал около 1 KB frame без явного C record local. В assembly
видны XMM saves и spills.

Последовательности от четырёх POD-полей теперь копируются одним `memcpy`,
с границами через `offsetof`/`sizeof`. Это допустимо только в private fresh fill:
source и destination не перекрываются. Managed поля остаются отдельными owning
операциями; public copy сначала готовит отдельную транзакцию. Layout не менялся.
Alias regression проверяет source внутри `target.children`.

Обнуление сотен полей отдельными stores тоже проверено замерами: при O0 такой
промежуточный вариант ухудшал время take. Поэтому серии от четырёх целочисленных
полей reset обнуляет одним `memset` с границами через `offsetof`/`sizeof`.
Для целых all-bits-zero гарантированно означает ноль; указатели и float-поля
в эти серии не входят и получают типизированные значения. Это не замена всего
record на raw-zero representation и не ослабление allocator identity.

Это не новая payload-copy: тот же перенос POD-данных прежде состоял из implicit
C assignments. Explicit memcpy counter теперь видит и эти bytes. Например,
managed Packet value argument по-прежнему выделяет один Text block и копирует
7 UTF-8 bytes, но общий counter дополнительно показывает `4*width` POD bytes
в default-Int fixtures. Исторические UTF-only numbers не означают, что прежний
compiler не копировал числовые поля.

### Методика

Расширен `tests/record_abi_cost_contracts.rs`, workloads вынесены в
`tests/support/record_carrier_report.rs`. POD и Text-bearing Packet с 8/64/256
Int-полями, recursion depth 1/4/16, прежние value/view/return/factory сценарии.
Дополнительно по 2 000 операций: live copy; fresh copy с cleanup/reset результата;
reset пустого carrier. Take — 2 000 round trips, то есть 4 000 moves.
Native managed fixture содержит Text "ab"; setup вне timer.

Stack build: O0/O2 с `-fno-inline -fno-optimize-sibling-calls`. Entry ticks
добавлены ко всем emitted record helpers, не только к user functions.
`helper-stack.csv` — максимум наблюдённого смещения от baseline внутри native
driver, без его заранее выделенного frame. Libc/allocator и неотмеченные
инструкции этим не измеряются: это **не** полный peak stack.
`frames.csv`/assembly относятся к sampled build; `unprobed-frames.csv` и
отдельные `.su` получены без entry probes. Sampler может менять register allocation;
эти виды evidence не смешиваются.

Time build — обычные O0/O2 без stack probes/no-inline flags. Warm-up и медиана
трёх запусков. Launcher wall duration включает setup, stdout, cleanup и polling
до 5 ms, не только child CPU time. Process duration в строке соответствует
запуску с median внутренним интервалом. Timing не является CI threshold.

### Стек: до и после

Managed Packet с Text и 256 Int, bytes. В ячейках baseline → final.
Это sampled helper paths, а не сумма всех frame bytes и не полный peak процесса.

| Платформа / flags | Live copy | Fresh copy + cleanup | Take | Reset/empty |
| --- | ---: | ---: | ---: | ---: |
| Windows O0 | 2272 → 1168 | 2288 → 112 | 2288 → 112 | 2288 → 112 |
| Windows O2 | 2288 → 1200 | 2288 → 128 | 2288 → 112 | 2288 → 96 |
| WSL O0 | 2256 → 1152 | 2272 → 80 | 2272 → 80 | 2272 → 80 |
| WSL O2 | 2256 → 1152 | 2256 → 80 | 2256 → 80 | 2240 → 48 |

У live copy остаётся одна необходимая транзакция размером с record, но больше
нет второго большого empty temporary. Scratch fresh/take/reset на flat fields
больше не растёт пропорционально width.

Unprobed `.su`, тот же Packet, bytes одного frame:

| Платформа / flags | Copy fields, до → после | Public take, до → после | Новый reset | Новый copy_fresh |
| --- | ---: | ---: | ---: | ---: |
| Windows O0 | 48 → 48 | 1120 → 48 | 48 | 48 |
| Windows O2 | 992 → 80 | 64 → 64 | 48 | 48 |
| WSL O0 | 32 → 32 | 1120 → 32 | 32 | 32 |
| WSL O2 | 32 → 32 | 64 → 48 | 8 | 32 |

Собственный frame take при O2 мог быть маленьким и раньше: большой расход
находился ниже, в вызванном empty. Поэтому смотреть только `take.su` было бы
ошибкой. Control `*value=(Record){0}` при O0 имеет frame 1104 bytes на Windows
и 1088 на WSL; новый reset соответственно 48 и 32. Compatibility empty после
правки всё ещё имеет большой frame, но выведен из проверенных source hot paths.

### Время: до и после

Тот же managed Packet 256. Внутренние интервалы, микросекунды, медиана трёх
запусков; округление до целых, кроме почти удалённого baseline reset.
Copy/fresh/reset — по 2 000 операций, take — 4 000 moves.

| Платформа / flags | Live copy | Fresh copy + cleanup | Take | Reset пустого |
| --- | ---: | ---: | ---: | ---: |
| Windows O0 | 627 → 307 | 821 → 279 | 212 → 115 | 69 → 24 |
| Windows O2 | 248 → 195 | 274 → 166 | 157 → 80 | 0,1 → 20 |
| WSL O0 | 629 → 252 | 814 → 223 | 486 → 190 | 164 → 29 |
| WSL O2 | 241 → 228 | 379 → 183 | 338 → 286 | 117 → 78 |

Чистое повторное обнуление уже пустого объекта — вырожденный microbenchmark.
Windows O2 практически удалял старый цикл, а после правки оставляет reset;
это локальное ухудшение не скрывается. Перенос живых значений и fresh fill
измеряются отдельно. Ни уменьшение stack, ни один быстрый timing не означают
универсального ускорения всех программ.

Source workloads, тоже по 2 000 итераций, микросекунды:

| Платформа / flags | Value-read | View-read | Identity return | Два value args | Factory |
| --- | ---: | ---: | ---: | ---: | ---: |
| Windows O0 | 944 → 536 | 200 → 214 | 1447 → 848 | 1647 → 971 | 1656 → 1455 |
| Windows O2 | 338 → 208 | 28 → 28 | 580 → 340 | 725 → 391 | 730 → 569 |
| WSL O0 | 813 → 388 | 74 → 97 | 1559 → 705 | 1637 → 531 | 1516 → 1084 |
| WSL O2 | 393 → 197 | 18 → 17 | 988 → 582 | 792 → 383 | 817 → 668 |

View — контроль без owning payload-copy; этот путь не ускоряется данной
правкой, небольшие изменения его времени не интерпретируются как выигрыш.
Шум scheduler/cache и короткие интервалы не позволяют делать строгие выводы
по каждому проценту.

Полный launcher wall time O2 для этих процессов: Windows около 13–14 ms
как до, так и после; WSL около 5,5–5,9 ms. Улучшения внутренних интервалов не
превращаются в сопоставимое сокращение process duration из-за launch/poll floor.
O0: Windows примерно 19–20 → 14–20 ms, WSL примерно 10,7 → 5,7 ms.
Это контроль целого workload, не обещание latency для пользовательской программы.
Все размеры 8/64/256 и POD варианты сохранены в CSV; числа выше относятся
только к явно указанному Text-bearing Packet 256.

### Regression contracts

`tests/record_carrier_cost_contracts.rs` проверяет relative GCC frame budgets
для width 8 → 256 при O0/O2. Scratch reset/copy_fields/copy_fresh/take_fresh/take
не должен расти на record-sized величину. У managed public copy, наоборот,
проверяется сохранение большой локальной транзакции.

Injected failures перебирают три payload allocations Row: target возвращается
в empty state, включая POD-поля, source pointers/values и live heap сохраняются.
Проверяются fixed-region OOM/sticky failure, same/cross-region take, heap result
после reset региона, self-copy/take и source внутри target-owned Node List.
Есть failed copy после подготовки POD run.

Reset проверяется на poisoned storage с вложенным Text-bearing record, Path,
списками, nominal List, external struct, Vec2/3/4, Color/Rect, Angle/Duration/
ByteSize, Bool/Char/Symbol. Copy проверяет mixed POD span с разными alignments.
Padding representation не становится языковым контрактом.

`record_probe` дополнен reset/fresh-copy/fresh-take counters. Старый
`empty_object_bytes` считает только compatibility empty helper, не все C
initializers или physical writes. Budgets фиксируют одну public **или** fresh
подготовку, необходимые allocations и линейный fill/reset traversal.
Zero counter не означает «объект не обнулялся».

### Проверки

За проход выполнен 101 содержательный core test на Windows и под WSL
ASan/UBSan с leak detection; opt-in report tests без report directory в это
число не входят. После последней оптимизации целочисленного reset повторены
46 содержательных тестов на обеих платформах и sanitizer negative control.
Дополнительно прошли 23 native debug/task-source tests на Windows;
TSan проверил три aggregate Task/Channel сценария и negative control.
Проверены clippy (`-D warnings`), formatting собственных небольших модулей
и whitespace diff. Полный language/CLI suite не запускался.

### Evidence и границы

Artifacts: `target/record-carrier-cost-audit/{windows,linux}-{before,after}/`.
Skadi/C captures, assembly, sampled/unprobed `.su`, stack/frame/timing CSV и
environment. Target artifacts игнорируются Git.

```powershell
$env:CARGO_TARGET_DIR = "target/nested-record-cost-dev"
$env:SKADI_REQUIRE_NATIVE_TESTS = "1"
$env:SKADI_ABI_SAMPLE_HELPERS = "1"
$env:SKADI_ABI_REPORT_DIR = "target/record-carrier-cost-audit/local"
cargo test --test record_abi_cost_contracts report_record_stack_and_programs -- --nocapture --test-threads=1
Remove-Item Env:SKADI_ABI_REPORT_DIR
Remove-Item Env:SKADI_ABI_SAMPLE_HELPERS
```

Replay captures: `SKADI_ABI_REPLAY=1` с тем же helper-sampling flag. Normal
budget/safety tests не требуют report directory; sanitizers запускаются без него.

Остались carrier storage, обязательные payload copies, canonical source zeroing
и транзакция live-target copy. Compatibility empty wrapper всё ещё возвращает
record по значению: ручной вызов из C не объявлен дешёвым. Builtin Input/Mouse/
Button snapshots внутри полей имеют отдельные scoped zero initializers;
performance таких layouts не покрыта flat-Int budgets.

В этом checkpoint ещё оставался AST-based резерв Unicode temporary frames.
Он разобран в [следующем проходе](#unicode-guards-2026-11-04). Embedded hardware
и полный language/CLI suite не запускались.

<a id="unicode-guards-2026-11-04"></a>
## Unicode temporary guards: 2026-11-04

Baseline: `a712aab`, после устранения лишних record helper carriers.
Unicode owned temporaries имеют свои C locals и cleanup actions; они не занимают
`SkTempEntry`. В generated code Text guard регистрирует не больше одной записи
(retained List slot или reader блока), Path guard тоже не больше одной записи.
Пустое значение может вовсе не зарегистрироваться.

Старый `begin_nodes` резервировал `2 * nodes + 4` entries на выражение,
даже при арифметике, копировании структур и чтении `len(Text)` без guards.
Отдельный односотовый кадр создавался на каждой итерации любого List, хотя
защита заимствованного элемента нужна только для Text/Path. В широком
конструкторе с 256 Int-полями и `caption = concat(...)` бюджет был 524
записи при двух местах регистрации. На x86-64 запись занимает 24 байта:
12 576 байт резерва массива вместо 48.

Lowering теперь считает места регистрации в текущем кадре при генерации
guard-вызова. Бюджет разрешается после lowering, поскольку cleanup для
ошибки может быть сгенерирован раньше первого guard этого же выражения.
Кадры с нулём регистраций удаляются вместе со всеми их cleanup-вызовами.
Отдельные кадры RHS short-circuit, subject/cases в `when` и защищённых
итераторов сохраняют прежнее время жизни и LIFO cleanup. Для scalar и
aggregate List iteration guard-кадр больше не создаётся; Text/Path List
по-прежнему удерживают текущий элемент. Нет heap fallback, новых
аллокаций, изменения runtime ABI или ослабления OOM/alias safety.

Бюджет является верхней границей по сгенерированным guard sites, а не
замером runtime live count. Этот проход не устраняет сами C carriers,
локальные поля конструктора или сумму кадров разных statements внутри
одной C-функции. Shared byte runtime и его planner не менялись.

### Парные замеры

Один и тот же record ABI fixture до и после, POD и managed Packet с 8/64/256
Int-полями. Windows MinGW GCC 15.2.0 и WSL GCC 11.4.0, x86-64. Стек измерен
отдельно от времени: `-fstack-usage -fno-inline -fno-optimize-sibling-calls`,
с probes в source functions; для времени обычные O0/O2 без probes.

Managed Packet 256, байты до → после:

| Платформа / flags | Frame конструктора | Frame view-read | Frame main | Наблюдаемая рекурсия depth 16 |
| --- | ---: | ---: | ---: | ---: |
| Windows O0 | 15296 → 2768 | 512 → 64 | 9952 → 7728 | 42448 → 20960 |
| Windows O2 | 14288 → 1760 | 512 → 48 | 18784 → 12384 | 38352 → 19584 |
| WSL O0 | 15216 → 2688 | 512 → 48 | 9136 → 6672 | 38912 → 20688 |
| WSL O2 | 14192 → 1664 | 496 → 32 | 19952 → 12416 | 38080 → 19312 |

`Frame` здесь означает отчёт компилятора для отдельной C-функции. Последняя
колонка получена измерением расстояния между stack probes, не включает уже
выделенный frame вызывающей функции и не является полным peak процесса.
На O0 у конструктора исчезло ровно 12 528 байт, как и предсказывает разница
между массивами на 524 и 2 записи. Остались реальные данные и C locals.

Время тех же программ, 2 000 итераций на сценарий, микросекунды, медиана
трёх запусков после прогрева:

| Платформа / flags | Value-read | View-read | Identity return | Два value args | Factory |
| --- | ---: | ---: | ---: | ---: | ---: |
| Windows O0 | 520 → 348 | 205 → 36 | 795 → 541 | 834 → 648 | 1414 → 1253 |
| Windows O2 | 218 → 199 | 27 → 6 | 365 → 316 | 416 → 402 | 536 → 533 |
| WSL O0 | 308 → 242 | 75 → 22 | 662 → 538 | 515 → 485 | 1046 → 948 |
| WSL O2 | 219 → 141 | 24 → 5 | 700 → 485 | 343 → 279 | 682 → 618 |

View-read изолирует исчезновение пустых frames без owning payload-copy.
Остальные интервалы включают обязательную работу со значениями, поэтому
выигрыш меньше. Process wall time для целого fixture почти не изменился:
около 12–14 ms Windows и 5,5–5,9 ms WSL, с запуском процесса и polling.
Короткие интервалы не являются CI threshold или прогнозом для любого workload.

Артефакты: `target/unicode-guard-audit/{windows,linux}-{before,after}/`
(Skadi/C captures, assembly, .su и CSV). Для повторения на соответствующей
ревизии запустить без `SKADI_ABI_SAMPLE_HELPERS`:

~~~powershell
$env:SKADI_REQUIRE_NATIVE_TESTS = "1"
$env:SKADI_ABI_REPORT_DIR = "target/unicode-guard-audit/local"
cargo test --test record_abi_cost_contracts report_record_stack_and_programs -- --nocapture --test-threads=1
Remove-Item Env:SKADI_ABI_REPORT_DIR
~~~

`SKADI_ABI_REPLAY=1` повторно компилирует сохранённый C из выбранного
каталога, не заменяя его генерацией текущего компилятора.

### Regression contracts

`unicode_guard_contracts` фиксирует ноль кадров для scalar/owned-only
операций, два слота для managed constructor при ширине 8 и 256, а также
поведение вложенных readers при rebinding, short-circuit, OOM до первого
guard и после удержания аргумента, `when` и Path List iteration.
O0/O2 проверяют результат и отсутствие живых heap blocks, frames,
readers и placement при выходе.

<a id="win32-present-2026-11-04"></a>
## Win32 Window.present: 2026-11-04

Baseline `3699ebd`. `Window.present(edit canvas)` выкачивал сообщения Win32,
получал DC и вызывал `StretchDIBits` на весь top-down 32-bit DIB даже без
рисования. При движении небольшого спрайта затраты GDI зависели от размера
кадра, а не от изменённой области. Отдельного snapshot пикселей в Skadi
до исправления не было; добавлять такой snapshot ради diff не нужно.

Теперь Win32 Canvas с оконным runtime накапливает один консервативный
прямоугольник: один update на примитив или glyph, без дополнительного
прохода по буферу и проверок внутри пиксельных циклов. `clear` помечает
весь кадр. Это bounds потенциальных изменений, не сравнение цветов.
Программы без оконного runtime и non-Win32 targets не включают этот bookkeeping.

Present пропускает DC/blit для той же пары Window/Canvas без повреждений.
При небольшой правке передаёт прямоугольник из полосы строк с исходным
stride: нет упаковки, аллокации или копирования в staging buffer.
Например, 17×16 запрошенных пикселей на 1280×720 используют полосу
1280×16×4 = 81 920 байт вместо 3 686 400. Это размер переданного GDI
представления, а не измерение bytes copied драйвером или композитором.

Window и Canvas проверяют пару с обеих сторон. Идентификаторы адресов
не разыменовываются; новые endpoints начинают без пары. При смене Canvas
или Window отправляется полный кадр; один Canvas не хранит отдельную
историю для каждого Window. При Win32 paint/resize/position/display change
следующий явный present восстанавливает полный кадр. Окно не удерживает
borrow на пиксели после вызова и не начинает перерисовку самостоятельно.
Неуспешная передача не сбрасывает повреждения. Пропуск blit не пропускает
обработку сообщений, close status или публикацию следующего input snapshot.
Контракты Win32: [update region](https://learn.microsoft.com/en-us/windows/win32/gdi/the-update-region),
[StretchDIBits](https://learn.microsoft.com/en-us/windows/win32/api/wingdi/nf-wingdi-stretchdibits).

### Парные замеры

Windows desktop x86-64, MinGW GCC 15.2.0, O2. Три размера клиентской
области; реальные Win32 окна без активации. 16 кадров прогрева, 5 запусков
по 160 кадров на сценарий; медиана среднего времени на кадр.
`QueryPerformanceCounter` отдельно меряет draw, весь present, pump, GDI
и последующий `GdiFlush`. Ни возврат из GDI, ни flush не измеряют scan-out.
До и после последовательно повторно собраны сохранённые C captures.

| Размер | Статичный present, мкс | Спрайт 16×16, мкс | Полный clear + present: только present, мкс |
| --- | ---: | ---: | ---: |
| 320×240 | 253 → 0,08 | 87 → 29 | 83 → 98 |
| 800×600 | 454 → 0,07 | 444 → 22 | 305 → 325 |
| 1280×720 | 761 → 0,08 | 760 → 33 | 538 → 537 |

Статичный сценарий: 160 blits → 0 после прогрева на каждом размере.
Спрайт движется на один пиксель; 160 blits сохраняются, запрашиваемая
область каждого уменьшается с полного кадра до 17×16. При 1280×720
в медианном прогоне спрайта draw ≈0,81 → 0,45 мкс, pump ≈0,10 → 0,06
мкс, GDI ≈752 → 14 мкс. На таких малых интервалах QPC и sampling
заметны; из draw/pump не делаем вывода об ускорении.
Полный redraw по-прежнему отправляет весь кадр; выигрыша не обещаем.
Разброс времени полного present зависит от GDI/desktop, особенно на
320×240; счётчики не показывают дополнительного blit или объёма DIB.

`tests/window_present_cost_contracts.rs` отдельно проверяет bounds и
stride, отсутствие blit для статичного кадра, clipping, прозрачный no-op,
retry после неуспеха, move Canvas, смену пары, invalidation и input/close
без передачи пикселей. Опциональный native report проверяет реальные
пиксели маленького кадра и восстановление после `InvalidateRect`.

Windows: 49 адресных тестов прошли (без opt-in report), включая Unicode
Win32 input и новые bounds/lifecycle contracts; native report прошёл отдельно.
Два legacy `canvas_model` теста падают при компиляции из-за отсутствующего
`SK_THREAD_LOCAL`; оба падения воспроизведены на чистом `3699ebd`. Legacy
генератор не менялся. WSL: 29 headless/Unicode тестов под ASan/UBSan с leak
detection и sanitizer negative control прошли. Полный suite не запускался.

Артефакты: `target/window-present-audit/{before,after,after-verified}/`.
Запускать с доступной desktop-сессией Windows:

~~~powershell
$env:SKADI_REQUIRE_NATIVE_TESTS = "1"
$env:SKADI_PRESENT_REPORT_DIR = "target/window-present-audit/local"
cargo test --test window_present_cost_contracts report_native_window_present_cost -- --nocapture --test-threads=1
Remove-Item Env:SKADI_PRESENT_REPORT_DIR
~~~

`SKADI_PRESENT_REPLAY=1` пересобирает сохранённый `capture.c` без изменения
его lowering. Timing не является CI threshold.

<a id="channel-contention-2026-11-04"></a>
## Desktop Channel MPSC/MPMC: 2026-11-04

Baseline `72f30e5`. У desktop ring queue одна блокировка, отдельные
`not_empty`/`not_full` и один сигнал на успешную операцию. Broadcast
используется для `close` и отмены, а не в обычном send/receive. Нативные
wait loops проверяют predicate под mutex, отслеживают Task cancellation
и сохраняют deadline, вычисленный перед захватом lock.

Baseline probe обнаружил регулярные вызовы `WakeConditionVariable` /
`pthread_cond_signal` при отсутствии зарегистрированного ожидания на
противоположной стороне. При capacity 1 почти все сигналы необходимы;
при очереди с запасом свободных слотов заметная доля вызовов лишняя.
Пробная замена `(index + 1) % capacity` на compare-and-wrap в отдельном
capture не дала устойчивого выигрыша, в том числе в serial-контроле.
Она не входит в production diff.

Под существующим mutex ведутся два счётчика: receive waiters и send
waiters. Регистрация счётчика происходит перед condvar wait, decrement
после повторного захвата lock и до выхода по cancellation/timeout.
Нулевой счётчик доказывает, что сигнал не нужен. Положительный
счётчик может включать уже разбуженный поток, ожидающий mutex, поэтому
мы не называем каждый сохранённый сигнал фактическим OS wakeup.
Сигнал сохраняется для каждого нового ресурса при наличии waiter,
не только на переходе empty→nonempty или full→nonfull. `close` и
cancel по-прежнему broadcast. Не менялись deadlines, payload ownership,
условия `try_send`, fairness, API и ESP runtime. Цена: два `size_t` на
desktop queue и обновление счётчика только при реальном wait; новых
аллокаций или блокировок нет.

### Методика

`tests/channel_contention_cost_contracts.rs` компилирует сгенерированный
Unicode C, в котором native workers стартуют через `sk_task_start` с
реальным Task wait/cancel context. Windows MinGW GCC 15.2.0 и WSL GCC
11.4.0, x86-64, O2. Матрица: 1×1, MPSC 4×1, MPMC 4×4 с capacity
1/7/64/256, отдельно `Int` с положительным таймаутом и `Text` 64 байта.
4 000 сообщений на producer. Один прогрев, пять измерений; время от
разрешения работы после общего барьера до join/drain. Queue/thread
setup, проверка результата и сортировка latency samples вне интервала.
Проверяются все уникальные scalar ID, точное число полученных сообщений,
длина и контрольные байты Text. Send latency берётся на каждом 64-м вызове;
Text включает owning snapshot. Serial-контроль: 300 000 send/receive
пар с чередованием `try_send` и `send_for(..., 0ns)`, capacity 7, без ожиданий.

Счётчики сняты отдельным C build: ожидание учитывается под тем же lock,
отдельно записаны обычные и лишние вызовы notification. Timing build не
содержит этих probes. Показатели времени зависят от scheduler и не
используются как CI thresholds; Win32 и WSL напрямую не сравниваются.

### Результаты

Повторный парный прогон: baseline воспроизведён из сохранённого C, final
сгенерирован отдельно. Ниже медианы времени партии (мс) и отдельно
медианы sampled send p95 по прогонам (мкс), до → после:

| Сценарий | Windows, мс | WSL, мс | Windows send p95, мкс | WSL send p95, мкс |
| --- | ---: | ---: | ---: | ---: |
| Serial, 300 000 пар | 8,67 → 8,54 | 7,66 → 6,13 | — | — |
| 1×1 Int, cap 64 | 0,55 → 0,34 | 3,72 → 3,58 | 0,70 → 0,60 | 0,08 → 0,06 |
| 4×1 Int, cap 64 | 4,79 → 5,14 | 70,22 → 72,26 | 12,20 → 13,80 | 110,48 → 111,05 |
| 4×4 Int, cap 1 | 167,68 → 170,35 | 940,35 → 895,80 | 51,00 → 54,20 | 285,96 → 294,91 |
| 4×4 Int, cap 7 | 10,57 → 12,15 | 210,63 → 211,71 | 23,50 → 26,20 | 308,75 → 320,22 |
| 4×4 Int, cap 64 | 5,38 → 5,50 | 33,46 → 32,13 | 16,40 → 16,90 | 31,99 → 35,43 |
| 4×4 Int, cap 256 | 4,15 → 4,53 | 10,79 → 9,38 | 15,90 → 20,90 | 1,22 → 1,07 |
| 4×4 Int, cap 64, timeout 2s | 5,74 → 5,67 | 31,68 → 32,07 | 19,10 → 15,80 | 33,95 → 12,06 |
| 4×4 Text, cap 64 | 11,29 → 10,93 | 33,12 → 31,47 | 10,10 → 10,10 | 35,95 → 27,24 |

В 4×4 Int cap 64 baseline вызывал по 16 000 уведомлений о данных
и месте. Медианы заведомо лишних вызовов по направлениям: Windows
8 033 / 8 822, WSL 3 001 / 3 755. После правки оба счётчика лишних
вызовов равны нулю во всех пробах, при полной доставке. Для cap 1
лишних вызовов изначально мало: Windows 0 / 2, WSL 97 / 87. В serial
контроле ровно 600 000 обычных сигналов → 0. Сигналы и waits в разных
прогонах нельзя сопоставлять как точное число OS wakeups.

Оптимизация убирает доказанно лишние API-вызовы, но не обещает роста
MPMC throughput. В частности, Windows cap 7 в повторном замере стал
медленнее, а в первом проходе различие было минимальным (10,73 мс
до и после). Эффект последовательного WSL-контроля воспроизвёлся;
под нагрузкой доминируют ожидания и scheduler, и часть p95 растёт.
Раздельный modulo experiment для serial: Windows 8,68 → 8,75 мс,
WSL 7,26 → 7,18 мс на первой паре. Его убрали.

### Проверки и повторение

Новый regression contract: 4×4 с cap 1, cap 7 (не степень двойки)
и managed Text; уникальные ID, drain и close. Отдельно
на каждой стороне паркуются четыре участника, один отменяется,
один успешно передаёт/получает, оставшиеся двое завершаются по close.
Нулевые и положительные timeout не меняют очередь или получатель
на отказе и не оставляют зарегистрированных waiters. Serial budget
фиксирует ноль лишних notification calls без временного порога.

Windows и WSL: по 89 адресных тестов (без двух opt-in reports, запущенных
отдельно для замеров). WSL suite включал ASan/UBSan с leak detection
для поддерживающих его C fixtures и negative control; legacy
task_model_runtime компилируется отдельно без инструментирования.
Новый MPMC/cancel/close contract и negative control прошли TSan.
Полный language/CLI suite не запускался.

Артефакты: `target/channel-contention-audit/{windows,linux}-{before,wrap,notify,after}/`.
`timing.c`/`probe.c`, compiler version и CSV сохраняются отдельно.

~~~powershell
$env:SKADI_REQUIRE_NATIVE_TESTS = "1"
$env:SKADI_CHANNEL_REPORT_DIR = "target/channel-contention-audit/local"
cargo test --test channel_contention_cost_contracts report_native_channel_contention -- --nocapture --test-threads=1
Remove-Item Env:SKADI_CHANNEL_REPORT_DIR
~~~

`SKADI_CHANNEL_REPLAY=1` пересобирает выбранные C captures без нового
lowering. Для sanitizers запускать contract без report directory.

<a id="game-aggregates-2026-11-04"></a>
## Агрегаты на игровом срезе: 2026-11-04

Baseline lowering: `861ab2a`. «Робоколония» в этой рабочей копии ещё
на стадии дизайна. `benchmarks/robot-logistics-cost.skd` — отдельный
исполняемый headless-срез, не реализация полной игры. Он моделирует
фиксированный шаг доставки: тележка хранит Text-имя, вложенный Route
с Int List и курсором, позицию и счётчик доставок. Tick обновляет
тележки в порядке ID; draw читает состояние и рисует позиции в Canvas.
Отсутствуют GUI, sleep и внешние зависимости. Файл можно запустить
из корня репозитория обычным `skadi quick-run benchmarks/robot-logistics-cost.skd`.
Проверенный итог default-сценария: `scene,6374,1580555971`.

### Статический анализ и изменение

`fleet[i] = advance(fleet[i])` и `new Cart cart = fleet[i]` в draw
требуют самостоятельного значения. Baseline делал его в промежуточном
record slot, затем переносил целый carrier в уже известный конечный
slot и сбрасывал источник. Эта вторая подготовка не нужна. Необходимая
глубокая копия имени и вложенного List остаётся.

Unicode lowering теперь читает checked indexed place сразу в fresh
slot обычного value-аргумента или явно типизированного объявления
record. Borrow не покидает подготовку значения: snapshot готов
до вычисления следующего аргумента. OOM cleanup по-прежнему владеет
частично подготовленным значением, текущий allocator и bounds checks
не меняются. Live assignment, Task/Channel, untyped declarations и
другие выражения не получают новых правил. Return и write-back в
List сохраняют свою подготовку; не считаем их доказанно лишними.

### Счётчики

96 тележек × 160 тиков, маршрут из 32 Int. Windows и WSL дали
одинаковые значения. Setup флота, вычисление checksum и вывод
не входят в счётчики:

| Операция | До | После |
| --- | ---: | ---: |
| Fresh record copies | 30 720 | 30 720 |
| Fresh record takes | 61 440 | 30 720 |
| Reset, включая вложенный Route | 122 880 | 61 440 |
| Drop, включая вложенные поля | 184 320 | 122 880 |
| Запросы выделения памяти | 61 440 | 61 440 |
| Запрошено байт | 5 806 080 | 5 806 080 |
| Явный memcpy, байт | 4 085 760 | 4 085 760 |

Итого удалены два carrier transfers на тележку/тик. C assignments
не входят в `memcpy_bytes`, и счётчики helper calls не выдают число
физических байтов, записанных после оптимизаций C-компилятора.
Аллокации и payload copy остаются прежними. В частности, draw
всё ещё создаёт независимую локальную тележку: не подменяем её
скрытым alias на List.

### Время и проверка результата

Повторный последовательный replay сохранённых C captures. Windows
MinGW GCC 15.2.0 и WSL GCC 11.4.0, x86-64, O2. Один warm-up,
пять измерений на размер, медианы в мс. Внутренний интервал включает
160 тиков с draw, но не setup флота, checksum и вывод. Process wall
включает запуск, setup, cleanup и polling. Timing build не содержит
probes; счётчики получены в отдельном build.

| Тележки / длина маршрута | Windows цикл | WSL цикл | Windows процесс | WSL процесс |
| --- | ---: | ---: | ---: | ---: |
| 24 / 32 | 1,65 → 1,64 | 0,98 → 0,89 | 12,03 → 12,98 | 5,62 → 5,60 |
| 96 / 4 | 5,62 → 5,40 | 4,03 → 4,01 | 13,02 → 12,93 | 5,56 → 5,50 |
| 96 / 32 | 5,68 → 5,69 | 2,95 → 2,57 | 12,52 → 13,03 | 5,51 → 5,51 |
| 96 / 128 | 5,86 → 5,72 | 3,15 → 2,63 | 12,99 → 13,00 | 5,60 → 5,61 |
| 240 / 32 | 13,42 → 13,20 | 6,78 → 5,80 | 23,97 → 24,05 | 10,63 → 10,78 |

Ускорение внутреннего цикла WSL наблюдалось на нескольких размерах.
На Windows разница мала, а в process wall time стабильного выигрыша
нет. Числа не являются прогнозом для полноценной игры или порогом CI.
Каждый прогон сверяет итоговый score и checksum кадра с независимой
Rust-моделью, а не просто сравнивает baseline с final.

Новые контракты O0/O2 закрепляют бюджет copy/take/reset и содержимое
сцены. Дополнительно проверяются однократная оценка индекса,
замена всего List следующим аргументом, независимая копия из вложенного
List, OOM при копировании и OOM при вычислении следующего аргумента
после готового snapshot. Проверяются heap, reader и placement cleanup.

Артефакты: `target/game-aggregate-audit/{windows,linux}-{before,after}/`.
Там сохранены исходные Skadi fixtures, отдельные timing/probe C captures,
compiler version и CSV.

~~~powershell
$env:SKADI_REQUIRE_NATIVE_TESTS = "1"
$env:SKADI_GAME_COST_DIR = "target/game-aggregate-audit/local"
cargo test --test game_aggregate_cost_contracts report_game_aggregate_cost -- --nocapture --test-threads=1
Remove-Item Env:SKADI_GAME_COST_DIR
~~~

`SKADI_GAME_COST_REPLAY=1` проверяет совпадение Skadi fixture и
пересобирает сохранённый C. Для sanitizers не задавать report directory.

<a id="text-path-boundaries-2026-11-05"></a>
## Desktop-границы Text и Path: 2026-11-05

### Статический проход

| Граница | Необходимая работа | Что проверили или изменили |
| --- | --- | --- |
| `args()` | POSIX: определить длину C-строки; Windows: строго преобразовать UTF-16 в UTF-8. Построить независимый снимок каждого аргумента | На heap раньше создавался обычный Text, затем отдельный List slot с копией payload и индекса. Теперь Text строится сразу в конечном слоте; в регионе используется прежний формат блока |
| `read`, `File.read_all`, `input`, `text_from_utf8` | Проверить внешние байты, посчитать скаляры, сохранить Text. Для длинного не-ASCII нужен индекс контрольных точек | Длины уже известны от чтения или List; повторного strlen нет. Построение индекса остаётся отдельным проходом; его стоимость не скрываем и не меняем алгоритм в этом checkpoint |
| Готовый `Path`, копирование и POSIX `fs.list` | Сохранить непрозрачные байты и независимое владение | Убрали NUL-поиск перед копией. Typed-литералы проверены при компиляции, имена ОС уже NUL-terminated, `fs.join` проверяет оба входа. Path не переносится через поддерживаемый C ABI |
| Аргумент для ОС и `fs.join` | Допускается обычный Text с вложенным NUL; Windows требует UTF-16 и проверяет UTF-8 | Проверки на границах сохранены. POSIX-имя не становится Text и может содержать невалидный UTF-8 |

Windows-конвертация argv по-прежнему использует промежуточный UTF-8 буфер.
При проверке можно рассмотреть отдельно расход на sizing/fill и checkpoint
construction, но текущие замеры не дают основания менять формат Text, добавлять
кеши или убирать проверки внешнего входа. Разбор `input` и стратегия scratch
для чтения также не менялись.

### Счётчики и время

Для `args()`: четыре аргумента (ASCII и Unicode по n скаляров, пустой
и один emoji). Для Path: копия списка двух путей по n и 1 байту.
Значения на одну операцию, n=2048, одинаковые при O0/O2:

| Операция | Windows | WSL |
| --- | ---: | ---: |
| args: запросы выделения памяти | 11 → 8 | 7 → 4 |
| args: запрошено байт | 25 486 → 16 871 | 17 286 → 8 671 |
| args: явный memcpy, байт | 16 643 → 8 196 | 16 643 → 8 196 |
| args: байты, поданные на UTF-8 measure / checkpoint pass | 8 196 / 6 144, без изменений | 8 196 / 6 144, без изменений |
| Path List: NUL-поиск (длина диапазонов memchr) | 2 049 → 0 | 2 049 → 0 |
| Path List: выделения / скопировано байт | 3 / 2 049, без изменений | 3 / 2 049, без изменений |

Для POSIX `fs.list` на 128 именах по 10 байт диапазон NUL-поиска
сокращается с 1 291 до 11 байт (проверка входного каталога). Количество
аллокаций и поиск длины имени не меняются.

Неинструментированный O2, 1024 повторения, один прогрев и пять измерений,
медианы внутреннего цикла (мс). Замеры по отдельным запускам, не CI threshold:

| n | args Windows | args WSL | Path copy Windows | Path copy WSL |
| ---: | ---: | ---: | ---: | ---: |
| 32 | 3,46 → 3,18 | 0,76 → 0,77 | 0,61 → 0,55 | 0,17 → 0,21 |
| 256 | 10,53 → 11,22 | 3,86 → 3,70 | 0,91 → 0,75 | 0,17 → 0,16 |
| 2048 | 73,40 → 76,01 | 25,93 → 28,89 | 0,94 → 1,17 | 0,24 → 0,22 |

Устойчивого выигрыша по времени не видно. Подтверждённый результат —
меньше выделений, копий и сканирований, а не обещание ускорения программы.
Тесты проверяют бюджеты, Unicode-индекс, пустой аргумент, независимость
снимков, перенос из региона, отказ на malformed input/OOM без частичного
commit, отклонение NUL перед файловой операцией и непрозрачные POSIX-имена.

Для повторения: `cargo test --test text_path_boundary_cost_contracts -- --nocapture --test-threads=1`.
С `SKADI_BOUNDARY_REPORT_DIR` тест сохраняет CSV и исходные Skadi/C captures
и запускает замеры времени. Для ASan/UBSan переменную каталога не задавать.

<a id="memory-io-scratch-2026-11-05"></a>
## Временные I/O-буферы в Memory: 2026-11-05

Проверяли, какие буферы не становятся частью результата, но расходуют регион
до `Memory.reset()`. Обычные самостоятельные значения, старый backing List после
роста и резервы child-region не считаются временным scratch: их время жизни и
гарантии аллокатора не менялись.

- Короткие `read` и `File.read_all`: если первая порция уже достигла EOF,
  валидируем и копируем данные прямо из существующего 4 КиБ стекового
  буфера в финальный Text. До этого создавался второй 4 КиБ буфер, даже
  если в файле было несколько байт. Ошибка чтения и лимит проверяются
  до создания Text. При ровно 4096 байтах EOF ещё не известен;
  проверенный streaming path сохраняется.
- Desktop `input`: первые 256 байт (или меньше по Int-профилю) лежат в
  локальном буфере. Длинная строка переходит на прежний геометрический рост
  в аллокаторе назначения. Стековый указатель не публикуется в Text и не
  передаётся в release. ESP-IDF не получает дополнительный буфер на стеке.
- Временные UTF-16 пути для Win32, конвертация argv и scratch больших
  входов остаются отдельными кандидатами. Не добавляли общий rewind,
  скрытый heap fallback или автоосвобождение пользовательских значений.

16 операций в одном fixed Memory без reset; Windows и WSL, O0/O2, x86-64.
Открытие File вынесено до счётчиков. `bump` включает header и выравнивание.
Во всех строках ноль host allocations во время измеряемой серии.

| Сценарий, байт на операцию | Region requests | Bump, байт | Явный memcpy, байт |
| --- | ---: | ---: | ---: |
| File.read_all, 64 | 32 → 16 | 69 113 → 2 809 | 2 048 → 1 024 |
| File.read_all, 1024 | 32 → 16 | 84 473 → 18 169 | 32 768 → 16 384 |
| File.read_all, 4095 | 32 → 16 | 133 624 → 67 320 | 131 040 → 65 520 |
| File.read_all, 4096 | 32 → 32 | 133 625 → 133 625 | 131 072 → 131 072 |
| input, 256 | 32 → 16 | 10 745 → 5 881 | 4 096 → 4 096 |
| input, 257 | 48 → 32 | 19 706 → 14 842 | 8 208 → 8 208 |
| input, 1024 | 64 → 48 | 49 145 → 44 281 | 28 672 → 28 672 |

Неинструментированный O2, 128 операций, один прогрев и пять измерений,
медианы внутреннего интервала в мс. Измерения по отдельным запускам:

| Сценарий | Windows | WSL |
| --- | ---: | ---: |
| File.read_all, 64 | 0,619 → 0,556 | 0,412 → 0,196 |
| File.read_all, 1024 | 1,087 → 1,093 | 0,770 → 0,537 |
| File.read_all, 4095 | 2,524 → 2,590 | 1,963 → 1,762 |
| input, 64 | 0,341 → 0,322 | 0,112 → 0,098 |
| input, 256 | 0,794 → 0,797 | 0,300 → 0,289 |
| input, 1024 | 2,629 → 2,760 | 1,538 → 1,593 |

Результат по времени не универсален. Подтверждённый выигрыш — ёмкость
региона. GCC O2 `-fstack-usage` для timed entry с inline input на 64 байтах:
Windows 896 → 1120 байт, WSL 800 → 1072. Это кадр скомпилированной
функции, не полная глубина стека. Для read уже существовал стековый буфер:
тот же кадр не вырос (Windows 4928 → 4912, WSL 4944 → 4912).

Тест с 1 КиБ Memory проверяет короткие чтения, отказы на невалидном UTF-8 и
Unicode CRLF input без reset. OOM-инъекция проходит оставшиеся allocations
по очереди; EOF, лимиты, содержимое и прежний результат при отказе сохранены.
Повторение: `cargo test --test memory_io_scratch_contracts -- --nocapture --test-threads=1`.
С `SKADI_MEMORY_SCRATCH_REPORT` сохраняются Skadi/C и CSV, запускаются
замеры. Снимки прохода: `target/memory-io/{windows,linux}-{before,after}/`.

<a id="windows-path-scratch-2026-11-05"></a>
## Временные UTF-16 пути на Windows: 2026-11-05

В Unicode backend `fs.open`, `read`/`write`, `fs.is_dir` и `fs.list`
передают путь Win32/CRT синхронно. Раньше общий конвертер всегда запрашивал
размер UTF-16, выделял точный буфер и затем конвертировал. Heap scratch
освобождался после вызова; region scratch занимал место до reset.
`fs.list` уже дописывал поисковый суффикс в тот же буфер.

Теперь вызывающая функция держит 128 единиц UTF-16 на стеке. Если длина
UTF-8 в байтах гарантирует вместимость с NUL (и двумя символами под
суффикс для `fs.list`), делаем одну строгую конвертацию. Иначе
[MultiByteToWideChar](https://learn.microsoft.com/en-us/windows/win32/api/stringapiset/nf-stringapiset-multibytetowidechar)
по-прежнему запрашивает точное число единиц UTF-16; выделение нужно,
только если результат не помещается. Это не новый лимит пути.
Внешние NUL и невалидный UTF-8 по-прежнему отклоняются. Аллокатор
длинного пути и захват ошибок ОС до освобождения буфера не изменились.
Имена результатов `fs.list` владеют собственными UTF-8 данными.
POSIX, обратная конвертация argv и старый C backend не менялись.

32 цикла `is_dir → open/close → list` в одном fixed Memory без reset;
Win64 MinGW GCC, O0 и O2. В каталоге один файл `x`, путь к нему на два
байта длиннее имени каталога. Счётчики выделений включают необходимые
64 выделения для результатов перечисления. Host fallback отсутствует.

| Имя каталога | Запросы размера | Конверсии с записью | Выделения в регионе | Bump, байт |
| --- | ---: | ---: | ---: | ---: |
| ASCII, 32 байта | 96 → 0 | 96 → 96 | 160 → 64 | 17 920 → 5 632 |
| ASCII, 125 байт | 96 → 0 | 96 → 96 | 160 → 64 | 34 816 → 5 632 |
| ASCII, 130 байт | 96 → 96 | 96 → 96 | 160 → 160 | 36 352 → 36 352 |
| 79 кириллических букв и emoji | 96 → 96 | 96 → 96 | 160 → 64 | 27 136 → 5 632 |

Дополнительная граница 126 байт: `is_dir` ещё помещается по верхней
оценке, `open` и `list` выделяют scratch, включая место для NUL и
суффикса. Нативный тест также выполняет 32 открытия короткого пути
в 64-байтном регионе, затем проверяет OOM длинного пути в том же
регионе и отказ на непрозрачном Path с невалидным UTF-8.

Парный replay неинструментированных O2 captures: 256 циклов, один
прогрев, медианы семи измерений с чередованием порядка before/after.
ASCII 32: 14,52 → 14,10 мс; ASCII 125: 14,83 → 15,25 мс;
ASCII 130: 27,13 → 25,56 мс; многобайтный путь: 25,98 → 23,75 мс.
Это цикл с вызовами ОС, а не микробенчмарк конвертера. Даже контроль
длинного пути меняется по времени без изменения числа выделений;
устойчивого ускорения не заявляем. На коротком timed fixture
GCC `-fstack-usage`: кадр с inline вызывающими функциями
1296 → 1552 байта; кадр конвертера 128 → 128 байт.

Повторение: `cargo test --test windows_path_scratch_contracts -- --nocapture --test-threads=1`.
С `SKADI_WIN_PATH_REPORT` тест пишет C captures, CSV и замеры;
артефакты прохода в `target/win-path-audit/{before,after}/`.

<a id="windows-argv-scratch-2026-11-05"></a>
## Windows argv: временные буферы конвертации: 2026-11-05

`CommandLineToArgvW` разбирает командную строку в UTF-16. Каждый аргумент
раньше получал отдельный временный UTF-8 блок (даже пустой получал 1 байт
под NUL). Блок нужен только до построения независимого Text; в Memory
он продолжал занимать бюджет до reset. Это не аллокация Windows для
самого argv и не аллокация результата.

Теперь один локальный буфер на 256 байт UTF-8 плюс NUL переиспользуется
между аргументами. После определения точного размера более длинный
аргумент использует прежний allocator. Стековый указатель не сохраняется
в результате. Строгая конвертация, Int-профиль, освобождение Windows argv,
проверка/индексация Text и откат результата при ошибке сохранены.
POSIX и создание владеющих имён `fs.list` не менялись.

Четыре аргумента: ASCII и смешанный Unicode по n скаляров, пустой и emoji.
Одна операция, Windows x86-64, GCC O0/O2. Requested bytes считаются без
заголовков/выравнивания и без внутренних выделений Windows:

| n | Выделения heap / регион, до → после | Запрошено heap, байт | Запрошено в регионе, байт |
| ---: | ---: | ---: | ---: |
| 32 | 8 → 4 | 495 → 359 | 471 → 335 |
| 256 | 8 → 5 | 2 311 → 2 048 | 2 287 → 2 024 |
| 2048 | 8 → 6 | 16 871 → 16 865 | 16 847 → 16 841 |

Явный memcpy, проходы проверки и индексации остались прежними.
В 512-байтном регионе тест подтверждает границу: аргумент ровно в
256 байт проходит, 257 байт требует дополнительный блок и получает OOM.
Инъекции отказа проверяют каждое оставшееся выделение, включая scratch
длинного аргумента, без частичной замены списка. Проверки malformed UTF-16,
кавычек, пустых аргументов и Unicode-порядка продолжают выполняться.

Парный O2 replay: один прогрев, медиана семи прогонов с чередованием
before/after. 1024 heap snapshots и 128 snapshots в одном регионе
без reset, соответственно. Внутреннее время в мс:

| n | Heap | Регион |
| ---: | ---: | ---: |
| 32 | 3,11 → 2,74 | 1,00 → 0,95 |
| 256 | 9,65 → 9,37 | 2,00 → 2,25 |
| 2048 | 100,50 → 100,10 | 7,81 → 7,80 |

Подтверждённый результат по памяти не означает устойчивого ускорения.
На fixture n=32, GCC `-fstack-usage` с inline `args()`: кадр 1856 → 2000
байт на heap-сценарии и 1904 → 2064 на регионном.
Повторение: `cargo test --test text_path_boundary_cost_contracts -- --nocapture --test-threads=1`.
При `SKADI_BOUNDARY_REPORT_DIR` пишутся Skadi/C captures и CSV;
артефакты этого прохода в `target/win-argv-audit/`.

<a id="large-region-read-2026-11-05"></a>
## Большие чтения в Memory: 2026-11-05

`read` и `File.read_all` используют общий streaming reader. До изменения
при каждом росте scratch создавался новый блок, а накопленные байты
копировались. В регионе предыдущие блоки оставались заняты до reset.
Рост на месте теперь разрешён только для неопубликованного буфера чтения:
он должен быть последним выделением в текущем блоке, иметь тот же owner
и размер в header, а свободный хвост должен вмещать прирост. Иначе
сохраняется прежний путь выделения и копирования; heap не менялся.

Этот проход не перематывает регион и не передвигает другие значения.
Файл читается один раз. Проверки EOF, UTF-8, лимита, построение независимого
Text с индексом и сохранение старого значения на отказе не менялись.
Финальный scratch всё ещё занимает регион; переход в другой блок
может оставить и предыдущий буфер. Не вводили скрытый heap fallback.

Три чтения ASCII-файла в fixed Memory без reset, Windows и WSL x86-64,
O0/O2. Открытие File вне счётчиков; host allocations в серии отсутствуют.
Прирост на месте учитывается в bump, но не как новый запрос выделения.

| Размер файла | Запросы в регионе | Bump, байт | Явный memcpy, байт |
| ---: | ---: | ---: | ---: |
| 64 КиБ | 18 → 6 | 578 585 → 393 689 | 442 368 → 258 048 |
| 256 КиБ | 24 → 6 | 2 348 345 → 1 573 337 | 1 646 592 → 872 448 |
| 1 МиБ | 30 → 6 | 9 426 521 → 6 291 929 | 6 389 760 → 3 256 320 |

Неинструментированный O2: 8 чтений без reset, один прогрев и пять
измерений, медианы в мс. Отдельные серии, не порог CI:

| Размер | Windows | WSL |
| ---: | ---: | ---: |
| 64 КиБ | 2,48 → 2,44 | 2,20 → 1,88 |
| 256 КиБ | 9,80 → 9,50 | 8,41 → 7,91 |
| 1 МиБ | 38,22 → 37,92 | 36,59 → 30,87 |

На WSL выигрыш виден в этой серии; на Windows разница мала.
Контрактный тест проверяет 64 КиБ в регионе 140 КиБ: ранее созданный
Text остаётся доступен, кириллица пересекает границу блока чтения,
в файле есть NUL и emoji. Отдельно остаются тесты роста с переходом
между блоками, ошибок I/O, OOM и отката destination.

Повторение: `cargo test --test memory_io_scratch_contracts -- --nocapture --test-threads=1`.
С `SKADI_MEMORY_SCRATCH_REPORT` пишутся captures и CSV;
артефакты прохода в `target/large-read-audit/`.

### Что осталось по стоимости типов

- Регионные длинные входы: последний scratch для read, переход между
  блоками, длинные input/argv и временные пути выше стекового порога.
  Сначала стоит оценить нужность этих случаев на реальной нагрузке;
  изменения lifetime/allocator не следуют из нынешних цифр.
- Полная игра вместо headless-среза: отдельно измерить update, draw
  и present и проверить прикладную цену независимых копий. Не заменять
  копирование скрытым borrow.
- Платформенные хвосты: present вне Win32 при наличии другого backend;
  полный ESP-IDF Channel под нагрузкой, отдельно от desktop замеров.

<a id="log-analyzer-2026-11-06"></a>
## Завершающий прикладной checkpoint: анализатор логов, 2026-11-06

Стенд benchmarks/log-analyzer обновлён под Unicode Text, не оптимизирован
ради результата: Char заменён на Symbol для индексации, добавлен checked
args, размер файла проверяется через byte_len. Сохранены ASCII-контракт,
4096-символьные блоки с копированием (для ASCII это 4096 байт), таблица
из 4096 источников, агрегация и исходная сортировка вставками. Не заменяли
value-параметры на view и не обходили рантайм через C.

Skadi.toml явно задаёт Int=i32. Официальный CLI build проверен; run.py
теперь тоже вызывает CLI вместо старого byte-driver. Скрипт audit.py
экспортирует тот же Unicode lowering через tests/log_analyzer_cost_contracts.rs
и отдельно собирает ordinary, timing и probe C. Таймеры и счётчики
не смешиваются в одном исполняемом файле.

### Стадии и независимая проверка

args → read → setup → parse → collect → sort → output → cleanup.
read включает открытие/закрытие и подготовку передачи входа в analyze;
parse включает агрегацию. Cleanup измеряется после печати до возврата
из функции; список/строка и все runtime host allocations освобождаются.

На каждой платформе ordinary build прошёл 156 проверок Python oracle:
диапазоны, переполнения, EOF, границы блока, ошибки CLI, детерминированные
случайные записи и валидные Unicode-символы вне ASCII-алфавита логов.
Каждый timing/probe и парный before/after запуск также сверяет полный
отчёт по независимому oracle. Замеры: 1000/10000/100000 записей,
профили repeated/unique/mixed.

Probe считает runtime host calls, requested/live/peak bytes, явные
memcpy/memmove, strlen, UTF-8 measure/decoder, record helper calls,
temp frames и reader guards. Не считаются внутренние выделения
Windows/libc и физические C struct copies после оптимизатора.
Стенд использует heap: результаты регионных оптимизаций чтения
не выдаются за измеренные этим workload.

### Подтверждённая лишняя работа и исправление

Text[index] безусловно ставил reader guard даже при буквальном индексе
или простой переменной, которые не могут изменить владельца до получения
Symbol. Lowering теперь извлекает scalar без такого guard только для этих
двух форм. Выражения с вызовами/эффектами сохраняют прежнюю защиту.
Порядок вычисления, bounds checks и Text value/ownership semantics прежние.

| Профиль | Размер входа, байт | Frames/guards стадии parse, до → после | Heap calls parse | Memcpy parse |
| --- | ---: | ---: | ---: | ---: |
| unique, 1000 | 17 524 | 17 529 → 5 | 5 | 17 524 |
| unique, 10000 | 185 047 | 185 093 → 46 | 46 | 185 047 |
| unique, 100000 | 1 950 986 | 1 951 463 → 477 | 477 | 1 950 986 |
| mixed, 100000 | 2 594 736 | 2 595 370 → 634 | 634 | 2 594 736 |

Оставшиеся guards защищают slice исходной строки. Число выделений,
payload copies, UTF-8 measure и decoder calls в parse не менялись.
На ASCII parse не вызывает strlen, UTF-8 validation или decoder.

### Парные замеры

O2 без probes, один прогрев и семь измерений, порядок before/after
чередуется. Финальные серии Windows и WSL запускались отдельно.
Медианы стадии parse, мс:

| Профиль, 100000 записей | Windows | WSL |
| --- | ---: | ---: |
| repeated | 106,62 → 35,06 | 60,34 → 32,33 |
| unique | 121,75 → 41,96 | 68,11 → 37,80 |
| mixed | 153,22 → 50,40 | 84,97 → 44,47 |

Сумма setup/parse/collect/sort в каждом sample, медианы:
unique Windows 253,13 → 171,91 мс; WSL 168,68 → 138,68 мс.
Это вычислительные стадии, не весь процесс. Файловое чтение в WSL
использует Windows mount и не сравнивается с Windows как оценка C runtime.
Raw CSV содержит ordinary wall/kernel times и все стадии, включая I/O.

### Что не исправляли

- Блочный slice делает одну самостоятельную копию каждого блока:
  это выбранный алгоритм стенда, а не скрытый повторный обход.
- При unique/100000 сортировка делает около 11,8 млн record copy helper
  calls, но не выделяет память и не сканирует Text. Стоимость соответствует
  insertion sort и value-параметрам; не подменяли их другой семантикой.
- Вход проверяется как UTF-8 один раз при чтении, метаданные используются
  дальше. Подтверждённого повторного strlen или validation в parse нет.
- По probe live_end после cleanup равен нулю во всех измеренных случаях.

94 целевых core tests зелёные на Windows и WSL; WSL запускается с
ASan/UBSan и leak detection. Проверены обычные и effectful Text indices,
замена всей строки/списка во время вычисления индекса, bounds/recovery,
регионы, вложенные агрегаты и carrier lifetime. Полный language/CLI suite
не запускался; Clippy и docs consistency проверяются отдельно.

Артефакты: target/log-analyzer-audit/{windows,linux}-{before,after}/.
Там C captures, исходные входы, SHA-256, compiler metadata, counters,
ordinary/stage timings и paired.csv. Повторение из корня репозитория:

~~~powershell
python benchmarks/log-analyzer/audit.py --output target/log-analyzer-audit/new-run
~~~

Для пары с сохранённым baseline добавьте --baseline с его каталогом.
Исходник и границы стадий должны совпадать. Это завершающая прикладная
проверка текущего desktop-среза, не обещание отсутствия всех дефектов
или закрытия платформенных/embedded хвостов.
