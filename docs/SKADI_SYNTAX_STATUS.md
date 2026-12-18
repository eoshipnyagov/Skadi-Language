# Статус синтаксиса Skadi

Дата: 2026-08-25
Назначение: единый точный срез того, какой синтаксис действительно работает в этом репозитории сейчас.

## Уровни статуса

- `Stable` - реализовано, покрыто тестами, ожидается как рабочая часть языка.
- `Partial` - реализовано с явными ограничениями или переходным поведением.
- `Experimental` - реализуется как текущий `v1.3` track, но ещё не является stable runtime surface.
- `Compatibility` - принимается для старого кода, но formatter или style policy
  направляет к канонической форме.
- `Reserved` - распознаётся только частью frontend и не является компилируемой
  пользовательской поверхностью.
- `Planned` - не входит в текущую рабочую поверхность этого репозитория.

## Базовые конструкции

- `new x = scalar_expr` - `Stable`
  - C-тип выводится для scalar values, включая `Text`, `Duration`, `ByteSize` и `Angle`;
  - `List`, структуры, векторы, Task, Channel и неизвестный composite type требуют явной аннотации (`SC-SEM-020`).
- `new Type x = expr` - `Stable`
- `new ElemType List x = [...]` - `Stable`
- `x = expr` - `Stable`
- `x.field = expr` - `Stable`
- `i++` / `i--` - `Stable`
- `+=`, `-=`, `*=`, `/=` - `Stable input / canonicalized`
  - statement parser безопасно раскрывает форму через соответствующую binary operation;
  - semantic использует обычные type rules, formatter пишет явную форму `x = x + value`;
  - compound operator нельзя использовать вместо `=` в declaration initializer.
- `return expr` - `Stable`
- `return` - `Stable`
- `return error Code` - `Stable`
- `pass` - `Stable`
- выражение как statement, включая builtin-вызовы вроде `output("hello")` - `Stable`
- `edit Type name` / `edit value` - `Implemented / bounded mutable borrow`
- `view Type name` / `view value` - `Implemented / bounded read-only borrow`
- `move Type name` / `move value` / `return move value` -
  `Implemented / bounded ownership transfer`
  - применяется к `Canvas`, `Window`, `Interrupt` и owning `Channel`;
  - старое имя после передачи недоступно;
  - partial move после ветвления и move из повторяющегося loop диагностируются.
- `direct` больше не является borrow-маркером и доступен как обычный identifier;
  mutable borrow записывается только через `edit`
- `fixed` / `const` не являются ключевыми словами и доступны как обычные identifiers;
  неизменяемый binding объявляется только через `constant`.

## Функции

- `fn name(...) { ... }` - `Stable`
- `danger fn name(...) { ... }` - `Stable`
- `local fn name(...) { ... }` - `Stable`
- `external fn name(fixed_width value) returns fixed_width` - `Experimental`
  - объявление не имеет тела;
  - отсутствие `returns` означает C `void`;
  - scalar-параметры используют fixed ABI и передаются по значению;
  - `view Buffer(T)` / `edit Buffer(T)` принимают fixed-scalar `T List` как
    call-scoped C pointer + `size_t` length;
  - native sources/libraries задаются через `[native]` в `Skadi.toml`.
- `external danger fn name(...) returns Type` - `Experimental`
  - использует существующий status/out danger ABI и обязательный `on error`.
- `external struct Name { fixed_width field }` - `Experimental`
  - C-compatible value layout с сохранением порядка полей;
  - минимум одно fixed scalar поле, без методов, `hide`, nesting и packing;
  - разрешён по значению в аргументах/результатах `external fn`.
- `external resource Name` - `Experimental`
  - объявляет opaque owning C handle без доступного Skadi layout;
  - factory возвращает новый owner как `Name`;
  - параметры обязаны использовать `view`, `edit` или `move` и повторять этот
    маркер в call site;
  - результат нельзя игнорировать, копировать или оставлять живым при выходе из
    scope: освобождающая C-функция должна принять `move Name`;
  - передача через `Task`, `Channel`, `List`, struct fields и raw integer/pointer
    conversions запрещена.
