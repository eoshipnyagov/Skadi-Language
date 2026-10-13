# Unicode: source maps и debugger probes

Checkpoint 2026-10-13. Default Unicode lowering возвращает CodegenOutput с
source map, а debug_probes включает существующий socket/terminal debug runtime.
SC-CG-303 больше не используется как отказ от desktop debug; target gates
сохраняются отдельно.

## Карта и execution path

Каждый исполняемый operator получает стабильный SK-STMT@line:col#collision ID.
Begin/end markers связывают его с actual final generated C, включая Prelude,
carriers, wrappers и args main. Карта строится одним проходом по C lines, не
повторным сканированием всего output на каждый operator. Source maps присутствуют
также в обычной build без debugger overhead.

CLI применяет origin map import graph и вставляет location table в debug runtime.
Breakpoints импортированного модуля относятся к исходному файлу, не к номеру
строки объединённого текста. Native external fn не получает fake Skadi body или
выдуманного breakpoint внутри C adapter.

Debug frame enter/leave включён в общий scope cleanup: return, failure propagation
и ordinary fallthrough не оставляют frame активным. Task entries используют тот
же source function path, frames TLS; stop protocol сериализован mutex. Step после
stop относится к выбранному thread, а не первому случайному worker с probe.
Это не stop-the-world или полноценный native C debugger.

## Locals и стоимость

Scalar/units/nominal values, function parameters и текущие bindings записываются
как bounded snapshots, не retained pointers. U64 не сужается до signed i64.
Text preview читает metadata и не более фиксированного buffer budget, сохраняет
UTF-8 boundaries и отображает NUL/controls через escapes. Path preview сохраняет
opaque bytes через ASCII hex escapes, не объявляет их Unicode Text.

Выход из scope удаляет local и его field-path previews. Assignment обновляет
cached representation; Lists показывают length без обхода backing, structs и
opaque resources пока имеют summary вместо глубокой инспекции. Нет allocation
на debug preview или переиспользования byte-Text strlen renderer для Text.

Это debugger snapshots, не live memory watches: изменение через чужой alias или
clear не обещает автоматической переоценки всех cached values. Debugger не читает
старые pointers после освобождения региона. Глубокая структурная инспекция и
полный lifetime-aware presentation остаются tooling enhancements, не новой
семантикой языка.

## Ограничения и evidence

Пределы текущего protocol/runtime: 64 frames, 64 locals/frame, bounded name/value
buffers. При превышении frame limit deeper probes/locals пропускаются; overflow
depth учитывается отдельно, поэтому unwinding не снимает caller frame ошибочно.
Основные step/continue/quit и breakpoint forms не изменены.

`tests/unicode_debug_lowering.rs` проверяет exact map ranges/unique IDs, runtime
отсутствие probes в ordinary code, настоящую TCP остановку с Unicode/NUL/u64,
expired local removal, recursion 100 и allocator/frame cleanup. Native O0/host
execution дополняется ASan/UBSan; TCP step с конкурирующим worker проверен
отдельно с TSan, выбранный thread сохраняется. Concurrency smoke проходит через CLI.

CLI `smoke` cases выполняют breakpoint/step, imported file resolution и пять
workers с отдельными locals. Source debug transport tests и actions больше не
опираются на пустой Unicode map. Tests не отключены и не направлены в legacy
backend. Final embedded/interrupt source restoration и release-wide suite
по-прежнему незавершены.
