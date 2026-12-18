# Memory.reset: эффекты вызовов и время жизни

Checkpoint 2026-10-12. KR-048 закрыт в Rust frontend для Unicode и legacy
reference. Runtime региона и пользовательский синтаксис не меняются.

Примечание: пользовательский вызов был переименован из `Memory.clear()` в
`Memory.reset()` (обычный `clear()` остался вызовом метода по типу). Здесь
`clear` в идентификаторах кода (`cleared_memory_params`, `clear_generation`) —
внутренние имена, а не пользовательский API.

## Контракт

- Очистка через функцию или метод инвалидирует прежние значения вызывающего
  кода так же, как прямой `region.reset()`.
- Нельзя очищать активный регион, его родителя или внешний активный регион
  из вложенного `place in`; запрет действует и через цепочку вызовов.
- Условная очистка считается возможной: анализ не доказывает значения условий.
- Очистка в продолжающемся `on error` учитывается при объединении путей.
  Завершающий обработчик не инвалидирует значения на успешном пути.
- Нельзя удерживать региональный аргумент/операнд, включая временный результат
  фабрики, пока другой аргумент/операнд или сама функция очищает его память.
  Сначала создайте самостоятельную копию вне региона.
- Если функция может очистить Memory-параметр, тот же регион или зависимый
  дочерний регион нельзя прятать за другим Memory-параметром этого вызова.
  Это консервативное ограничение; используйте разные регионы.
- Повторяющийся цикл не должен читать внешнее региональное значение и очищать
  его память. Создавайте результат внутри каждой итерации или копируйте вне
  региона. Однократный путь с выходом до повторения разрешён.

Регион можно очищать и использовать снова. Новый результат валиден; прежние
значения не оживают. Очистка независимого локального региона не инвалидирует
caller values; неиспользованный Memory-параметр сам по себе не означает clear.

```skadi
fn load(Memory arena) returns Text {
    place in arena {
        new Text value = concat("old", "value")
        return value
    }
}
fn reset(Memory arena) { arena.reset() }

Memory arena = memory(1kb, allow grow)
new Text regional = load(arena)
new Text saved = regional // independent heap value outside placement
reset(arena)
output(saved)
// output(regional) would report SC-SEM-061
new Text fresh = load(arena)
output(fresh)
```

## Реализация

`FunctionSig.cleared_memory_params` содержит индексы очищаемых параметров.
Fixed-point проход `semantic_analysis/regions.rs` выводит эффекты прямых,
транзитивных, рекурсивных вызовов, методов и обработчиков независимо от порядка
определений и наличия управляемого возвращаемого типа.

`semantic_analysis/memory_effects.rs` проверяет активные размещения,
удерживаемые результаты выражений и зависимости вызывающей стороны.
Прямая очистка использует те же helpers. Состояние сохраняется при выходе
из блока, placement и продолжающегося recovery.

`MemoryBinding.clear_generation` существует только в анализаторе: он замечает
очистку внутри цикла даже после повторного использования региона. В C нет новых
epoch checks, GC, обходов данных или стоимости на каждое обращение. Hidden clear
использует существующий `SC-SEM-061`; прямая очистка активного placement
сохраняет `SC-SEM-060`.

Это ограниченный статический анализ эффектов, не общий lifetime calculus.
Условия, несколько аргументов и циклы проверяются консервативно.
`memory.child/static` остаются gated на Unicode source backend; правила
родительской очистки проверяются также в legacy semantic reference.

## Проверки

Активная suite `tests/memory_clear_effects.rs`: оба исходных repro, forwarding,
recursion, методы, conditional clear, Text/Path/List/record results, view,
временные factory results, индексы, nested placement, aliased capabilities,
recovery, повторение циклов, heap snapshots и легальное clear/reuse.

Негативные случаи проверяют оба frontend маршрута и исходный/форматированный
код. Положительные программы компилируются Unicode backend при O0/O2
с проверкой вывода и heap cleanup. Unsafe outputs не закрепляются как expected.
Полный language release gate остаётся отдельным этапом.

Приёмка: 24 новых tests Windows O0/O2; 68 selected tests WSL/GCC12
ASan/UBSan с leak detection (новая suite, factory provenance, containers,
recovery). Соседние 92 Memory/container/recovery tests и 118 parser/semantic
baseline tests Windows зелёные. Два исходных ignored audit repro явно запущены
и теперь отклоняются до codegen. Clippy `-D warnings`, docs consistency и
Unicode doc links чистые. Установленный CLI пересобран; оба repro отклоняются
с `SC-SEM-061`, concurrency payload showcase запускается штатно.

CLI unit pass: 106/107. `debug_session` integration seam всё ещё получает
`SC-CG-303`, потому что Unicode backend пока запрещает debug probes; это
отдельный незакрытый migration gate, не исправление обходом или отключением
теста. Full language suite, HTML build и аппаратный embedded smoke не запускались.
