# Codegen: безопасные concurrency payloads

Checkpoint 2026-10-12. Пользователь подтвердил List Task boundaries через
самостоятельный heap backing. Этот же snapshot contract применён к Channel
List и structs с List: новое mutable sharing API не вводится.

## Реализация

TaskValue поддерживает Text/Path/POD List, Symbol/FileMode и record-with-List.
POD List element descriptors отделены от Task payload identity: recursive enum
layout не создаётся, индекс приватного checked type registry не выходит в C ABI.
Capture копирует данные в heap до native launch; worker передаёт owning List
в уже существующий function ABI и обнуляет envelope slot. Function cleanup
и context release не освобождают один backing дважды. Worker errors остаются
fatal SC-RT-307 после join, не превращаются в ложный timeout.

Typed Channel adapters расположены в unicode_lowering/channels.rs и
unicode_payload_channels.rs. Constructor общий с Channel(Text); buffer размер
и drop callback типизированы. Raw queue, mutex/conditions, close, cancellation
wake callbacks и lifetime leases не дублируются и не меняют алгоритм.
Helpers emit только для используемых payload types после record declarations.

Managed send сначала создаёт heap snapshot, потом вычисляет timeout — поздние
argument effects не меняют уже захваченное значение. Publication передаёт
ownership queue, failed publication освобождает его. Try_send preflight не
клонирует full/closed/contended payload; copy-OOM даёт false, а не fatal failure.
Receive извлекает owning payload, затем transactional take/copy в destination;
при OOM incoming освобождается, queue message считается consumed.

Unicode semantic mode разрешает value-safe List и recursively safe struct fields;
legacy reference mode сохраняет прежний запрет, чтобы не открыть unsafe mutable
alias в старом ABI. Resource/region/borrow restrictions не ослаблены. Immutable
Text slots уже используют atomic references при Task/Channel runtime; mutable
List arrays всегда самостоятельны. Никакого GC или deferred queue payload history.

## Проверки

16 targeted tests: scalar inventory/full-width values, Symbol/FileMode/Path/
geometry, struct/List channels, Task List capture/result, five workers + caller
mutation, record-with-List Task, partial capture/OOM cleanup, timeout/stop,
owner scope exit/leases, rejected publication, late argument mutation и
receive into Memory. Heap counters atomic; frames/readers/placement проверяются
после завершения. Cost checks: scalar messages без payload allocations;
List capture ровно одна copy на 0/1/64/1024 элементах, без второй входной копии.
Fresh owned temporary arguments передают backing вместо лишней копии; живые
caller bindings не потребляются. Heap-vs-region copy/take выбирает прежний adapter.

Windows O0/O2 и WSL GCC12 ASan/UBSan с leak detection зелёные; five-worker
Text List mutation также прошла TSan. Соседние Text Channel/Task tests сохранены.
[CLI-пример](../../examples/unicode-concurrency-payloads/README.md) проходит
project check/build/run и quick-run. Full language suite и HTML build не запускались.

Сквозная проверка также исправила parser expression boundary: присваивание и
Task/Channel declaration используют уже существующий return scanner вложенных
скобок. Три parser regressions закрепляют struct assignment, inline Task argument
и coded malformed literal. Color/Rect equality lowering сравнивает компоненты,
не генерирует недопустимый C struct == и не использует padding-sensitive memcmp.

## Осталось

Char и часть input/enum payloads, Symbol/Char/Color/Rect/record/nested Lists,
task method entries, borrowed Task entry params, C ABI/embedded/debugger,
child/static Memory, оставшиеся Text APIs. Interprocedural Memory.clear KR-048
остаётся отдельным вопросом. Это checkpoint восстановления, не заявление
о завершении всей миграции.

Итог: 16 payload tests Windows O0/O2 и WSL ASan/UBSan, 33 соседних Channel/
Task tests, 9 lib tests и 74 numeric/POD/record/recovery/unit tests зелёные.
Parser/semantic baseline: 33 smoke, 11 negative, 74 semantic и 3 новых boundary
tests прошли. Новый пример проверен Windows/Linux CLI, 11 default CLI gates
зелёные; five-worker case прошёл TSan. Clippy -D warnings, docs consistency
и Unicode doc-link checks чистые. Установленный CLI пересобран; format --check
примера чистый. Полный language suite не запускался.
