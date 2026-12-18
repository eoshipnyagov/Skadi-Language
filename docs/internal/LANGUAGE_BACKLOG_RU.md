# Backlog языка: Unicode и текст

Дата: 2026-10-09. Внутренний рабочий реестр, не обещание готовых возможностей.
Не заменяет исторические release-планы и реестры correctness/performance дефектов.

Текущее уточнение 2026-10-14: Text/Symbol API и восстановленные type/container
surfaces подключены к default CLI. Memory.child/static, Canvas/Input, C ABI,
ESP-IDF source и debug maps также восстановлены. Текущие ограничения и evidence:
[восстановление и интеграция](RESTORATION_INTEGRATION_STATUS_RU.md).
Ниже сохранена история переноса; её промежуточные gates не являются текущими
ограничениями. Массовые Symbol-конверсии остаются отдельным backlog.

## Исторические checkpoints

Уточнение 2026-10-12: старые абзацы ниже описывают последовательность
checkpoint-ов, не ограничения сегодняшнего CLI. Scalar Text/search/split,
Task/Channel(Text), File и ordinary methods уже подключены. После вынесения
общего runtime восстановлены scalar fixed numbers/f64/Angle/math/bits/casts.
Актуальный scope: [rollout](../SKADI_UNICODE_ROLLOUT_RU.md),
[numeric checkpoint](CODEGEN_NUMERIC_RESTORE_RU.md). Приоритет — восстановление
оставшихся готовых type/container APIs, а не развитие второго backend.
Следующий units checkpoint уже подключил Time/Duration/ByteSize и dynamic
Memory capacity expression/on error. Numeric/unit containers ещё gated.
[Состояние units](CODEGEN_UNITS_RESTORE_RU.md).
Следующий checkpoint подключает Vec2/3/4 и POD List для numeric/Bool/units/VecN,
закрывает KR-049 scaled normalization. [Scope](CODEGEN_VECTOR_LIST_RESTORE_RU.md).
Concurrency checkpoint подключает List Task boundaries и typed Channel payloads
через independent snapshots. [Контракт](CODEGEN_CONCURRENCY_PAYLOADS_RU.md).
Join/Symbol conversions и replace/UTF-8 byte conversions подключены следующими
checkpoint-ами. Текущая цель шире этих slices:
[восстановление и интеграция](RESTORATION_INTEGRATION_STATUS_RU.md).

## LG-TEXT-001: Unicode Text и минимальный Symbol

Статус: **реализовано в текущих исходниках**; историю checkpoint-ов ниже
следует читать вместе с актуальной сводкой в начале страницы.

История: Unicode-слой и минимальный Symbol
подключены. На checkpoint 2026-10-10 отделена semantic identity Path и подготовлен
owned Unicode Text carrier с одним выделением для metadata/index/data.
Carrier уже подключен к реальному Memory runtime и эмиссии C;
добавлены carrier helpers для parameters/slots/payloads и length-aware I/O.
CLI использует Unicode carrier по умолчанию; полный API rollout еще не завершен.
Development source/ABI slice уже принимает Skadi AST для Text bindings, Text List,
plain/nested struct fields и обычных function parameters/results и включен
в CLI с explicit unsupported gates: [границы](TEXT_UNICODE_SOURCE_ABI_RU.md).
Последующий control-flow checkpoint подключает List iteration, pop/on error,
loop exits и short-circuit, включая unwind читателей и placement; остальные
fallible surfaces, methods и scalar Text API еще не перенесены.
Checkpoint recovery подключает user-defined danger/ErrorCode и placement on error
с сохранением failure metadata, caller cleanup и allocator назначения; это не
включает прочие fallible builtins, external ABI или Task/Channel status propagation.
Checkpoint 2026-10-11 подключает source read/input, length-aware file write и
opaque Path carrier с OS-boundary checks; default semantic bridge/CLI пока
сохранены. [Scope и ограничения](TEXT_UNICODE_SOURCE_IO_RU.md).
Уточнение пользователя и следующий checkpoint: fs.list -> Path List, fs.join ->
Path, args остается Text List. Эти producers и Path List source forms перенесены
в development lowering; [контракт и тесты](TEXT_UNICODE_FILESYSTEM_RU.md).
Owning File методы и FileMode перенесены с explicit move/edit/view, checked
UTF-8 read_all и length-aware write; scope cleanup проверяется также по native
handle counters. [Checkpoint](TEXT_UNICODE_FILE_RESOURCES_RU.md).
Методы обычных структур перенесены на общий function ABI: borrowed receiver,
read-only effects, recursive calls, owned results и danger cleanup. Receiver
не копируется; value results сохраняют прежнюю стоимость копии.
[Scope и проверки](TEXT_UNICODE_RECORD_METHODS_RU.md).
Channel(Text) source forms перенесены: independent snapshots, timed recovery,
move/borrowed capabilities и cleanup unread/failed publication. Native cancellation
проверена реальным task; source Task/run/wait подключены следующим checkpoint.
[Контракт и проверки](TEXT_UNICODE_CHANNELS_RU.md).
Task captures/results, stop/timed wait, partial failure cleanup и Channel lifetime
leases реализованы. [Гарантии и пределы](TEXT_UNICODE_TASKS_RU.md).
Cost pass добавляет immutable List slot reuse без копий payload при heap List copy;
cross-region копии сохраняются. [Измерения и ограничения](TEXT_UNICODE_LIST_COST_RU.md).
Точный scope и результаты: [журнал миграции](TEXT_UNICODE_MIGRATION_RU.md).

