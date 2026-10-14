# Unicode backend: поддерживаемая поверхность

Обновлено: 2026-10-14. Это состояние сборки из текущих исходников,
не обещание полного набора возможностей опубликованного релиза.

**CLI использует новый Unicode carrier backend по умолчанию.** Решение принято
на этапе разработки языка: неподдержанные формы временно отклоняются, а не
компилируются через старый backend. Автоматического fallback и смешивания двух
Text ABI внутри программы нет.

Один путь используется командами check/build/run/quick-run/analyze и frontend
actions TUI. Обычное format работает независимо от codegen и не превращает
неподдержанную форму в поддержанную. Doctor проверяет окружение, не полноту языка.

## Что можно запускать сейчас

- Int/Bool, строгий UTF-8 Text с сохранением NUL, отдельный Path.
- Scalar i8/i16/i32/i64, u8/u16/u32/u64, Float/f32/f64 и Angle.
- Time/Duration/ByteSize: nominal arithmetic, comparisons, now/elapsed/sleep/delay,
  точные as_nanoseconds/as_bytes -> i64, параметры/результаты/поля и Task values.
  Dynamic и child Memory принимают вычисляемый ByteSize и trailing on error;
  static Memory использует выровненный fixed buffer из compile-time literal.
- Функции, if/while/loop, checked integer arithmetic, числовые сравнения и
  арифметика Float/f64/Angle, включая функции, поля и value/view/edit параметры.
- Text/Path List и POD List: Int/Bool, fixed integers, Float/f32/f64, Angle,
  Time/Duration/ByteSize, Vec2/3/4, Symbol/Char/Color/Rect/FileMode. Также struct
  и nested Lists. Literal/push/pop/index/set/iterate,
  value/view/edit параметры, owned results и поля обычных структур.
- Обычные структуры, поля, методы, borrowed receiver и owned результаты.
- Danger/on error, ErrorCode, Memory placement и cleanup.
- Общие label/tag, when/is с краткими и qualified variants; nominal значения
  в функциях/полях/методах, List/nested List и Task/Channel. When вычисляет subject
  один раз и сохраняет Text/Path snapshot при последующих side effects.
- Checked read/input/args/fs.list; file write, fs.join/is_dir и owning File.
- Channel для Text/Path, scalar numeric/Bool/Symbol/FileMode/units/VecN/Color/Rect,
  поддержанных List и обычных value-safe structs; send/receive/try_send, timeout, close/move.
- Task для тех же value-safe типов, включая List и structs с List; run/wait/stop,
  stopping и timed wait; [контракт](internal/TEXT_UNICODE_TASKS_RU.md).
- Vec2/3/4: fields, +/-/negation, scalar multiply/divide, dot/length/length_sq,
  normalize/distance/distance_sq, cross(Vec3); function/record/Task ABI.
  Rect/Color и Canvas с text/measure_text; desktop Window presenter.
- Canvas Input/MouseInput/ButtonState/Key/MouseButton: window.input, keyboard и
  mouse queries, value snapshots, fields/POD Lists/Task/Channel. Win32 delivery
  проверен; POSIX пока только compile/headless, не GUI presenter.
- Символьные len(Text), Text[index] -> Symbol, iterate Text и slice; byte_len
  сохраняет доступ к байтовой длине. Symbol поддержан в обычных параметрах,
  результатах, полях, output, Task, Channel и List. Char остаётся raw byte типом
  с ASCII-литералами, отдельно от Unicode Symbol.
- Find/contains: точный поиск Unicode/NUL, символьная позиция первого совпадения
  или -1, линейная работа без heap scratch allocation.
- Split(Text, Text) -> Text List с on error: сохраняет пустые поля, отклоняет
  пустой separator, возвращает самостоятельные строки.
- PI/TAU/E/EPSILON и весь существующий scalar math API: abs/min/max/clamp,
  округления, интерполяции, sqrt/root, тригонометрия и преобразования Angle.
- Checked as_i8..as_i64/as_u8..as_u64/as_f32 с on error, ordinary as_f64;
  bit_* и wrapping_* для fixed-width integers. Text/List index и slice принимают
  целочисленные типы без сужения большого unsigned значения.