- типизированные параметры - `Stable`
- канонический типизированный возврат `fn name(...) returns Type` - `Stable`
- legacy-возврат `fn name(...) Type` - `Partial`
  - scalar, specialized и struct-формы принимаются только для совместимости с предупреждением;
  - formatter всегда переводит их в `fn name(...) returns Type`;
  - новый код должен использовать `returns`.
- вызовы функций внутри выражений - `Stable`
- проверка количества и типов аргументов - `Stable`

## Поток ошибок

- `x = danger_call(...) on error { ... }` - `Stable`
- `new Type x = danger_call(...) on error { return ... }` - `Experimental`
  - требует явный тип и непосредственный вызов `danger fn`;
  - binding появляется только на success path;
  - handler обязан завершить путь через `return`/`return error`; внутри цикла
    допустимы также `break`/`continue`, если они относятся к циклу объявления.
- `danger_call(...) on error { ... }` - `Stable`
- `on error` только на danger-вызовах - `Stable`
- контракт `label ErrorCode` - `Stable`
  - первый вариант должен быть `Ok`
  - `return error X` требует существующего варианта `ErrorCode`;
    вариант со значением `0` отклоняется, потому что `0` — успех

## Управляющие конструкции

- `if / else if / else` - `Stable`
- `while` - `Stable`
- `loop` - `Stable`
- `break` / `continue` - `Stable`
- `for item in collection` - `Stable`
- `iterate collection as item` - `Stable`
  - предпочтительная витринная форма записи
- legacy `for (init; cond; update)` - `Partial`
  - parser и formatter сохраняют форму для чтения старых исходников;
  - semantic выдаёт `SC-SEM-040`: backend не исполняет эту форму;
  - используйте `iterate collection as item` или `for item in collection`.
- `when / is / else` - `Stable`
  - для `label`/`tag` поддерживается полная форма `Direction.North` и короткая
    однозначная форма `is North` внутри `when` соответствующего nominal-типа.

## Структуры и методы

- `struct Name { ... }` - `Stable`
- `local struct Name { ... }` - `Stable`
- `label Name { A = 0 B = 1 }` и local-вариант - `Stable`
  - каждый числовой дискриминант обязателен;
  - `ErrorCode` начинается с `Ok = 0`.
- `tag Name { A B }` и local-вариант - `Stable`
  - символический nominal type без пользовательского числового контракта.
- поля структуры - `Stable`
- скрытые поля `hide Type field` - `Stable`
  - доступны только методам той же структуры;
- методы внутри структуры - `Stable`
- `my.field` внутри методов - `Stable`
- доступ `obj.field` - `Stable`
- поле результата вызова `call().field` - `Experimental`
  - только чтение value-полей (`Bool`, числа, `ButtonState`, `Vec2/3/4`,
    `Color`, `Rect`, структуры только из таких полей);
  - owning-поля (`Text`, `List`, `Path`, `File`, `Image`, ...) требуют
    именованной переменной;
  - `hide` соблюдается; запись в результат вызова невозможна;
  - Unicode backend; legacy отклоняет форму с `SC-CG-301`.
- вызовы `obj.method(...)` - `Stable`
- struct literals `{field = value, ...}` - `Stable`
- field punning `{value, status}` - `Stable`
- списки структур и вызовы методов на итерируемых элементах - `Stable`

## Импорты, модули и видимость

- path-import `import "./relative/path.skd"` - `Stable`
- циклические и отсутствующие импорты диагностируются как `SC-MOD-001` - `Stable`
- публичные `fn`, `struct`, `label` и `tag` импортируются только напрямую - `Stable`
- `local fn/struct/label/tag` не экспортируются из файла - `Stable`
- коллизии публичных символов диагностируются как `SC-MOD-002` - `Stable`
- нарушение direct-import-only видимости диагностируется как `SC-MOD-003` - `Stable`
- квалификация `module.symbol`, где `module` - имя файла без `.skd`, работает для функций, типов структур и вариантов `ErrorCode` - `Stable`
- `import "./x.skd" as alias` - `Stable`; alias локален текущему файлу
- `[dependencies] name = "../local-package"` и `import "name/path/file.skd"` - `Experimental`
- package path confinement и неизвестные dependencies диагностируются как `SC-MOD-004` - `Experimental`