Изначально Symbol предлагалось отложить. Уточнение пользователя: если без него
появляются обходные конструкции, минимальный тип может войти вместе с Text.
Рекомендация: 32-битный Unicode scalar value как результат индексатора и
итерации, без упаковки каждого символа в строковый объект.

Источник истины для предлагаемого scope:
[проект контракта Text/Symbol](../TEXT_UNICODE_CONTRACT_DRAFT_RU.md).
Это исходное предложение, а не текущая байтовая реализация: согласованный
Unicode контракт уже реализован. История не назначает дату публичного релиза.

Checkpoint согласования: API migration к проверяемым текстовым источникам
разрешена; неверный индекс не возвращает NUL-заглушку. Для существующего Path
нужно завершить разделение lowering с новым строгим Text и заменить временную
byte-string совместимость checked boundary, не добавлять новый тип путей.
Recovery границ и literal policy остаются пунктами draft-контракта.

## LG-NUM-003: Float → Int отсутствует, а индексация требует Int

Статус: **реализовано**; найдено 2026-11-30 при проектировании воксельной
демки на Canvas, закрыто в тот же день.

Пробел: `Int` нельзя получить из `Float` или `f64`. `as_i8..as_i64` и
`as_u8..as_u64` выполняют checked conversion, но требуют, чтобы цель объявления
была ровно fixed-width типом (`conversion target mismatch`), а `can_assign`
разрешает только widening `Int -> Float`. При этом индекс List принимает только
`Int` (`index access requires Int index`). Поэтому `floor(camera.x)` невозможно
превратить в индекс сетки: камера на `Float` и мир на `Int` в одном коде не
соединяются. Это блокирует не только рейкаст, но и любую сеточную логику,
смешанную с вещественной геометрией.

Решение: новая проверяемая конверсия `as_int(...)` с обязательным `on error`,
целевым типом `Int` и проверками конечности, целостности и диапазона целевой
ширины `Int`. Она не делает неявных приведений и не расширяет `can_assign`:
преобразование остаётся явным, как и остальные checked conversions.

Реализация: `Builtin::AsInt` и spec `as_int` в `builtins.rs`;
`checked_numeric_conversion_target` и список конверсий без `on error` в
`semantic_analysis.rs`; `as_int` в `numeric_support.rs`: границы целевого `Int`
выводятся из `sizeof(SkInt)` прямо в условии конверсии, поэтому прелюдия и
generated C программ без `as_int` не меняются; специальный случай `Type::Int`
в `unicode_lowering/numbers.rs`. Покрытие: semantic-проверки
(`tests/bit_model.rs`), inventory и IEEE-edges на Unicode backend
(`tests/unicode_numeric_sources.rs`), legacy backend (`tests/numeric_contracts.rs`),
все ширины `Int` на legacy (`tests/configured_numeric_audit.rs`). Документация:
`SKADI_NUMERIC_TYPES_RU/EN`, `SKADI_LANGUAGE_QUICK_REFERENCE_RU/EN`,
`SKADI_BITS_RU/EN`, `SKADI_SYNTAX_STATUS`.

