# Unicode Text: source Task captures и результаты

Дата: 2026-10-11. Подключено к default Unicode CLI; desktop-only.
Используется прежний native Task runtime, не новый scheduler/RTOS.

## Поддержанный участок

Run, wait, stop, stopping и timed wait работают на новом carrier. Поддержаны
Task без результата, Text/Path, Int/Bool/Float/Duration, Vec2/Color/Rect и ordinary
value-safe struct results/captures. Mutable List/owning handles не становятся
произвольными task payloads. Channel(Text) передается как capability с lifetime lease.

```skadi
fn echo(Text text) returns Text { return text }
new Text text = concat("Я", "\0中")
Task(Text) task = run echo(text)
text = "changed"
new Text saved = wait task
output(saved)
```

Saved сохраняет UTF-8/NUL после rebinding. Выполняются настоящие потоки.

## ABI и ownership

Task имеет стабильный heap envelope: native runtime хранит pointer в header.
SkTask struct не перемещается между temporary/local binding. Captures/result
располагаются вместе с header; destructor определяется entry signature.

Аргументы вычисляются последовательно. Text/Path/records копируются в отдельный
heap snapshot до следующего argument evaluation. Worker использует прежний
function ABI; record owner передается callee, Text/Path живут до окончания вызова.
Heap wait принимает result owner без еще одной payload copy. Return borrowed
value parameter может копировать payload по обычному function contract.
Fresh declaration сохраняет allocator результата; assignment в regional binding
делает checked copy. OOM такой copy не откатывает уже выполненный join.

Wait освобождает envelope; ignored result освобождается. Программа обязана
выполнить wait по существующим lifecycle правилам. В unexpected runtime unwind
cleanup запрашивает stop и выполняет join, без detach/принудительного kill.
Worker без cooperation может заблокировать такой join: bounded shutdown не обещается.

Task alias declaration, ранее пропущенный semantic checker, теперь отклоняется
SC-SEM-070: объявление Task требует run. Копирование/move/reassignment Task запрещены.
Restart — новое объявление run/wait на следующей итерации, не assignment старому owner.

## Channel lease

Owning Channel остается один. Task capture удерживает queue storage до join/context
release, даже после return worker: stop еще может использовать wake callback.
Retain/release выполняются под существующим lock, без графа объектов/GC и без
дополнительного lease на каждую send/receive.

Scope drop владельца закрывает очередь и будит ожидающих, затем отпускает owner
reference. Tasks дочитывают принятые сообщения или обрабатывают closed. Последний
lease освобождает buffer/synchronization objects после join. Source ownership
restrictions не отменены; region-owned payload и call-scoped borrows остаются запрещенными.
Capture Channel требует named binding, не transient run worker(make()).
Legacy/ESP-IDF layout неизменен; counted lifetime включен только в desktop Unicode runtime.

## Wait и ошибки

Timeout не потребляет Task: handler обязан закончить lifecycle, например stop,
затем wait. Timed_out scoped к handler. Danger/external entries запрещены.
Unhandled worker error — fatal runtime failure, не успешный пустой Text и не второй
тип timeout. Wait выполняет join/cleanup и сообщает SC-RT-307. Timed handler остается
timeout-only; fallible I/O/channel operations следует обработать внутри entry.
Construction/start failures сообщают SC-RT-301 после освобождения captures.

## Стоимость и проверки

Capture Text — O(n), обычно одно payload allocation, без strlen/revalidation;
empty Text без payload storage. Envelope/native launch выделяются отдельно.
Read-only metadata и heap wait не аллоцируют payload. Snapshot/return copies и
cross-region transfer не скрываются обещанием zero-copy.

`tests/unicode_task_sources.rs`: 18 checks Windows GCC O0/O2 и Linux GCC
ASan/UBSan/leak detection: UTF-8/NUL, пять tasks и repeated run/wait, scalar/geometry/
record/Path/void results, stop/timeout, Channel pipeline, partial capture/envelope/
start failures, caller OOM, fatal worker error, regional assignment после clear,
late argument mutation/move и owner scope exit. Metadata cost проверен на
0/1/64/1024 символах. Allocator counters atomic, чтобы harness не создавал data race.

CLI smoke запускает пять workers и cancellation. Standalone
[пример](../../examples/unicode-task-pipeline/main.skd) работает через quick-run.
Соседние channel/container/control/recovery checks и Clippy проверяются отдельно;
полный language/CLI suite не запускался.

Checkpoint 2026-10-12 добавляет fixed numeric, f64 и Angle captures/results
через общий scalar ABI. Проверки числового участка описаны
в [журнале восстановления](CODEGEN_NUMERIC_RESTORE_RU.md).

Task method entries, borrowed entry parameters и embedded пока gated.

Следующий checkpoint подключает Time и ByteSize captures/results, а также
Duration arithmetic в timeout expressions. [Units slice](CODEGEN_UNITS_RESTORE_RU.md).

Checkpoint 2026-10-12: Symbol/FileMode, поддержанные List и record-with-List
captures/results подключены; Lists имеют самостоятельный heap backing.
Text slots могут безопасно удерживаться atomic references, не shared mutation.
Channel capabilities любых поддержанных payload types используют прежние leases.
[Точный scope и cost](CODEGEN_CONCURRENCY_PAYLOADS_RU.md).