## Builtins: Text / List / Filesystem / I/O

- `len` - `Stable`
- `contains` - `Stable`
- `find` - `Stable`
- `slice` - `Stable`
- `concat` - `Stable`
- `replace`, `text_bytes`, `text_from_utf8` — `Experimental`, Unicode CLI; [контракт](internal/TEXT_UNICODE_REPLACE_BYTES_RU.md).
- `byte_len`, `split`, `join` и `symbol_text`/`symbol_code`/`symbol_from_text`/`symbol_from_code` — `Experimental`, Unicode CLI; [актуальный контракт](internal/TEXT_UNICODE_JOIN_SYMBOLS_RU.md).
- `fs.list` - `Stable`
- `fs.is_dir` - `Stable`
- `fs.join` - `Stable`
- `fs.working_directory()` - `Experimental`
  - возвращает `Path`; требует `on error`; не меняет рабочую директорию;
- `fs.executable_directory()` - `Experimental`
  - возвращает `Path`; требует `on error`; каталог исполняемого файла;
  - на target без понятия executable path уходит в `on error`;
- `fs.open(Path, FileMode)` - `Experimental`
  - возвращает owning `File` только через typed fallible declaration с `on error`;
  - режимы: `Read`, `Write`, `Append`, `ReadWrite`.
- `args` - `Stable`
- `output` - `Stable`
  - принимает 1+ значений `Int`, `Float`, `Bool`, `Char` и `Text`;
  - печатает их подряд без неявных разделителей и завершает одним переводом строки.
- `input` - `Stable`
- `read` - `Stable`
- `write` - `Stable`
- `File.read_all`, `File.write`, `File.close` - `Experimental`
  - синхронные fallible resource operations с обязательным `on error`;
  - owner автоматически закрывается на выходе из scope; явный `close` доступен только owner.

## Math core (`v1.1`)

- константы `PI`, `TAU`, `E`, `EPSILON` - `Stable`
- `abs`, `min`, `max`, `clamp` - `Stable`
- `floor`, `ceil`, `round` - `Stable`
- `sign`, `trunc`, `fract`, `lerp`, `inverse_lerp`, `remap`, `smoothstep` - `Stable`
- `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2`, `normalize_angle` - `Stable`
- `sqrt`, `root`, `is_nan`, `is_finite`, `is_infinite` - `Stable`
- `deg_to_rad`, `rad_to_deg`, `as_radians` - `Stable`

## Типы

- `Int` - `Stable`
- `Float` - `Stable`
- `Bool` / `bool` - `Stable`
- `Char` / `char` - `Stable`
- `File`, `FileMode` - `Experimental`
  - значения доступны через индексирование `Text` и ASCII literals;
  - поддержаны escapes `'\n'`, `'\r'`, `'\t'`, `'\0'`, `'\''`, `'\\'`;
  - Unicode, empty и multi-character literals отклоняются с `SC-PARSE-221`.
- `Text` - `Stable`
- `Path` - `Stable`
- контейнеры `List` - `Stable`
- fixed-width numeric families:

  - `i8`, `i16`, `i32`, `i64`
  - `u8`, `u16`, `u32`, `u64`
  - `f32`, `f64`
  - `Stable`
  - fixed-width integer literals проверяются по диапазону;
  - переменные разных integer widths/signedness не смешиваются неявно;
  - `as_i8..as_i64` и `as_u8..as_u64` принимают numeric input и выполняют
    checked conversion только в assignment-форме с `on error`; float должен
    быть finite, integral и попадать в target range;
  - `as_int` выполняет такую же checked conversion в целевой `Int` и проверяет
    диапазон ширины `Int` из `[numeric] int`;
  - `as_f32` выполняет checked narrowing через `on error`, `as_f64` — safe
    widening;
  - ordinary integer arithmetic checked и использует runtime `SC-RT-350`;
    explicit modulo arithmetic доступна как `wrapping_add/sub/mul/neg` только
    для fixed-width integers;
  - `f64` literals и math lowering сохраняют double precision;

## Контракт индексации

