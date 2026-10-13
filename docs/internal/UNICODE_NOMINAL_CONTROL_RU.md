# Unicode: nominal types и when/is

Checkpoint 2026-10-13. Default Unicode backend поддерживает обычные label/tag,
не только специальный ErrorCode, и source lowering для when/is.

## Типы и значения

Label и tag сохраняют самостоятельную identity в параметрах, результатах,
полях/методах struct, List и nested List, Task captures/results и Channel messages.
Одинаковые имена вариантов в разных типах не образуют общий namespace.
Краткое `is Ready` разрешается по типу subject; обычное значение пишется
`Status.Ready`. Module aliases и private local nominal types проверяются CLI
до общего lowering, как и прежде.

Label принимает явный integer literal в диапазоне i64, включая отрицательные,
hex/binary и границы i64. Вне диапазона парсер выдаёт SC-PARSE-143; повторные
дискриминанты и неправильный ErrorCode остаются semantic errors. Это исправляет
старое расхождение parser с контрактом «любые уникальные целые значения».

```skadi
label Status { Waiting = 0 Failed = -7 Ready = 0x10 }
tag Direction { North South }
new Status state = Status.Ready
when state {
    is Waiting { output("waiting") }
    is Failed, Ready { output("finished") }
}
```

Значения не смешиваются с Int, друг с другом или с Text. Internal numeric
representation tag не открывает числовые операции, преобразования или output
ordinal. Нового serialization/FFI contract для tag нет. ErrorCode дополнительно
требует первым Ok = 0; ReturnError использует отдельный failure channel с точным
исходным дискриминантом, включая i64::MIN.

## Хранение и стоимость

Для каждого nominal-типа emit выбирает signed storage 8/16/32/64 бит, который
вмещает все объявленные значения. Это деталь реализации, не внешняя ABI-гарантия:
изменение набора вариантов может изменить storage. Небольшой tag/label не
занимает автоматически 64 бита на каждый элемент. Физическое хранение не
меняет frontend type identity или точность большого дискриминанта.

Nominal Lists используют общий POD array runtime: index/set за O(1), без
per-element heap allocation; copy массива за O(n), push амортизированно O(1).
Task/Channel snapshots используют тот же value-safe contract, что другие POD
типы; mutable backing Lists остаётся самостоятельным.

## When и lifetime

Subject вычисляется один раз с сохранением исходного типа и точности. Cases
проверяются последовательно, несколько выражений `is A, B` замыкаются после
первого совпадения; после выбранной ветки последующие cases не вычисляются.
Else выполняется только при отсутствии совпадений. Даже `when call() { else ... }`
вычисляет subject, не теряя его side effects.

Text сравнивается точно по UTF-8/NUL bytes, Path остаётся opaque byte carrier.
Guard subject живёт на протяжении when и сохраняет старое значение при изменении
переменной через последующий case call. Скрытой глубокой копии или повторной
Unicode validation для обычного сравнения нет. Scalar equality использует
общие numeric/units helpers, без сужения u64/f64.

Return/break/continue, вложенные when, failure propagation и on error recovery
освобождают subject и case temporaries. Danger fn с завершающим when и explicit
return/return error во всех cases и else признаётся завершённой. Without else
или с незавершённой веткой прежний SC-SEM-050 сохраняется; полной exhaustive-CFG
теории этим checkpoint не заявляется.

## Проверки и пример

`tests/unicode_nominal_control.rs`: source/formatted source, native O0/O2,
namespace/type negatives, signed/radix/range literals, поля/методы/контейнеры,
Task/Channel, точность и side effects when, Unicode/NUL/Path snapshots,
loop exits и partial allocator failure recovery. Cost test запрещает heap
allocation при 1000 последовательных when reads.

Default CLI tests дополнительно проверяют format/check/build/run/quick-run,
module alias и запрет private type import. ASan/UBSan дополняются целевым TSan
на Task/Channel payloads. Общий release gate остаётся незавершённым.

```sh
skadi quick-run examples/unicode-nominal-control/main.skd
```
