# Время жизни snapshots списка: проверка освобождения

Дата: 2026-10-07. Статус: историческое исследование backend с последующим исправлением KR-042.
Продолжение [аудита стоимости типов](TYPE_COST_AUDIT_RU.md), COST-04.
Runtime/compiler в этом проходе не изменены. Threshold GC не реализован.

Это описание checkpoint до исправления, а не текущих дефектов. KR-042 теперь
закрыт scoped read records в existing temporary frames; оба reproducers активны
и проходят ASan/UBSan. Обновление 2026-10-08: COST-04 heap history закрыта
slot ownership; region reuse остаётся отдельным. См.
[отчёт хранения](LIST_STORAGE_COST_REPORT_RU.md). Ниже сохранено исходное исследование.
Подробности реализации и приёмки: [реестр](behavior-audit.md).

Последующее решение: принят [Text value/borrow контракт](TEXT_V1_CONTRACT_RU.md).
Обычное значение самостоятельно, view/edit явно обращаются к оригиналу;
безопасное immutable storage reuse является внутренней оптимизацией. Backend
механизм общего Text storage не выбран; для KR-042 используется scoped deferred
heap release без eager copies. Threshold GC не принят как направление реализации;
сравнение ниже остаётся историей рассмотренных вариантов.

## Краткий результат

Удерживать всю историю списка до его уничтожения не обязательно по смыслу
value semantics. Однако текущего bookkeeping недостаточно для безопасного
раннего освобождения. Нужно учитывать и живые slots, и call/expression-scoped
обращения к прежнему payload. Сам по себе порог по байтам этого не доказывает.

Найдена также correctness-проблема **KR-042**: замена всего списка уже сейчас
может освободить строку, которую читает активный Text-параметр. Аналогичный
use-after-free подтверждён для изменения standalone heap Text через edit.
Сначала нужен этот lifetime-фундамент, затем оптимизация накопленной истории.

## Что реально владеет строкой

| Сценарий | Текущая реализация | Значение для очистки |
|---|---|---|
| Новый Text/Path binding из элемента списка | Independent snapshot | Binding не требует истории исходного списка |
| Возвращаемый Text/Path из borrowed source | Snapshot перед возвратом | После возврата caller не требует истории source |
| Text/Path pop в самостоятельный binding | Independent snapshot до удаления slot | OOM не должен удалить элемент; успешный результат независим |
| Struct binding/value parameter из списка | Независимые Text/Path fields | Копия не требует истории source |
| `words[i] = words[j]`, same-list push | Два slots могут указывать на один snapshot | Замена одного slot не делает snapshot ненужным |
| `fn inspect(Text observed, ...)`, аргумент `words[i]` | Raw pointer; parameter descriptor не владеет allocation | Source нужен до завершения чтения внутри вызова, включая forwarding |
| Nested call, on error | Внешнее чтение может пережить завершение внутреннего statement/call | Cleanup только внутреннего frame недостаточен |

Text/Path value parameter не равен eager payload-copy. `emit_list_parameter_copies`
создаёт `sk_text_owner(parameter, false)`: длина измеряется, allocation не принимается
во владение. `sk_list_*_get` возвращает raw payload. Это уменьшает расходы обычного
чтения, но требует lifetime-защиты, если тот же owner изменяется параллельно этому
чтению внутри синхронного вызова. Не речь о race между потоками.

## Почему конец присваивания не является общей safe point

```skadi
fn replace(edit Text List words) {
    words[0] = "dog"
}

fn inspect(Text observed, edit Text List words) {
    replace(edit words)
    output(observed) // Должно оставаться "cat".
}

new Text List words = ["cat"]
inspect(words[0], edit words)
```

Сценарий сейчас корректен благодаря retained history. На момент завершения
`words[0] = "dog"` старый snapshot уже не представлен текущими slots, но ещё
нужен `observed` во внешнем вызове. Nested forwarding и caught OOM сохраняют
это требование. Проверка только текущих slots ошибочно объявила бы строку мусором.

`SkTempFrame` сейчас отслеживает owned temporary results, не все borrowed
snapshots. Он не является готовым root set для local mark/sweep. У некоторых
statements вообще нет frame: capacity вычисляется преимущественно по calls.

## Подтверждённый дефект KR-042

```skadi
fn inspect(Text observed, edit Text List words) {
    words = ["dog"]
    output(observed) // Сейчас heap-use-after-free, ожидается "cat".
}

new Text List words = ["cat"]
inspect(words[0], edit words)
```

