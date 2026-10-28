# Unicode: child и static Memory

Checkpoint 2026-10-13. Source lowering dynamic/child/static размещён в отдельном
`unicode_lowering/memory.rs` и использует существующий shared runtime. Нового
allocator, GC, неявного drop или расширения borrow-модели не вводится.

## Подключённые формы

```skadi
Memory parent_memory = memory.static(8kb)
new Text saved = "old"
place in parent_memory {
    Memory child_memory = memory.child(4kb) on error { return 1 }
    place in child_memory {
        saved = concat("Я", "🙂")
    } on error { return 2 }
    child_memory.reset()
}
parent_memory.reset()
output(saved)
```

Dynamic capacity и child capacity вычисляются один раз как ByteSize. Child
резервирует fixed-capacity участок активного parent; grow для него запрещён.
Parent с allow grow может выделить новый chunk, не перемещая предыдущие buffers
и не инвалидируя живой child. Static принимает положительный compile-time literal
и остаётся недоступным внутри функций.

Static buffer emit как выровненный static union со SkMemoryAlignment. Он
подходит для shared allocation headers и элементов контейнеров, включая типы,
чьи требования к alignment выше char. Объект region metadata остаётся обычным
scope-local владельцем; его destroy не освобождает static или parent buffer.

## Очистка и ошибки

Child `reset()` сбрасывает внутренние размещения, не возвращая резерв parent.
Destroy child также не перематывает parent offset. Для повторного выделения
резервов используется explicit `parent.reset()` после выхода из placements. Размер
Memory означает полный buffer budget: allocation headers и alignment потребляют
часть вместимости; два child по 4kb не гарантированно помещаются в parent 8kb.

Creation on error и placement on error используют существующий structured failure
и cleanup flow. Неудачное резервирование child сохраняет ранее размещённые данные;
продолжающийся обработчик снимает failure активного parent. Ошибка не является
rollback ранее выполненных внешних эффектов или использованного arena space.
Уточнение текущего ядра: экспериментальный `allow drop` удалён из языка;
автоматического удаления живых данных или сбора мусора в регионе нет.

Return, break и continue восстанавливают предыдущий активный allocator и
уничтожают только metadata child. Существующие use-after-clear, active-parent
clear и local region escape проверки остаются в frontend. Региональный value
нельзя напрямую послать в Channel или захватить в Task: сначала создайте
самостоятельную heap-копию через binding вне placement, затем передавайте её.
Разрешение safe List snapshots не отменяет эту границу.

## Стоимость

Инициализация static не выделяет heap buffer. Child без роста parent резервирует
участок bump allocation; dynamic/growing parent может выделить heap chunk.
Обычные Unicode Text/List операции используют выбранный allocator; immutable
guards и len не превращают static placement в heap-only путь. Явная копия во
внешний heap-owner и Task/Channel snapshot, напротив, могут аллоцировать heap:
это самостоятельные значения с другим lifetime, а не скрытая утечка региона.

## Evidence

`tests/unicode_memory_regions.rs`: native O0/O2 и formatted source, Unicode/NUL,
Text/compound Lists, explicit heap snapshots, nested children, вычисление capacity
один раз, grow parent, creation/placement failure и reuse, return/loop cleanup,
Task/Channel после явного копирования и negatives для запрещённых вариантов.

Cost test принудительно завершает программу при dynamic buffer allocation,
grow или heap fallback в static/child-only программе: concat/split/join и nested
List operations выполняются без них. ASan/UBSan проверяют placement/cleanup;
целевая TSan-проверка покрывает concurrency snapshots. Соседние Memory clear,
frontend, qualified-place и Unicode source suites сохраняются.

При сверке обновлены старые тесты migration gates для уже восстановленных
POD/Symbol/Char/container methods/static форм: они проверяют поддержку нового
backend, а не продолжают требовать отказ. Legacy Rust reference ABI остаётся
явно отдельным, без автоматического fallback в CLI.

Official CLI пример:

```sh
skadi quick-run examples/unicode-memory-regions/main.skd
```

Desktop compile/run не является evidence hardware execution для embedded.
Cross-target и interrupt source restoration остаются частью общей цели.