- Поддержанные формы в импортированных модулях, aliases и local dependencies.
- Bounded C ABI: external scalar/danger fn, C-layout structs, opaque resources и
  view/edit Buffer(T) из fixed scalar Lists. Native manifest compile/run,
  local functions/structs и foreign value List/Task/Channel поддержаны.
- Source maps для build и debugger probes для desktop debug; imported breakpoints,
  step/continue и TLS frames/locals используют новый backend. Text previews
  сохраняют Unicode/NUL, unsigned values не сужаются.
- Host periodic Interrupt/on interrupt с ISR-safe try_send fixed values,
  owning capture leases и responsive shutdown.
- ESP-IDF app_main, GPTimer/GPIO interrupts, static/dynamic Task/Channel control
  storage и manifest stack/priority/core. Обе модели прошли настоящую SDK-сборку;
  [evidence и границы](internal/UNICODE_EMBEDDED_RESTORE_RU.md). Запуск на плате
  этим не подтверждается.

Новый project template использует только этот участок: greeting и Text List
этапов check/build/run. Обычный new -> check -> build -> run остается рабочим.

```skadi
new Text value = "Я\0中"
write("data.txt", value) on error { return 1 }
new Text restored = read("data.txt") on error { return 1 }
output(restored)
```

Read/write/input/args/fs.list требуют on error; write не возвращает значение.
Invalid UTF-8 не заменяется на U+FFFD
и не становится пустым успешным Text. Fs.list возвращает Path List имен
относительно directory, fs.join — Path. Переменные Text и Path не смешиваются
неявно; OS paths с NUL отвергаются.

## Ограничения платформ и общая приёмка

ESP-IDF явно отклоняет host args/input/file/directory I/O, Canvas/Window и
debugger probes с SC-CG-303. Static channel capacity должна быть literal
(SC-CG-304); static Text/Path channels требуют dynamic allocation (SC-CG-303).
Это target contracts, не общий запрет embedded codegen и не fallback.

Legacy for(init; condition; update) остаётся parse/format-only compatibility:
используйте canonical while/iterate. Локальная restoration/integration завершена:
compiler/CLI gates, maintained programs, документация и Windows/Linux installed
artifact audit пройдены. Это не публикация релиза и не hardware run.
[Реестр приёмки](internal/RESTORATION_INTEGRATION_STATUS_RU.md).

Source maps и probes подключены напрямую к новому generated C. Карта использует
actual C ranges и CLI import origins, не старые byte-Text probes/map.

## Символьный Text API и оставшиеся операции

Len(Text) теперь измеряет Unicode scalar values: len("Я") == 1,
byte_len("Я") == 2. Это не grapheme clusters: буква и отдельный combining mark
считаются двумя символами. NUL является данными и также учитывается в длине.

```skadi
new Text text = "Я\0中🙂"
output(len(text), "|", byte_len(text)) // 4|10
new Symbol symbol = text[2]
output(symbol) // 中
output(slice(text, 2, 4)) // 中🙂
iterate text as item { output(item) }
```

Готовый пример из корня репозитория:

```sh
skadi quick-run examples/unicode-text/main.skd
```

Индекс должен быть неотрицательным и меньше len; нарушение завершает программу
с SC-RT-355, без NUL-заглушки. Slice нормализует границы в [0,len] и возвращает
самостоятельное значение; обратный интервал пуст. Iterate использует неизменяемый
snapshot на момент входа: замена исходной переменной не меняет текущий обход.
Len/byte_len читают metadata за O(1); iterate идёт последовательно за O(n), без
аллокации на символ; index декодирует не более 64 символов от checkpoint.
Path остается opaque OS-byte carrier: его длина байтовая, не Unicode.

Find возвращает первую символьную позицию или -1; contains возвращает Bool.
Пустой needle совпадает в позиции 0. Поиск точный, включая NUL, без изменения
регистра или Unicode-нормализации. Результат find можно напрямую передать в slice:

```skadi
new Text text = "Я中🙂"
new Text needle = "中🙂"
new Int at = find(text, needle) // 1, не байтовая позиция 2
if at >= 0 { output(slice(text, at, at + len(needle))) }
output(contains(text, needle)) // true
```

