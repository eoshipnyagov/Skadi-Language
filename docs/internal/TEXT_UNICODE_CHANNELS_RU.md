# Unicode Text: source Channel(Text)

Дата: 2026-10-11. Development checkpoint через `transpile_unicode_carrier_slice`.
Это исторический Text-only checkpoint. CLI уже использует Unicode backend;
scalar Text API и Task подключены следующими этапами.

## Зачем каналу отдельный перенос Text

Обычный value parameter может читать guarded snapshot до окончания вызова.
Сообщение живет дольше отправителя: он уже может заменить свою переменную,
а получатель еще не прочитал очередь. Поэтому успешная публикация передает
очереди независимый owning heap snapshot с metadata/index/UTF-8 bytes.
Это не копия указателя в регион отправителя и не новое правило shared mutation.

Native payload helper был проверен раньше. Этот этап подключает к нему исходные
Skadi программы, используя существующий desktop synchronization runtime:
Windows critical sections/condition variables или POSIX mutexes/condition variables.
Вторая реализация очереди или новый синтаксис не добавлены.

## Поддержанная поверхность

| Форма | Правило |
| --- | --- |
| `Channel(Text) messages = channel(capacity)` | Единственный owner, положительная Int capacity, независимый heap container |
| `messages.send(text)` | Blocking publication; existing optional on error для recovery |
| `messages.try_send(text)` | Bool; full/closed/contended preflight отказывает без snapshot allocation |
| `messages.send_for(text, duration) on error { ... }` | Bounded wait, Duration; timed_out внутри handler |
| `messages.receive()` | Owning Text; existing optional on error |
| `messages.receive_for(duration) on error { ... }` | Bounded receive с сохранением старого target при ошибке |
| `messages.close()` | Только owner, Bool changed; очередь остается доступной для draining |
| `Channel(Text)` parameter | Shared scoped capability, callee не уничтожает очередь |
| `view/edit Channel(Text)` | Explicit borrowed handle; frontend сохраняет прежние restrictions |
| `move Channel(Text)` / `move messages` / `return move messages` | Передача единственного owner, не дублирование очереди |

```skadi
Channel(Text) messages = channel(2)
new Text text = concat("Я", "\0中")
messages.send(text)
text = "changed"
messages.close()
new Text received = ""
received = messages.receive() on error { return 1 }
output(received)
received = messages.receive_for(0ns) on error {
    output(timed_out) // false: очередь закрыта, это не timeout
}
```

Первый результат сохраняет UTF-8 и NUL, независимо от нового text. После close
ранее принятые сообщения дочитываются; затем receive сообщает closed.
Close не уничтожает unread payloads немедленно: окончательная scope cleanup
освобождает оставшуюся очередь и каждое непрочитанное сообщение.

## Публикация, получение и ошибки

Send копирует immutable payload перед publication. При closed/cancelled/timeout
или проигранной гонке публикации подготовленная копия освобождается. Try_send
повторно проверяет состояние под lock; его предварительная проверка не обещает
успешной отправки. Успех означает передачу ownership очереди.

Receive сначала извлекает owning heap payload. Heap result принимает его без
дополнительной payload allocation; regional result копирует в свой allocator.
Copy failure сохраняет прежний Text назначения, но **сообщение уже извлечено**:
его snapshot освобождается, в очередь он не возвращается. Не обещается retry
того же сообщения или транзакция queue pop вместе с destination adoption.

Allocation failure идет по Memory recovery path. Другие recoverable channel
statuses различаются как channel failures, а не I/O/encoding failures. Таймаут
хранится в scoped handler state: nested handler и early return восстанавливают
parent state, успешный обычный вызов не стирает timed_out текущего handler.

Конструктор по прежнему source contract не получил on error. Private checked
construction позволяет unwind уже существующих владельцев перед fatal diagnostic;
частично созданный buffer/lock очищается. Codes 311/312/313 и unhandled operation
314 остаются в channel runtime namespace. Внутренние function errors передаются
через общий bool/out/failure ABI, не через возврат пустого успешного Text.

Frontend ограничения намеренно не расширены: owning alias/reassignment/ignored
result, операции после move и close borrowed handle запрещены. Консервативный
запрет отправки region-owned значения остается, даже если native helper способен
сделать heap snapshot. Для нового API не обходятся ownership/provenance checks.

## Стоимость

Snapshot копирует metadata/checkpoints/bytes за O(n), без strlen и повторной
UTF-8 validation. Обычно это одна payload allocation; empty Text обходится без нее.
Queue slot хранит небольшой owning handle, container/buffer выделяются отдельно.
Heap receive переносит owner за O(1), cross-region receive копирует за O(n).
Len читает сохраненную metadata, пока byte length в development slice.

Blocking/timed send может подготовить snapshot и затем проиграть publication.
Fast reject без allocation гарантируется для try_send preflight, а не для всех
видов send. Его race после preflight освобождает уже подготовленные bytes.
Atomic slot references включены для shared-thread runtime; сообщения сохраняют
независимые snapshots, не изменяемый общий Text.

## Проверки и ограничения

`tests/unicode_channel_sources.rs`: 15 tests Windows GCC O0/O2 и Linux GCC
O0/O2 ASan/UBSan/leak detection. Четырнадцать source/gate checks и один native
real-task cancellation probe поверх generated Unicode channel runtime:

- UTF-8/NUL/empty snapshots, order, rebinding, close/drain/unread cleanup.
- Timeout/closed distinction, nested handlers, success inside handler и early return.
- Borrowed parameters, explicit view/edit, move parameters/results и struct method calls.
- Regional result/copy после clear и consumed-message allocation failure.
- Send/try_send OOM, lost publication race, partial constructor allocation failure.
- Unhandled operation unwind с queued values и native channel counters.
- 1000 fast rejects без дополнительных payload allocations, no strlen.
- Formatter roundtrip, lifecycle/type diagnostics, default backend identity и explicit gates.
- Настоящая blocked-send cancellation: snapshot освобожден, прежнее сообщение не потеряно.

Exit guards проверяют managed allocations, channel owners, frames/readers, active
placement, failure и timeout state. Также green 18 native Unicode Memory checks
(включая пять настоящих tasks), прежние 109 Windows source cases, 24 Task frontend,
46 codegen smoke и четыре legacy channel reject/cost tests. Clippy без warnings.
В legacy race test исправлен адресный injection seam: ранее замена затрагивала
Unicode helper с другим ABI. Runtime ради этого не менялся.

Полный language/CLI suite не запускался. Desktop-only gate сохранен. Source
Task/run/wait/stop/stopping перенесены последующим [checkpoint](TEXT_UNICODE_TASKS_RU.md).
Typed scalar/List/struct payloads подключены последующим
[checkpoint](CODEGEN_CONCURRENCY_PAYLOADS_RU.md). Unicode channel держит counted
lease до task join; scope exit owner закрывает очередь, не освобождая live borrowed storage.
