# Unicode Text List: стоимость и immutable storage reuse

Дата: 2026-10-10. Внутренний runtime checkpoint; public Text lowering еще байтовый.

## Исходное наблюдение

На checkpoint `8874280` новый carrier сохранял metadata, но копия List создавала
новый UTF-8 payload и checkpoint table для каждого элемента. Это лишняя работа
для неизменяемых данных, если оба списка используют один allocator.

Уточнение предыдущих заметок: действующий byte-string backend тоже копирует
payloads при обычном `sk_list_text_copy`. Его storage reuse используется в
отдельных known-slot push/set, а не автоматически во всех копиях списка.
Поэтому утверждение «новый List copy теряет существующий sharing обычной копии»
было бы неточным. Ниже сравниваются реальные helpers, а не предполагаемая модель.

## Реализованная модель

- Heap List slot владеет одной ссылкой на immutable payload; копия List получает
  отдельный mutable массив слотов и удерживает существующие payloads.
- Header, Unicode metadata, sparse checkpoints и bytes остаются одним выделением.
  Перед carrier block находится счетчик owning references, не отдельная heap node.
- Замена слота сначала приобретает новый owner, затем отпускает старый.
  Payload никогда не редактируется in place; изменение одного списка не меняет копию.
- Временный slot reader удерживает свою ссылку до выхода из compiler temp frame.
  Pop может передать owning reference в Text binding без копирования данных.
- Обычная самостоятельная Text clone по-прежнему копирует payload. Sharing
  ограничен внутренним slot storage; tracing GC, public borrow views и mutable
  string editor не добавлены.
- Нулевой/retired refcount не возрождается, переполнение refcount не допускается.
  Если reuse невозможен, создается новая копия. Это важно и при legacy raw guard,
  который уже отложил освобождение старого allocation.
- При task/interrupt runtime heap-счетчик атомарный. Для threadless программы
  используется обычный size_t, без требования atomic runtime для простого embedded.
- В одном Memory region immutable payload можно повторно использовать без
  refcount: его срок жизни определен самим регионом. Между регионами либо
  region/heap сохраняется самостоятельная копия.
- Region cleanup не читает backing после clear/destroy. Heap payload освобождается
  при уходе последнего owner/reader; в регионе отдельный drop не возвращает bump space.

Оптимизация не меняет логические value semantics и не вводит пользовательские
references. Для compiler integration необходимы новые argument guards: нельзя
произвольно копировать owning C handle или читать payload без нужного lifetime.
Allocator в slot-backed block описывает owner/release callback, а не фабрику
новых значений; rebinding выполняется через binding helpers с allocator назначения.

## Замеры

Отчет: `tests/unicode_list_cost_report.rs`, opt-in ignored test, native C `-O2`.
Baseline берет Memory/carrier helpers из `8874280` через `git show`.
Legacy helpers не менялись между этими замерами. Dataset: 32/1024 элементов,
16/4096 UTF-8 байтов на элемент, повторяющийся двухбайтовый scalar value.
Измеряются только clone/free циклы, без первоначальной сборки исходного списка.

Windows x86-64: MinGW GCC 15.2.0. Linux/WSL x86-64: GCC 12.

| Сценарий нового carrier | До | После |
| --- | --- | --- |
| 64 копии 1024 элементов по 16 байт: allocation requests | 65600 | 64 |
| Тот же сценарий: requested bytes | 8457216 | 527360 |
| 8 копий 1024 элементов по 4096 байт: allocation requests | 8200 | 8 |
| Тот же сценарий: requested bytes | 36512128 | 65920 |
| Тот же сценарий: bytes в instrumented memcpy | 35594240 | 0 |

Копия теперь выделяет только новый массив слотов: O(числа элементов), без
копирования UTF-8 bytes/checkpoints и без повторной валидации. Это не O(1):
остаются обход слотов, записи указателей, retain/release и при concurrency atomics.

Каждый первоначальный heap slot имеет дополнительный native size_t counter
с выравниванием; на этих x86-64 сборках это 8 байт перед block. Этот расход
не следует скрывать под результатами clone-only benchmark.

Raw CSV в `benchmarks/`:

- `text-unicode-list-copy-before.csv`, `text-unicode-list-copy-after.csv` — Windows;
- `text-unicode-list-copy-before-linux.csv`, `text-unicode-list-copy-after-linux.csv` — Linux/WSL.

`allocation_requests` учитывает вызовы malloc/realloc, `requested_bytes` — сумму
запрошенных размеров, не peak RSS. `memcpy_bytes` учитывает именованные memcpy
в emitted C; не измеряет все CPU memory traffic, записи указателей, allocator
internals или неявные fixed-size struct copies. CPU timings инструментированы,
одиночные и не являются regression thresholds. Windows clock дает округление
до миллисекунды: `0.000` не означает нулевую стоимость операции.

Воспроизведение в PowerShell из корня репозитория:

```powershell
$env:SKADI_UNICODE_COST_BASELINE = '8874280'
$env:SKADI_UNICODE_COST_REPORT = 'benchmarks/text-unicode-list-copy-before.csv'
cargo test -p skadi-compiler --test unicode_list_cost_report -- --ignored --nocapture
Remove-Item Env:SKADI_UNICODE_COST_BASELINE
$env:SKADI_UNICODE_COST_REPORT = 'benchmarks/text-unicode-list-copy-after.csv'
cargo test -p skadi-compiler --test unicode_list_cost_report -- --ignored --nocapture
Remove-Item Env:SKADI_UNICODE_COST_REPORT
```

## Проверки и границы

`tests/unicode_text_memory.rs` проверяет sharing и независимость массива слотов,
задержанного читателя, неудачный reserve после retain, частичную cross-region
копию, pop/reinsert/rebinding, saturation/retirement, Memory.clear и NUL.
Проверен исходный sorting case `cat, dog, a, ox`: результат `a, ox, cat, dog`,
без payload allocations в sorting loop; untouched copy сохраняет исходный порядок.
Пять настоящих tasks одновременно копируют и изменяют собственные списки.

Windows native O0/O2, Linux ASan/UBSan с leak detection и отдельный Linux TSan
для concurrent sharing прошли. Остаток managed heap allocations проверяется
на ноль. Это доказательства для внутреннего runtime, не для еще не перенесенного
Skadi AST lowering. Source-level migration, I/O/API rollout и whole-program
release gates остаются следующими этапами.