Split сохраняет пустые поля и требует on error. Пустой separator, нехватка
памяти и превышение configured List limit являются обрабатываемыми ошибками.

```skadi
new Text List fields = split("a,,b,", ",") on error { return 1 }
output(len(fields)) // 4
iterate fields as field { output("[", field, "]") }
```

Empty Text с непустым separator дает [""]. Совпадения неперекрывающиеся:
split("aaaaa", "aa") дает ["", "", "a"]. Неявного trim или удаления пустых
элементов нет. Поля owned, не substring views; замена исходного Text не меняет их.
При ошибке присваивания прежний список сохраняется. [Контракт split](internal/TEXT_UNICODE_SPLIT_RU.md).

Join и явные Symbol conversions подключены. Join возвращает самостоятельный
Text, сохраняет пустые поля и допускает пустой separator. Как concat, он не
требует `on error`; ошибки памяти используют текущую placement/danger boundary.

```skadi
new Text List parts = split("Я||中🙂", "|") on error { return 1 }
output(join(parts, " / ")) // Я /  / 中🙂
new Symbol mark = symbol_from_code(9733) on error { return 2 }
output(symbol_text(mark), " code=", symbol_code(mark))
mark = symbol_from_text("ab") on error { output("expected one scalar") }
// mark retains its previous value
```

`symbol_from_text` принимает ровно один Unicode scalar, не grapheme cluster.
`symbol_from_code` принимает Int/fixed integers без предварительного сужения
до u32 и отклоняет отрицательные значения, суррогаты и коды выше U+10FFFF.
Оба требуют `on error`. Symbol -> Text/code — явные обычные операции; Char,
Path, Text variables и числа не превращаются в Symbol неявно.

Replace и byte conversions подключены:

```skadi
new Text value = replace("Я||中🙂", "|", " / ")
new u8 List bytes = text_bytes(value)
new Text saved = text_from_utf8(bytes) on error { return 1 }
saved = text_from_utf8([255]) on error { output("invalid UTF-8") }
// saved keeps the previous Text
```

Пустой needle у replace вставляет replacement между scalars и по краям.
TextBytes не добавляет C-терминатор; TextFromUtf8 валидирует изменяемый byte array
и не сохраняет с ним alias. [Контракт replace/bytes](internal/TEXT_UNICODE_REPLACE_BYTES_RU.md).
[Контракт join/Symbol](internal/TEXT_UNICODE_JOIN_SYMBOLS_RU.md).
[Базовый API](internal/TEXT_UNICODE_SCALAR_API_RU.md),
[поиск](internal/TEXT_UNICODE_SEARCH_RU.md).

Обычные процессы CLI получают новый carrier целиком. Legacy Rust codegen API
остается для внутренних reference tests; он не является запасным маршрутом CLI.
Ранние legacy feature tests сохраняются отдельно от новых CLI rollout gates.

Полный список проверенной поверхности и оставшихся этапов:
[журнал миграции](internal/TEXT_UNICODE_MIGRATION_RU.md).
Task captures/results, базовый символьный Text API, scalar numeric/math и
Time/Duration/ByteSize, векторы и POD List уже подключены.
[Числовой пример](../examples/unicode-numeric/README.md) работает через quick-run
и project check/build/run. [Пример времени и памяти](../examples/unicode-units/README.md)
сочетает nominal units, Task, Memory и Text. Основная существующая поверхность
восстановлена; [общий integration gate](internal/UNICODE_FINAL_INTEGRATION_RU.md)
пройден. Следующие расширения — отдельный backlog, не новый параллельный Text API.
[Векторный пример](../examples/unicode-vectors/README.md) сочетает Vec2 List,
Canvas и Unicode Text без обязательного окна.

Согласованный перенос List в Task/Channel создаёт самостоятельный heap backing,
не shared mutable alias. Immutable Text slots могут удерживаться atomic references.
[Контракт и примеры](SKADI_CONCURRENCY_PAYLOADS_RU.md),
[пять workers](../examples/unicode-concurrency-payloads/README.md).
