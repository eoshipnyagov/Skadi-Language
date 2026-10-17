# Аудит стоимости типов и операций

Дата первого прохода: 2026-10-07. Расширенный проход: 2026-10-08.
Проверочный/lifecycle проход: 2026-10-09.
Внутренний документ разработки.
Приоритет: убрать лишнюю работу, не ослабляя владение, lifetime, bounds и OOM safety.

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

## Статическая карта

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
| Canvas/Window | Pixel O(1), clear/checksum/present O(area); fills ограничены viewport, line — major axis viewport, large circle — O((width+height) log radius) | COST-08 реализован; bounds и KR-044/045 guards сохранены. Window presentation отдельно не измерялся |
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
| COST-02 | Закрыт для текущего planner | Frames для owned results/read guards, capacity по реальным типам | Scalar/query frames = 0, KR-042/COST-04 cleanup и unwind сохранены |
| COST-03 | Known-input slice закрыт; opaque producers отдельно | Internal parameters, container reads/iteration, concat/join/slice reuse metadata | Zero query scans; exact-result cache только при proof, binary/NUL fallback и KR-042 сохранены |
| COST-04 | Heap закрыт; region отдельно | Slots владеют snapshots; последний slot освобождает heap через KR-042 guards | Bounded live/peak heap, shared slots/pop/partial OOM; регионный budget прежний |
| COST-05 | Закрыт для текущего struct lowering | Fresh struct/value-parameter/Task adoption и narrow nested-field replacement | Идентичность соседнего storage, independent named values, partial OOM, region budget и Task transfer закреплены |
| COST-06 | Native slice закрыт; ESP full queue отдельно | fs.list/args — один snapshot; native Text/struct try_send fast reject до copy | Zero rejected alloc/scan/copy; accepted snapshots и close/full races сохранены. Blocking/timed sends не менялись |
| COST-07 | Следующий проход | Canvas/Window, File/Path, Task throughput, large/deep structs, larger inputs | Dedicated budgets + whole-program timings, без flaky timing assertions |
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
