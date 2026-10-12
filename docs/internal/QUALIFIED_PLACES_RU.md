# Qualified places: поля, индекс и borrow

Checkpoint 2026-10-12. Default Unicode backend поддерживает сквозной путь
к полю без создания alias-переменной и без копирования владельца.

```skadi
struct Data { u8 List bytes Text text }
fn change(edit u8 List bytes) { bytes[0] = 65 }
new Data data = {bytes = text_bytes("ABC"), text = "old"}
data.bytes[0] = 66
change(edit data.bytes)
data.text = text_from_utf8(data.bytes) on error { return 1 }
```

Подключены `record.items[i] = value`, `view/edit record.field`, checked assignment
в поле, nested field paths, field push/pop, numeric `++/--`/compound assignment
и methods nested receivers. Индекс и RHS вычисляются по одному разу; если
поздний RHS заменил storage, запись использует актуальное поле, не старый pointer.

## Статические проверки

Конечный тип разрешается после сбора объявлений struct, включая forward types.
Поле не остаётся Unknown лишь потому, что его тип объявлен позднее.
Hidden проверяется на каждом компоненте пути; `my` не открывает hidden child
другого типа. Readonly/view/constant и use-after-clear проверяются по владельцу.
Readonly method effects учитывают qualified `my` paths и реальные child types.

Checked field assignment сохраняет allocator назначения и прежнее значение
при failure. Очистка в продолжающемся recovery объединяется с текущим состоянием.
Целое cleared binding можно переинициализировать; запись в поле invalidated
региональной структуры не делает весь старый объект валидным.

Borrow, provenance и clear-effect summaries сохраняют связь с root owner.
Native path состоит из прямых field accesses, а не из нового storage/GC слоя.
Backend-reserved identifiers экранируются по компонентам, включая nested fields.
`move` полей, ссылки на элементы relocatable List и checked indexed assignment
не добавляются этим checkpoint: owning resources по-прежнему нельзя прятать
в copyable struct, а indexed write сохраняет обычную RHS grammar.

## Evidence

`tests/qualified_places.rs` проверяет source/formatted source при O0/O2:
index/borrow/checked commit, nested methods/paths, readonly/hidden/clear,
single evaluation и replacement storage, coded bounds, no List copy при view,
reserved identifiers и allocator preservation. Проверяются соседние parser,
semantic, method/provenance/recovery/POD/byte suites; ASan/UBSan дополняет native.

Полная цель восстановления остаётся активной:
[реестр приёмки](RESTORATION_INTEGRATION_STATUS_RU.md).

Итог: 13 targeted native tests Windows O0/O2 и WSL GCC12 ASan/UBSan
с leak detection, 14 default CLI gates, parser baseline (45 tests) зелёные.
Соседние semantic/method/provenance/Memory clear/recovery/POD/byte suites
сохранены и проходят выбранными наборами. Clippy -D warnings и docs/link
checks чистые. Общий compiler/CLI release gate ещё не запущен.