- `xs[i]` для `List` - `Stable`
- `t[i]` для `Text` - `Stable`
- чтение списка вне диапазона завершает выполнение с `SC-RT-351` в default Unicode backend
- `xs[i] = value` для именованного `List` - `Stable`; запись вне границ
  завершает выполнение с `SC-RT-351`, длина списка не меняется
- индекс текста вне диапазона завершает выполнение с `SC-RT-355`; результат допустимого индекса — Symbol
- `on error` на индексации не поддержан; ошибку не скрывает значение по умолчанию

## Стиль и канонические формы

- `iterate ... as ...` предпочтительнее `for ... in ...` - `Stable warning policy`
- `Bool` предпочтительнее `bool` - `Stable warning policy`
- `Char` предпочтительнее `char` - `Stable warning policy`

## Частично реализованное / переходное

- `Interrupt tick = interrupts.periodic(Duration)` - `Host + ESP-IDF MVP`
- `Interrupt pin = interrupts.gpio(Int, InterruptEdge.*, GpioPull.*)` -
  `ESP-IDF experimental`
- `on interrupt tick { ... }` - `Host + ESP-IDF MVP`
  - регистрация разрешена владельцу на top level;
  - handler допускает конечные scalar-вычисления и `Channel.try_send`;
  - blocking, allocation, I/O, task/resource management и обычные вызовы запрещены;
  - ESP-IDF реализует GPTimer и GPIO ISR; другие device IRQ backends planned.
- time/duration systems MVP - `Experimental / Runtime MVP`
  - nominal types `Time` и `Duration` проходят parser/semantic/C codegen;
  - integer literals `ns`, `us`, `ms`, `s`, `min`, `h` проверяются на overflow;
  - `now`, `elapsed`, `sleep`, `delay` работают через Win32/POSIX monotonic runtime;
  - разрешена только явная time/duration арифметика без смешивания с `Int/Float`;
  - `Time` и `Duration` value-safe для struct/List/Task/Channel;
  - ESP-IDF использует ESP Timer/FreeRTOS; wall-clock, `Timer` и fractional
    literals отложены;
  - полный контракт: [Время и длительности](time-duration.md).
- byte-size systems MVP - `Experimental / Runtime MVP`
  - nominal type `ByteSize` проходит parser/semantic/C codegen;
  - integer literals `b`, `kb`, `mb`, `gb`, `tb` используют бинарные множители и проверяются на overflow;
  - scalar `Int` operations, same-type ratios and comparisons работают без неявного numeric mixing;
  - `memory(...)` принимает `ByteSize` expression, а non-positive capacity отклоняется runtime;
  - `ByteSize` value-safe для struct/List/Task/Channel;
  - allocator policies, fractional units и dimensional algebra отложены;
  - полный контракт: [Размеры памяти](byte-size.md).
- angle math MVP - `Experimental / Runtime MVP`
  - nominal `Angle` хранится как `f32` radians;
  - integer/fractional literals `deg` и `rad` проверяются на finite value;
  - angle arithmetic, comparisons, limited scalar operations и value-safe boundaries реализованы;
  - `deg_to_rad`, inverse trigonometry и `atan2` возвращают `Angle`;
  - `sin/cos/tan` требуют `Angle`, `normalize_angle` возвращает `[-PI, PI)`;
  - dimensional algebra и fixed-point embedded representation отложены;
  - полный контракт: [Углы](angle.md).
- vector math MVP - `Experimental / Runtime MVP`
  - `Vec2`, `Vec3`, `Vec4` имеют `f32` components и точную structural-literal форму;
  - component access/assignment, same-dimension `+/-`, unary minus и scalar `*//` реализованы;
  - `dot`, `length`, `length_sq`, `normalize`, `distance`, `distance_sq` работают для всех трёх типов;
  - `cross` принимает только два `Vec3`, zero normalization возвращает zero vector;
  - векторы value-safe для struct/List/Task/Channel;
  - matrices, generic/SIMD vectors, swizzling и operator overloading отложены;
  - полный контракт: [Векторы](vectors.md).
