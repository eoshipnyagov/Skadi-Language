# Аудит стоимости типов и операций

Дата: 2026-10-07. Внутренний документ; первый статический и измерительный проход.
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
| Text unbound len/index/slice | O(b), O(b), O(b+k) | Нет привязанной metadata; отдельный кандидат для общего representation |
| Text concat / join / input / read | O(b), новый payload | Копирование результата необходимо; повторные scans bookkeeping лишние |
| Text value/view argument | O(b) измерение длины на входе | Нет полной payload-copy при одном чтении; metadata можно передавать отдельно |
| Int/fixed-size List len/get/set | O(1) | Bounds и mutable receiver; implicit value-copy не нужна |
| Fixed-size List push | Amortized O(1), рост O(n) | Geometric capacity; malloc/realloc при росте необходимы |
| List value-copy | O(n+b), но Text storage добавляет O(n²) | Независимость необходима; repeated membership search нет |
| Text/struct-text List push/set | O(h+b) на сохранение | Snapshot нужен; полный поиск всей истории на каждый store подозрителен |
| Text List pop | Snapshot O(b), данные истории пока удерживаются | Lifetime safety необходима; reclamation требует доказательства отсутствия aliases |
| Memory allocation | Bump O(1); grow выделяет геометрические chunks | Host allocation при grow; fixed-region steady state без malloc |
| Memory clear/destroy | O(c), не O(1) | Освобождение growth chunks; root buffer clear сбрасывает offset |
| Struct ordinary copy | O(b + число текстовых полей) | Independent value semantics; лишние repeated scans устранены в этом проходе |
| Struct nested field replacement | Копирует текстовый payload всей root struct | Можно точнее владеть поддеревом; нельзя ломать partial-copy OOM atomicity |
| Channel scalar send/receive | O(sizeof(T)) + synchronization/wait | Два memcpy через очередь необходимы; blocking latency не ограничена n |
| Channel Text/struct send | Snapshot O(b), heap allocation | Ownership нужен; failed/full/closed try_send сначала тоже готовит копию |
| Channel receive/destroy | Transfer; unread backlog drop O(messages+b) | Не второй snapshot, если allocator подходит; drain необходим |
| Task Text/struct capture | Копия до старта, struct затем копируется value-параметром | Изоляция нужна; sole-owner adoption может убрать вторую копию |
| Duration/ByteSize/Angle/label/tag | Fixed-size O(1), без dynamic payload | Range/overflow checks необходимы |
| Vec2/3/4 | Fixed-size O(1), без dynamic payload | Размерность фиксирована; scalar arithmetic/helper overhead измерять отдельно |
| Path/fs.list | Text costs; fs.list ещё dup + store + membership search | Первый dup перед synchronous list snapshot можно устранить отдельно |
| File | System I/O + O(bytes) read/write, Text result allocation | Нельзя путать syscall latency и асимптотику; path conversion на Windows тоже работа |
| Canvas/Window | Pixel access O(1), clear/checksum/present O(area) | Touch/copy pixels оправданы; отдельный pixel-budget benchmark ещё нужен |
| Temp bookkeeping | forget O(t) по frame chain; frames вокруг любых calls | Pure scalar/query calls не должны требовать owned-temp frame |

## Подтверждённые наблюдения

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
types также не выделяют dynamic payload, но scalar calls всё ещё создают temp frames
в программе, использующей Memory runtime.

## Устранено в первом проходе

- Managed temporary registration читает allocation provenance, не вычисляет длину.
- Text assignment измеряет source один раз и переносит известную длину после copy/
  adoption; OOM и release-before/after ordering сохраняются.
- Struct field snapshot использует уже вычисленную длину, не сканирует новую копию.

Это bounded изменения. List storage, обязательные snapshots и Queue/Task lifecycle
не перепроектировались во время измерений.

## Следующий порядок работы

| ID | Приоритет | Работа | Приёмка |
|---|---|---|---|
| COST-01 | Высокий | Убрать O(h) поиск при заведомо fresh/foreign List payload; затем membership index для reuse | Linear construction/copy counters; swap/index/pop lifetime и OOM tests зелёные |
| COST-02 | Высокий | Выделять temp frames только для owned results; capacity по реальным типам | Scalar queries без frames, payload cleanup/short-circuit/unwind сохраняются |
| COST-03 | Средний | Доработать Text metadata passing и оставшиеся concat/join scans | Без scanning large source на мелких queries; ABI и side effects прежние |
| COST-04 | Средний | Сократить retaining history списка без dangling pointers | Peak live bytes на repeated replacement; borrowed-expression lifetime доказан |
| COST-05 | Средний | Fresh struct/Task adoption и narrow nested-field replacement | Независимость, partial-copy OOM, TSan не ослаблены |
| COST-06 | Средний | fs.list лишний dup и заранее отказавшие sends | Copy/alloc counters; platform/I/O error behavior и close races прежние |
| COST-07 | Следующий проход | Canvas/Window, File/Path, Task throughput, large/deep structs, larger inputs | Dedicated budgets + whole-program timings, без flaky timing assertions |

Все COST IDs — performance backlog, не замена KR correctness registry. Первый
проход не объявляет аудит всех операций завершённым. Measurements остаются активными
tests, но не требуют навсегда сохранять сегодняшнюю квадратичную реализацию.

## Повторение

```text
cargo test -p skadi-compiler --test type_cost_contracts -- --nocapture
```

Для timing report задать `SKADI_COST_REPORT=1` в окружении и запустить:

```text
cargo test -p skadi-compiler --test type_cost_report -- --nocapture
```

Sanitizers нужны для проверки safety после оптимизации, но не для сравнения времени.
O0/O2 counters, uninstrumented timings и compiler/version всегда фиксируются отдельно.

Приёмка первого прохода: полный compiler в WSL — 720 passed / 0 failed / 0 ignored;
ASan/UBSan cost/Text/payload/slice suites — 60 passed / 0 failed, leak detection
включён; Windows cost probes — 10 passed / 0 failed. Clippy -D warnings, rustfmt,
diff check и audit-script syntax check прошли. Timing runner выполнен отдельно:
18 комбинаций scenario/size/optimization. CLI/TUI и HTML build не проверялись.
