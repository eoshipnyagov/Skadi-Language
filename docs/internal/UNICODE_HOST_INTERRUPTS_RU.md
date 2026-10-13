# Unicode: host interrupts

Checkpoint 2026-10-13. Периодический host Interrupt и on interrupt handler
подключены к default Unicode source lowering. Это Windows/POSIX simulation,
не hardware IRQ и не hard real-time guarantee.

## Source и bridge

```skadi
Channel(Int) ticks = channel(4)
Interrupt timer = interrupts.periodic(5ms)
on interrupt timer { ticks.try_send(1) }
new Int value = ticks.receive()
ticks.close()
output(value)
```

Handler использует ISR-safe raw try_send для fixed non-owning payload; обычные
managed message snapshots не вызываются. Сохраняются существующие ограничения
frontend: finite branching и try_send, без allocation, blocking, I/O, resource
management, ordinary function calls или dynamic payloads.

Handler definitions/context generation отделены в unicode_lowering/interrupts.rs.
No temp frames или debugger probes в interrupt context. Source map может содержать
handler statements, но stops внутри ISR этим не обещаются. Registration остаётся
project top-level; повторный bind сообщает существующий SC-RT-320, а не незаметно
заменяет старый handler.

## Lifetime и остановка

Capture удерживает lease Channel до прекращения handler. Закрытый owning Channel
можно передать/уничтожить; handler видит closed queue, но не freed pointer.
Interrupt destroy сначала останавливает и joins timer, затем release callback
освобождает capture leases/context. Shared runtime поддерживает optional release
callback; legacy contexts по-прежнему освобождаются обычным free.

Host sleep теперь interruptible: Windows stop event и POSIX condition variable
просыпаются при destroy. Часовой и максимальный i64 период не задерживают shutdown
на полный период. Большие значения разбиваются на редкие bounded waits, не на
частый polling; округление Windows не переполняет signed i64. Resource handle
и synchronization objects освобождаются после join.

## Evidence и остаток цели

`tests/unicode_interrupts.rs`: native O0/O2/formatted source, ticks, handler shape
без heap/temp/debug helpers, closed/moved Channel owner с retained capture,
длинный period и i64 boundary, duplicate registration error и frontend negatives.
ASan/UBSan проверяют lifetime/shutdown; TSan — producer после owner move/close.
Reference embedded/runtime tests сохранены, fingerprints updated для intentional
lease/cancellable-wait изменений, не для обхода failing native test.

Official CLI quick-run host interrupt выполняется default backend. На этом
checkpoint ESP-IDF source path ещё требовал восстановления; последующее
[ESP-IDF восстановление и SDK evidence](UNICODE_EMBEDDED_RESTORE_RU.md) описаны
отдельно. Host simulation и SDK compile не доказывают работу ESP32 hardware
или завершение общей цели.