Соседний пробел, обнаруженный тем же проектированием: поля `Color`
(`r/g/b/a`) не выведены в язык (`unknown field 'Color.r'`), поэтому тонирование
и туман по расстоянию нельзя выразить без предвычисленных констант. Закрыт
отдельным пунктом [LG-COLOR-004](#lg-color-004-поля-color-не-выведены-в-язык).

## LG-NUM-004: семантика `/`, `div`, `mod` — важный техдолг

Статус: **важный техдолг**; нужен RFC до стабильного numeric surface.
Найдено аудитом 2026-12-18 (N9/Q5).

Пробел: `div` и `mod` есть с baseline, но записи об их замысле нет.
Фактически сейчас C-подобная модель: `/` на целых усекает к нулю, `div` на
целых дублирует `/`, `mod` имеет знак делимого; полного деления для двух
целых нет. Предполагаемое Python-трио — `/` true division, `div` floor
division, `mod` remainder со знаком делителя — не реализовано и не
задокументировано. `%` удалён; `//` нельзя использовать как оператор, потому
что это комментарий.

Решение: отдельный RFC. Нужно выбрать:

- результат `/` для двух целых (`Float/f32` или `f64`) и его совместимость с
  fixed-width;
- floor-семантику `div` для отрицательных значений;
- sign-divisor семантику `mod` и поведение `div`/`mod` для Float;
- миграцию существующих тестов/примеров, где `/` использовался как
  целочисленное деление.

Блокирует заморозку числовой части языка; не блокирует остальные сегменты
аудита. Evidence: [аудит, N9](LANGUAGE_AUDIT_RU.md).

## LG-COLOR-004: поля Color не выведены в язык

Статус: **реализовано**; найдено 2026-11-30 при проектировании воксельной
демки, закрыто в тот же день.

Пробел: у значения `Color` нельзя прочитать каналы — `c.r` даёт
`unknown field 'Color.r'`. `Color` — value-тип с байтовыми каналами, но
`places::field_type` знал только `Vec2/3/4`, `Rect`, `Input`, `MouseInput` и
пользовательские `struct`; специально обрабатывались лишь константы
`Color.red` и другие. Без чтения каналов нельзя ни осветлить цвет, ни смешать
его с фоном, ни построить градиент: туман и затенение приходилось считать в
параллельных `Int`-палитрах, дублируя литералы.

Решение: каналы `r/g/b/a` доступны как `Int` `0..255`. Чтение возвращает байт
канала; запись проверяет диапазон и при выходе за него завершает программу с
`SC-RT-330`, как `color()`. Инвариант цвета остаётся один, и `Color` ведёт себя
как изменяемое value-значение, как `Vec2`. Вариант read-only отвергнут: он
запрещал бы очевидное `c.r = 200` и расходился бы с полями `Vec2`, `Rect` и
`struct`.

Реализация: `places::field_type` в `semantic_analysis/places.rs`; `member()` и
`Statement::FieldAssignment` в `unicode_lowering.rs` (чтение с приведением к
`SkInt`, запись через проверяемый `sk_color_component_*`); fallback в legacy
`c.rs`. Покрытие: чтение, запись, диапазон, равенство и значения на обоих
backend'ах (`tests/color_fields.rs`), semantic-проверки типов. Документация:
`SKADI_CANVAS_RU/EN`, `SKADI_LANGUAGE_QUICK_REFERENCE_RU/EN`.

## LG-ERG-005: as_int не усекает, отдельная усекающая конверсия отвергнута

Статус: **закрыто документацией**; найдено 2026-11-30 на демке canvas-minecraft.

Пробел: `as_int` — checked conversion и требует целого значения; для индексов,
текстурных координат и сетки нужно отбросить дробь, и каждый раз приходится
писать `as_int(floor(x))` / `as_int(trunc(x))` с обязательным `on error`.
Ожидание «как C cast» приводило к ошибкам: `as_int(r * 0.82)` уходил в handler,
и цвета становились чёрными.

Решение: новой конверсии нет. `as_int` остаётся точной проверкой целостности;
это следует из принципа «один канонический способ»: `as_int(trunc(x))` уже
выражает усечение обычной композицией, а отдельный `as_int_trunc` был бы вторым
написанием той же операции и скрывал бы потерю дробной части. В
`SKADI_NUMERIC_TYPES_RU/EN` и quick reference добавлены канонические формы
`floor`/`trunc`/`round` и объяснение, почему усекающей конверсии нет.

## LG-ERG-006: функции без returns типизировались как Int, bare return запрещён

Статус: **реализовано**; найдено 2026-11-30 на демке.

Пробел: `FunctionSig.return_type` для функции без `returns` подставлял
`Some(Int)` (в двух проходах и в контексте методов), хотя lowering выдаёт
`Type::Unit`/bool-status, а документация говорит, что функция без `returns`
не даёт значения. Следствия: `return` без значения отклонялся с сообщением
«function with return type must return a value», а `return value` в такой
функции проходил semantic и падал в codegen.

Решение: сигнатура и контекст функции/метода без явного `returns` имеют
`return_type = None`; bare `return` допустим в void-функции, void-методе и
`main` без `returns`; `return value` в них отклоняется с понятным сообщением;
в функции с `returns` bare return отклоняется с типом в сообщении. Вызов
void-функции больше не принимается в позиции значения — это закрывает
LG-ERG-012.

Реализация: `FunctionSig`/`FnContext` в `semantic_analysis.rs` (три места с
`.or(Some(ValueType::Int))`); `ReturnStatement` диагностика. Контекст
script-recovery для timed-операций (`timed_error_context`) помечен
`is_function_context = false`, иначе top-level `return 1` в `on error`
ошибочно трактовался как возврат значения из void-функции; это поймал
`checked_channel_declarations`. Тесты: `tests/return_contracts.rs`
(void fn/method/main, обе ошибки), плюс существующие
`entrypoint_contracts`/`release_fix_contracts`. Документация:
`SKADI_FUNCTIONS_ERRORS_RU/EN`.

## LG-ERG-007: многострочные литералы List/struct не парсятся

Статус: **реализовано**; найдено 2026-11-30 на демке, закрыто в тот же день.

Пробел: `[ ... ]` и `{ ... }` не допускали переводов строк, поэтому длинные
таблицы (HUD-строка, координаты деревьев) приходилось писать одной строкой.

Решение: parser пропускает `NewLine` внутри `[...]` и `{...}` — там перевод
строки является layout, а не концом оператора. Formatter получил каноническое
правило: короткий литерал печатается в одну строку, а литерал длиннее 120
колонок вместе с отступом — по элементу на строку с отступом на уровень глубже;
закрывающая скобка стоит на уровне строки-владельца. Struct-поля по-прежнему
сортируются. Правило детерминировано, поэтому `format` идемпотентен; форма
остаётся однозначной, потому что `{` распознаётся как литерал только в позиции
выражения.

Реализация: `skip_newlines` в `src/parser/expressions.rs`; `MAX_LITERAL_WIDTH`,
`Cell<usize>` для текущего отступа и многострочные ветки `ListLiteral`/
`StructConstruction` в `src/formatter.rs`. Тесты:
`tests/literal_layout_contracts.rs` (парсинг, канонизация, перенос,
идемпотентность, запуск). Документация: `SKADI_STYLE_GUIDE_V1`,
`SKADI_LANGUAGE_QUICK_REFERENCE_RU/EN`. В демке HUD-список переведён на
многострочный вид самим formatter'ом.

## LG-ERG-008: битовые операции недоступны для Int

Статус: **отложено**; найдено на процедурных текстурах.

`bit_*` работают только с fixed-width `i8..u64`; для `Int` их нет, а конверсия
`as_u32(...) on error` в хеше добавляет шум. Квадратичный `mod`-хеш давал
видимые кольца на листве; пришлось использовать sine-hash. Нужен дизайн:
отдельный fixed-width workspace для хешей или явный bit-view над `Int`
(с шириной target, как у `Canvas.checksum`).

## LG-ERG-009: нет контролируемого «быстрого» доступа в горячем коде

Статус: **отложено**; найдено на рейкасте.

Проверяемая арифметика `Int` и bounds-check каждого `list[i]` — основная цена
кадра (11 мс на 320×180). `wrapping_*` есть только для fixed-width, unchecked
индекса нет. В демке помог ручной инкрементальный индекс блока, но это обход, а
не язык. Нужен явный контракт: например, `view`-индекс без проверки в
помеченном блоке, или `Buffer`/`span` с доказуемыми границами.

## LG-ERG-010: Window/Canvas не имеют логического разрешения

Статус: **отложено**; презентер уже масштабирует Canvas с Nearest и letterbox.

`window.open(title, w, h)` требует Canvas того же размера, поэтому «внутренние
320×180» рисуются вручную блоками `fill_rect`. Нужен параметр логического
разрешения (или отдельный scaled Canvas) с тем же Nearest-контрактом и
пересчётом мыши; сейчас это решается на стороне приложения.

## LG-ERG-011: HUD форматирует Text каждый кадр

Статус: **отложено**; заметно в HUD демки.

`to_text`/`join` создают owning Text на каждый кадр. Для 60 fps это лишние
аллокации; нужен либо кэш строк в приложении, либо форматирование без owning
Text (например, `output`-подобный writer в Canvas). Пока в демке это терпимо.

## LG-ERG-012: вызов void-функции принимается в позиции значения

Статус: **реализовано**; обнаружено при проверке bare return.

`infer_expression_type` для вызова функции без `returns` возвращал
`ValueType::Unknown`, поэтому `new Int x = announce(1)` проходил semantic и
падал только в codegen (`SC-CG-301`, «does not support declaration type»).

Решение: добавлен семантический тип `ValueType::NoValue`. Вызов функции или
метода без `returns` (включая external void) выводится как `NoValue`;
`can_assign` отвергает его во всех целевых позициях, поэтому диагностика
становится семантической: «cannot assign NoValue to …» с `SC-SEM-020`. Это
вернуло и ожидаемое поведение `void_external_cannot_be_used_as_a_value`.
Тесты: `tests/return_contracts.rs`, `tests/c_abi_model.rs`.

## LG-ERG-013: обработчик fallible-объявления в цикле не может continue

Статус: **реализовано**; заметно в горячих циклах.

`new Int x = as_int(...) on error { ... }` требует handler, завершающий путь
через return/return error; в цикле нельзя `continue`/`break`, поэтому
приходилось объявлять переменную заранее и использовать assignment-форму с
дефолтом.

Решение: handler fallible-объявления может завершить путь через `break`/
`continue`, если они относятся к циклу, содержащему объявление. Пустой
handler/`pass` по-прежнему отклоняются; loop-control внутри вложенного цикла
обработчика не считается завершением. Реализация: отдельный
`block_guarantees_handler_exit`, чтобы не ослабить проверку владения в телах
циклов. Тесты: `tests/fallible_handler_loop_control.rs` (Unicode и legacy).
RFC: [loop control в обработчиках fallible-объявлений](RFC_FALLIBLE_HANDLER_LOOP_CONTROL_RU.md).

## LG-ERG-014: группировка элементов при переносе литералов

Статус: **отложено** (идея при обсуждении правила переноса).

Сейчас литерал длиннее 120 колонок печатается по одному элементу на строку.
Для табличных данных вида `[xa, ya, za, xb, yb, zb]` читаемее группы по
повторяющемуся шаблону (например, по 3). Нужен детерминированный анализ
периодичности (минимальный период, число полных групп, хвост), который
сохраняет идемпотентность `format` и не пытается угадать смысл данных.
До этого правила фиксируем простое «один элемент на строку».

## LG-ERG-015: поле результата вызова

Статус: **реализовано**; решение по находке Робоколонии, 2026-11-30.

Пробел: `controls.key(Key.Escape).pressed` не парсился, хотя результат вызова
уже имеет известный value-тип. Приходилось вводить `ButtonState`, хотя поле
только читается.

Решение: `call().field` (и вообще `expr.field` для value-выражения) разрешён
как **read-only** выражение. Запись невозможна по грамматике: результат
вызова не является place, а `field = value` работает только с путём имени.

Ограничение по владению: только value-типы без owning-полей (`Bool`, числа,
`ButtonState`, `Vec2/3/4`, `Color`, `Rect`, структуры только из таких полей).
Причина: owning-поле временного значения потребовало бы либо скрытой копии,
либо неясного владельца очистки. `Text`/`List`/`Path`/`File`/`Image` и
структуры с ними требуют именованной переменной. `hide` соблюдается.

Реализация: `Expression::FieldAccess`, постфиксный `.` в
`parser/expressions.rs`, проверка владения и видимости в семантике,
Unicode codegen; legacy backend отклоняет форму с `SC-CG-301`. Тесты:
`tests/field_access_contracts.rs`. Документация: `SKADI_DATA_ACCESS_RU/EN`,
`SKADI_LANGUAGE_QUICK_REFERENCE_RU/EN`, `SKADI_SYNTAX_STATUS`.

## LG-ERG-016: расположение ресурсов самостоятельного приложения

Статус: **частично реализовано**; находка Робоколонии, 2026-11-30.

Пробел: относительные пути разрешались только от рабочей директории, поэтому
приложение тащило native C, который через Win32 искал `assets/` рядом с EXE и
менял CWD. Это скрывало политику поиска и влияло на весь процесс.

Решение: добавлены явные fallible builtins `fs.working_directory()` и
`fs.executable_directory()` (обе возвращают `Path`). Они только читают и не
меняют рабочую директорию. Автоматического поиска ресурсов нет: приложение
само проверяет `fs.is_dir(fs.join(exe, "assets"))` и при необходимости
откатывается на рабочую директорию. `asset_root.c` в игре после перехода не
нужен.

Осталось: решить, должен ли `skadi build` копировать `assets/` рядом с EXE или
это остаётся контрактом проекта. Это вопрос поставки, не языка.

## LG-ERR-017: `return error Ok` трактовался как успех

Статус: **реализовано**; найдено аудитом сегмента fallible declarations,
2026-11-30.

Пробел: `Ok = 0`, а C-статус 0 означает success. Поэтому `return error Ok`
возвращал успешный результат, не вызывая handler. Это legacy zero-status
поведение, но в исходнике выглядело как ошибка.

Решение: semantic отклоняет `return error` для любого варианта `ErrorCode`
со значением `0`:
«ErrorCode value 0 is the success status; return a value instead.»
Внешний danger ABI с нулевым статусом не затронут. Тесты:
`tests/return_error_contracts.rs`; docs: error-handling, functions-errors,
quick reference, syntax status, `TEXT_UNICODE_SOURCE_ABI`.

## LG-SYMBOL-002: рабочая форма Symbol List и массовые конверсии

Статус: **массовые конверсии отложены**; обычный Symbol List уже поддержан
default backend и следует scalar List контракту, включая Task/Channel snapshots.
Отложены дополнительные публичные инструменты и оптимизации:

- конверсия Text в массив символов и обратно, кандидатные имена `symbols` / `text_from_symbols`;
- массовое редактирование/перестановки с одной конверсией на весь алгоритм;
- сравнение с будущим уникально принадлежащим mutable UTF-8 workspace;
- стоимость на целевых профилях, включая allocator/Memory и реальные List checks.

Ограничения: никакой неявной конверсии при обычной итерации Text, обхода
scalar-value проверки, новой memory-модели или отдельного специализированного
контейнера без доказанной необходимости. Кандидатные имена не зарезервированы.

Основание: [исследование workflows](../TEXT_WORKFLOW_RESEARCH_RU.md).
Выигрыш raw uint32_t workspace над полной пересборкой не доказывает готовность
нового API и не делает Symbol List обязательным для обычной работы со строками.