`sk_list_text_assign` -> `sk_list_text_replace` -> `sk_list_text_free` освобождает
всю старую цепочку. Parameter продолжает читать исходный raw pointer. Второй
подтверждённый вариант: heap Text, `inspect(text, edit text)`, замена `text` внутри
функции. ASan показывает free через `sk_text_assign` -> `sk_text_drop`, затем
read в `sk_output_text`. Это не новый дефект COST-01 lowering: оба пути замены
owner существовали до устранения membership scan и не менялись в том коммите.
Без отдельной проверки старого коммита точная дата появления не установлена.

Оба reproducers сохранены в `tests/known_regressions.rs` как ignored по принятой
политике открытых KR. Их assertions требуют правильного результата, а не UAF.
Они явно запущены под ASan/UBSan и оба упали с heap-use-after-free. Обычный green
test run с ignored reproducers не означает исправления KR-042.

Повторение при настроенном `SKADI_AUDIT_SANITIZERS=address,undefined` и C toolchain:

```text
cargo test -p skadi-compiler --test known_regressions kr042 -- --ignored --nocapture
```

Намеренно ожидается failure до исправления. Poison hooks для этих двух reproducers
не включены: ASan проверяет обычное generated C с sanitizer instrumentation.

Временный безопасный путь: сначала создать независимый binding, затем передать его:

```skadi
new Text saved = words[0]
inspect(saved, edit words)
```

Это подтверждённый workaround, не предлагаемый обязательный UX языка.

## Варианты решения: ещё не утверждены

| Вариант | Необходимое доказательство / цена | Оценка |
|---|---|---|
| Освобождать прежний slot немедленно | Он не разделяется другими slots и активными чтениями | В текущем runtime небезопасно |
| Slots ownership + временные pins | O(1) bookkeeping; защищённый payload живёт до release последнего пользователя | Предпочтительное направление исследования без whole-heap tracing |
| Snapshot аргументов, способных пересечь изменение owner | Compiler должен найти потенциальное пересечение либо копировать консервативно | Возможен bounded fallback; eager copy любого Text argument ухудшит стоимость обычного чтения |
| Threshold mark/sweep внутри списка | Slots + временные pins образуют полный root set | Не устраняет потребность в lifetime tracking; добавляет паузы и обход |

Для ownership/pins нельзя выводить provenance из headers произвольного `const char*`:
это может быть literal, external string или interior pointer. Provenance передаётся
явно там, где compiler/runtime знают источник. Доступ к произвольному Text[i] не
должен автоматически добавлять heap allocation или поиск по всей истории.

Если выбран threshold, измерять нужно bytes и учитывать live payload, а не только
число строк. Marking не должен сравнивать каждый snapshot с каждым slot, иначе
вернётся O(history * length). Нужны прямые node identities или эквивалентный индекс.
Порог, root tracking и safe point пока не согласованы: конкретные числа не контракт.

## Отдельное ограничение Memory

`sk_alloc_bytes_in(region, ...)` увеличивает offset текущего chunk.
`sk_free_text` для region-owned allocation не освобождает block и не уменьшает
offset; clear сбрасывает регион целиком. Поэтому heap snapshot reclamation не
решает расход fixed-region capacity. Перемещать live строки при compact без
доказательства отсутствия raw aliases тоже нельзя.

Регионный вариант нужно проектировать отдельно: например, безопасное повторное
использование свободных blocks внутри списка без перемещения live payload.
Это возможное направление, не реализация и не обещание отсутствия fragmentation.
Нельзя ради списка незаметно заменить bump-контракт всех регионов общим allocator.

## Приёмка следующего изменения

- KR-042 исправлен и оба reproducers активны.
- Shared snapshots сохраняются при set/pop и освобождаются после последнего slot/pin.
- Nested forwarding, owner replacement, return и error unwinding сохраняют lifetime.
- В большом repeated replacement heap usage ограничен live payload + активными pins
  и bounded metadata, не всей историей изменений.
- Same-list reuse не копирует строку, неизвестный/foreign source остаётся независимым.
- OOM atomicity и линейные budgets COST-01 сохранены; никаких history scans на get/set.
- Region behavior и ограничения явно проверены отдельно, не выданы за heap reclamation.

Полный language suite в этом исследовании не запускался. Новые позитивные
contracts: original/formatted source, O0/O2, cleanup observer; WSL ASan/UBSan
с leak detection. Подробности результатов добавляются в основной audit registry.

Результат: **7 passed** на Windows и **7 passed** в WSL под ASan/UBSan.
Отдельно **2 expected failing reproducers** KR-042 явно проверены под ASan.
Clippy -D warnings, owned rustfmt, diff check и sanitizer-script syntax check
пройдены. Новое изменение lifetime/allocator по этим результатам не внедрялось.