- memory model MVP surface - `Experimental / Partial`
  - frontend принимает `Memory name = memory(size[, policies])`, `memory.child`,
    `memory.static`, `place in memory { ... } on error { ... }` и `memory.reset()`;
  - semantic layer проверяет базовые escape / use-after-clear правила только для dynamic payload (`Text`, `List`, и struct-значений с такими полями);
  - `Memory` считается capability/resource handle, а не обычным storable value type;
  - `allow grow` использует segmented chunks без перемещения старых allocations;
  - marker `allow drop` удалён; неявное удаление живых значений не является политикой Memory;
  - child-region получает fixed storage из активного parent, static-region
    требует literal capacity и разрешён только на program root;
  - C backend доводит весь bounded surface до `Skadi -> C -> native`.
- task/channel systems MVP - `Experimental / Runtime MVP`
  - parser принимает `Task`, `Task(T)`, `run worker(...)`, `wait task`, timed
    `wait task for Duration on error`, `stop task`, `stopping`, `Channel(T)`,
    `channel(N)`, blocking и timed Channel operations;
  - semantic layer проверяет task handle lifecycle, запрет `Task` как обычного value-type, task-context для `stopping` и value-safe channel messages;
  - игнорирование результата `run worker()` является hard error;
  - semantic pass требует `wait` на всех путях и проверяет task-safe boundary;
  - `Task = run void_fn(...)`, `Task(T) = run fn(...)`, `stop`, `stopping` и `wait` работают через Win32/pthread backend;
  - `stop` является кооперативным запросом и не отменяет обязательный `wait`;
  - bounded `Channel(T)` работает через blocking FIFO `send/receive` на Win32/pthread;
  - mutable `List`, Memory/capability и region-owned значения не являются value-safe сообщениями;
  - owner declaration внутри loop и `place in` запрещён ради deterministic cleanup;
  - owner может вызвать `close()`, после чего receiver дренирует очередь и
    обрабатывает исчерпание через `on error`;
  - `try_send` возвращает `Bool` и не блокирует producer;
  - `stop` пробуждает task, заблокированную в `send/receive`; cancellation
    обрабатывается через `on error` и не закрывает Channel;
  - `send_for(value, Duration)` и `receive_for(Duration)` требуют `on error`;
  - `wait task for Duration on error { ... }` выполняет path-sensitive timed
    join: success поглощает handle, timeout сохраняет его живым в handler;
  - `timed_out` доступен только в handler timed Channel/Task и не является lexer keyword;
  - `try_receive` и `select` отложены.
  - практические шаблоны и платформенный статус описаны в
    [руководстве по многопоточности](concurrency.md).
- Canvas v0 - `Experimental / Runtime MVP`
  - `Color` и `Rect` являются value-safe типами;
  - `color`, `color_hex`, мягкие цветовые алиасы и 16 `Color.terminal_*` констант реализованы;
  - `Canvas` является linear resource с software RGBA framebuffer;
  - `clear`, `pixel`, `line`, `rect`, `fill_rect`, `circle`, `fill_circle` и `checksum` проходят semantic/C runtime;
  - `Window` является отдельным linear resource, а `present` требует `edit Canvas`;
  - первый Window backend реализован для Win32; headless Canvas остаётся переносимым;
  - Win32 `window.input` даёт покадровый `Input` с `Key`, `MouseInput`, `MouseButton` и `ButtonState`;
  - ordered events, text input, text/images, transforms, `Matrix2D` и остальные оконные backend отложены;
  - полный контракт: [Canvas и Visual Core](canvas.md).
- formatter coverage - `Partial`
  - ориентирован на текущий рабочий слой `v1.1` и экспериментальные формы `v1.3`, где это безопасно;
  - уже пригоден для повседневной работы, но продолжает развиваться вместе с синтаксисом.

## Сознательно отложенное

- Git/registry dependencies, transitive resolver, lock-файл и re-export
- расширение Canvas: ordered events, text input, images, загружаемые fonts/shaping,
  transforms и дополнительные backends; встроенные bitmap text/measure_text реализованы
- systems additions track
- более строгая модель ошибок индексации
- async/background execution внутри TUI

## Примечание

Этот файл фиксирует текущий реализованный контракт, а не вечную финальную форму языка.
Для первого знакомства удобнее начинать с [Начало работы](getting-started.md).
Полная компактная матрица находится в
[быстрой справке по языку](language-quick-reference.md).
