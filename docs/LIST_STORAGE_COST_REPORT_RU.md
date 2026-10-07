# List(Text): хранение и стоимость COST-04

Дата: 2026-10-08. Область: heap Text/Path и текстовые поля конечных struct в List.
Memory allocator и регионный layout не перестроены. Это не полный аудит языка.

## Итоговое хранение

Heap больше не содержит цепочку всей истории snapshots. Владельцы — элементы
списка и кратковременные подготовленные значения перед commit. У каждого
snapshot один служебный size_t-счётчик; same-list reuse увеличивает его,
замена/pop уменьшает. После последнего элемента release освобождает allocation,
либо KR-042 откладывает его до завершения активного чтения. Сам get/index не
увеличивает счётчик. Поиска истории, sweep, GC threshold и новых keywords нет.

Destructor проходит текущие slots в обратном порядке; shared snapshot
освобождается один раз. Temporary result сохраняет len в существующем SkTempEntry,
без отдельного allocation и без увеличения записи. Partial struct push/set
освобождает уже подготовленные heap fields при отказе, не меняя старые slots.
Pop готовит independent result до освобождения source slot.

Первый вариант использовал doubly-linked heap chain и node на 24 байта.
Замеры показали лишние 16 байт на snapshot при construction/copy. Он заменён
вариантом без heap chain: node снова **8 байт** на данном x86-64, как до изменений.
Region по-прежнему использует прежний 8-байтный prefix/chain и bump lifetime:
отдельные строки не возвращают capacity до clear/destroy. Одинаковый размер
узлов на других ABI не является обещанием; используются sizeof/offsetof.

## Методика

`tests/list_storage_report.rs`: build, replace, reuse, pop/push, copy;
n=4096/65536, payload=8/64 байта, O0/O2. 40 конфигураций на каждую фазу.
Один warm-up, median пяти запусков. Таймер операций отделён от таймера всего work:
второй включает setup и lexical cleanup, но не запуск процесса и output.
Числа durations относятся к одному запуску с median total.

Heap counters запускаются **в отдельной instrumented сборке**, timings — без
counters и санитайзеров. Live/peak/requested включают managed Skadi headers и
backing storage, но не libc metadata/RSS. Requested — сумма запросов, не peak;
realloc может перенести buffer, этот дополнительный физический пик не измерен.
Все counter-runs проверяют нулевой live heap/readers после полного cleanup.

Baseline до COST-04 сохранён как generated C до редактирования runtime.
Для контрольного повторения before эти C-файлы перекомпилированы и исполнены
с новым test runner: это не новая генерация, ошибочно названная baseline.
Before/replay и after выполнены последовательно, без параллельного sanitizer
run. Окружение: WSL Linux x86-64, GCC 12.3.0. Времена — наблюдение этого окружения,
не CI threshold или универсальное обещание speedup.

## Before / After

n=65536, payload=64 байта, O2. В reuse три slots переставляют два общих snapshots;
в replace длина списка постоянно равна 1.

| Сценарий | Total до, ms | Total после, ms | Live до, bytes | Live после, bytes | Peak после, bytes |
|---|---:|---:|---:|---:|---:|
| Build | 6.355 | 6.187 | 8454192 | 8454192 | 8454192 |
| Replace | 6.503 | 1.543 | 7930057 | 201 | 322 |
| Reuse | 0.402 | 0.517 | 383 | 322 | 383 |
| Pop/push | 9.244 | 2.943 | 7930170 | 314 | 427 |
| Copy | 14.766 | 14.219 | 16908384 | 16908384 | 16908384 |

В replace operations-only: **5.429 -> 1.531 ms**; в pop/push:
**7.889 -> 2.935 ms**. Число новых allocations не изменилось:
65536 и 131072 соответственно. Выигрыш не от пропуска обязательных snapshots,
а от своевременного release и повторного использования памяти allocator.

У reuse есть цена: total **+0.115 ms**, около 29% в этом маленьком CPU-bound
цикле из 196608 set. Ни новых allocations, ни payload copies нет; добавились
операции со счётчиком владения. Это реальный tradeoff, не бесплатная оптимизация.
На build/copy heap footprint и requested bytes совпадают точно; разницу небольших
durations не следует выдавать за отдельное ускорение этих операций.

## Приёмка и повторение

`list_reclamation_contracts` закрепляет live/peak allocation bounds при
32/4096/65536 заменах, pop/push, shared slots, active reader, nested struct fields,
partial set/push OOM и прежний fixed-region reuse budget. Existing lifetime,
copy, KR-042 и cost contracts остаются обязательными.

```text
cargo test -p skadi-compiler --test list_reclamation_contracts
```

Timing report требует `SKADI_LIST_REPORT_PHASE=before` или `after`:

```text
cargo test -p skadi-compiler --test list_storage_report -- --nocapture
```

Артефакты: `target/list-storage-report/{before,after}/report.csv`, environment
и полные plain/counter C-программы. `SKADI_LIST_REPORT_REPLAY=1` запускает сохранённые
C-файлы выбранной фазы; без них replay завершится ошибкой. Не генерируйте before
новым runtime: label сам по себе не восстанавливает старую реализацию.

Полный language suite и HTML build в этом проходе не запускались. Region reuse
остаётся отдельной задачей; расход region capacity после repeated replacement
не исправляется heap slot counter.

Приёмка: 74 выбранных tests на Windows; 136 разных tests в sanitizer-enabled WSL
наборах с ASan/UBSan и leak detection; отдельный TSan worker test зелёный.
Числа включают semantic/shape guards. Clippy -D warnings, owned rustfmt, diff check
и sanitizer-script syntax check прошли. Установленный CLI не переустанавливался.
