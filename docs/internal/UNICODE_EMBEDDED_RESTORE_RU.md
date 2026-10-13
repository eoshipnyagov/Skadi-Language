# Unicode: ESP-IDF source lowering

Checkpoint 2026-10-14. Default backend поддерживает ESP-IDF app_main,
FreeRTOS Task/Channel, GPTimer и GPIO interrupts. Нет перехода на byte-Text
backend: embedded использует тот же Unicode Text/Symbol ABI, что и desktop.

## Подключение платформы

Target выбирает runtime и headers, entry и manifest-настройки stack/priority/
core/allocation. Declared native adapters и serial output остаются доступны.
Существующие target gates сохраняются: host args/input/file/directory I/O,
Canvas/Window и debugger probes не становятся embedded APIs автоматически.
Нелитеральная static channel capacity отклоняется с SC-CG-304; static
Text/Path channels — с SC-CG-303.

Unicode Channel использует reference leases: worker и interrupt capture
удерживают queue storage после move/закрытия owning binding. Последний lease
освобождает непрочитанные payloads и queue. ISR по-прежнему вызывает только
raw try_send для разрешённых non-owning payloads, без Text snapshot allocation.

## Static control storage

На каждое source creation site выделяется статический slot. Его отдельный
portMUX защищает acquire/release, поэтому recursive/concurrent создание не
обнуляет живой объект. Занятый slot даёт существующий fatal allocation code:
SC-RT-301 для Task, SC-RT-311 для Channel.

Task slot освобождается после join и очистки capture/result. Channel slot —
после последнего lease, drain и удаления queue; close не равен destruction.
Queue creation failure возвращает slot, не оставляя его навсегда занятым.
Sequential reuse разрешён; multiple live objects from one site требуют dynamic.

Это bounded **control storage**, не heap-free программа: Text/List snapshots,
Interrupt context и SDK services могут выделять память. Полного embedded
allocator или hard real-time contract это восстановление не добавляет.

ESP-IDF может отложить удаление TCB/stack исполняющегося на другом core Task
до idle cleanup. Поэтому после completion новый runtime дожидается реального
eSuspended состояния worker, затем удаляет Task и разрешает reuse storage.
Это также предотвращает освобождение stack/context во время завершения worker.

## Проверки

- tests/unicode_embedded.rs: target codegen shapes, static control storage,
  source target rejections и четыре конкурирующих пользователя static slot.
- Slot test выполняется при O0/O2; ASan/UBSan и TSan прошли в WSL.
- tests/unicode_task_sources.rs: 18 desktop lifecycle/capture/result native
  tests прошли, включая ASan/UBSan; Channel/host interrupts тоже проверены.
- CLI unicode_default проверяет prepare обоих allocation profiles, manifest
  stack/priority/core и generated ESP-IDF component dependencies.
- Реальный SDK test прошёл с ESP-IDF v5.4.3 и Xtensa esp-14.2.0_20250730:
  dynamic Task(Text)/Channel(Text), split/join и static Task/Channel с Unicode
  capture, Memory.static/child, GPTimer/GPIO, time и math компилируются и
  линкуются в ESP32 firmware binaries.
- Maintained blink и GPIO examples собраны настоящим SDK: первый из generated
  project установленного Windows CLI, второй через default WSL CLI embedded
  build. Native board adapter включён в blink firmware, не заменён заглушкой.

SDK test запускается отдельно после export среды; обычный host test run
помечает его ignored, а не выдаёт отсутствие SDK за успешную SDK-сборку:

```sh
cargo test -p skadi-compiler --test unicode_embedded sdk_compiles -- --ignored --nocapture
```

Static и dynamic profiles проходят SDK compile, но **hardware execution не
проверен**: нет evidence для flash/monitor, реального GPIO delivery и latency.
ASan/TSan host guard tests не заменяют RTOS/HIL tests. Общая restoration goal
требует ещё release integration, architecture cleanup и docs/showcase gates.
