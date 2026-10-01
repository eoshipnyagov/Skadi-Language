# Аудит поведения и известных дефектов

Дата: 2026-10-01. Первый проход: `70d3d03`; расширенный проход: `79735d2`.
Рабочая версия `1.2.0-rc.4`. Реестр содержит 31 открытый класс дефектов,
а не 31 различную сломанную программу: дополнительные варианты объединяются
под прежним ID.

Это внутренний документ разработки. В этом проходе меняются тесты и их
учёт, а не реализация языка. Слово «дефект» не означает, что установлено,
в каком коммите он появился: часть проблем могла существовать раньше.

## Что означает покрытие

Наличие теста parser или фрагмента ожидаемого C не доказывает правильность
исполняемой программы. `Y` в старой матрице означает наличие хотя бы одного
теста на соответствующем этапе, а не полноту поведения.

Для функции/метода нужны отдельные свидетельства:

| Уровень | Что проверяется |
|---|---|
| Recognition | Parser принимает поддерживаемую форму |
| Typing | Правильные типы принимаются, неправильные отвергаются с кодом |
| Lowering | Генерируется соответствующее понижение, включая зависимости runtime |
| Behavior | C собирается и результат выполнения совпадает с независимым ожиданием |
| Boundaries | Пустые значения, пределы, ошибки и восстановление |
| Lifetime | Выход из scope, сохранённые значения, владение и освобождение |
| Composition | Реальная цепочка форм/функций, а не только изолированный вызов |
| Sanitizer | Исполняемая проверка ASan/UBSan/TSan на поддерживаемом toolchain |

Нельзя считать последние четыре уровня покрытыми только потому, что есть
успешная сборка. Пропуск из-за отсутствующего C-компилятора или санитайзера
также не является подтверждением поведения.

## Новые активные наборы

| Набор | Исполняемые проверки и ограничения |
|---|---|
| `tests/builtin_contracts.rs` + `tests/support/builtin_cases.rs` | Все 86 включённых записей реестра: два наблюдения результата, неверная арность, неверные типы там, где есть типизированные аргументы; обычная сборка и `-O2` |
| `tests/composition_contracts.rs` | 17 scalar/specialized семейств List; push/index/pop, 160 операций с независимой Rust-моделью; стабильная сортировка 32 входных строк с Rust-оракулом; text boundaries, short-circuit, Task → List → Channel → vector/angle math; положительная проверка наблюдателя освобождений |
| `tests/method_contracts.rs` | Шесть рисующих примитивов Canvas с clipping/пустыми фигурами; clear/checksum; неверная арность/типы восьми Canvas-методов; все шесть Channel-методов с full/empty/timeout/drain; File append/read/write/close и wrong-mode; static/child Memory с clear/reuse/overflow |
| `tests/numeric_contracts.rs` | Восемь целочисленных конверсий: fractional/NaN/infinity и сохранение цели при ошибке; narrowing/range, runtime-коды arithmetic/bit/index failures; Vec2/Vec4 и IEEE domains |
| `tests/runtime_sanitizer_contracts.rs` | Input → Text List → scope exit → обмен → вывод под ASan/UBSan; поддержка флагов проверяется отдельно |
| `tests/audit_contracts.rs` + `tests/support/extended_cases.rs` | Владение/return/borrow/move и cleanup; typed/nominal containers; C Buffer и mixed-layout struct; исходная и отформатированная программы, ordinary и `-O2`; изолированные builtins на верхнем уровне и внутри функции |
| `tests/configured_numeric_audit.rs` | Исполняемые проверки `Int = i8/i16/i32/i64` вместе с fixed-width math и Duration |
| `tools/skadi-cli/tests/behavior_audit.rs` | Официальный CLI: single-file с пробелами, точная передача аргументов, diamond imports с локальными aliases, TOML entry с `#`, отказ rebuild без запуска старого бинарника; Windows Unicode filename отдельно в KR-028 |

В расширенном проходе каждая из 86 builtin-записей проверена отдельной
программой в двух контекстах. Семь сочетаний отнесены к KR-002/020; остальные
165 сочетаний входят в активную ordinary/`-O2` gate. Большой общий executable
не считается заменой изолированным проверкам.

Генеративный битовый набор содержит 48 пар для каждого из `i8/u8/i16/u16`,
по десять операций: 1920 результатов с независимым Rust-оракулом. Границы
`i32/u32/i64/u64` проверяются отдельно, но это не полный случайный перебор
64-bit пространства. Canvas проверяет 32 clipped rectangles относительно
независимо рассчитанного набора одиночных pixels.

Concurrency-набор проверяет пять producers при capacity 1/3/16 (уникальность
каждого из 200 сообщений и порядок каждого producer), пять consumers (сумма
и подтверждение каждого из 200 сообщений), закрытие с пятью waiters, 50 циклов stop/wait для receive и
send с проверкой пригодности канала после отмены, completed-before-stop.
Порядок планирования потоков и fairness не закрепляются. Это ограниченный
stress, не доказательство отсутствия races и не замена TSan.

Проверка полноты каталога сравнивается с самим `src/builtins.rs`, не с
поиском упоминаний имён в тестах. Новая включённая builtin-запись без
сценария делает этот тест красным. Это нижний порог, не доказательство
полноты всех перегрузок и областей значений.

Известные сломанные сочетания не подменены ожиданием неправильного результата.
Например, каталог запускает `args` на верхнем уровне, а запуск из функции
сохранён как KR-002; Text/Path pop находится в KR-014. Успешный обход этих
проблем не означает, что проблема закрыта. У color проверены два наблюдения
палитры, не все значения RGBA. У i64/u64 не закрыт полный literal range.

## Реестр открытых дефектов

Все приведённые симптомы подтверждены локально на Windows/GCC 15.2.
Тесты KR используют ожидаемое корректное поведение и намеренно падают
при явном запуске. Ни один из этих дефектов не исправлен в данном аудите.

| ID | Приоритет | Воспроизведение / ожидается | Наблюдение |
|---|---|---|---|
| KR-001 | Высокий | Вложенные `output(fs.is_dir(...))`, `output(fs.join(...))` собираются | Не включаются `sk_fs_is_dir/sk_fs_join`; C compilation failure |
| KR-002 | Высокий | `args()` внутри пользовательской функции | Генерируются недоступные в функции `argc/argv` |
| KR-003 | Высокий | `words[0] == words[1]` для одинакового текста; `words[0] == "cat"` | Сравниваются указатели вместо текста; `false` вместо `true` |
| KR-004 | Высокий | `is_nan(0.0)`, `is_finite(1.0)`, `is_infinite(1.0)` | Float literal становится C integer operand; MinGW завершается с `0xC000001D` |
| KR-005 | Высокий | Отрицательные fixed-width литералы сохраняют ширину; `i32 = -2147483648` допустим | i64 literal теряет ширину через platform Int; i32 MIN вместо успешного создания выдаёт `SC-RT-350` negation overflow |
| KR-006 | Средний | `i64` MIN и `u64` MAX как литералы | Parser отвергает представимые значения с `SC-PARSE-225` |
| KR-007 | Критический | Вернуть allocated `Text`, напрямую, внутри struct или через `Task(Text)` | Возвращённая аллокация освобождена; poisoning выдаёт `XXXXXX` вместо `hello` |
| KR-008 | Высокий | Owned Text переназначается на литерал, исходная аллокация освобождается | Остаётся одна потерянная аллокация |
| KR-009 | Средний | `new i8 List values = [-128, 127]` | Contextual typing отрицательного элемента отвергается как List(Int) |
| KR-010 | Высокий | `values.push(...)` через `edit Int List` | Генерируется `SkadiList**` вместо `SkadiList*`; C compilation failure |
| KR-011 | Критический | Struct с Text-полем из внутреннего scope сохраняется в List или через field assignment | Text-поле ссылается на освобождённую память; poisoning выдаёт `XXXXXX` |
| KR-012 | Высокий | 32 последовательных `pop() on error`, handlers продолжают выполнение | Parser заканчивает работу; frontend не завершается за 15 s; отдельный тестовый процесс принудительно остановлен |
| KR-013 | Средний | Верхнеуровневый bare `return` | Семантика принимает, C выдаёт `return;` в `int main`; GCC 15.2 отвергает |
| KR-014 | Высокий | Pop из Text/Path List в Text/Path binding | `const char**` передаётся в `char**`; GCC 15.2 отвергает |
| KR-015 | Средний | `new ByteSize size = 0b` | Конфликт с binary prefix; `SC-PARSE-225`; `0kb` работает |
| KR-016 | Средний | Печать Bool-результата `try_send`, `timed_out` или `output(wait Task(Bool))` | `1` вместо `true`; Bool-тип теряется в output lowering |
| KR-017 | Высокий | Checksum Canvas проходит через объявленную `Int`-переменную без изменения | 64-bit helper result сужается в host Int, сравнение даёт `false` |
| KR-018 | Высокий | Временный `concat` внутри выражения освобождается | Если text runtime уже включён, временная аллокация остаётся потерянной |
| KR-019 | Высокий | List внутри функции или цикла освобождает backing storage | Function return оставляет одну аллокацию; пять обычных итераций оставляют пять, выход через break также протекает |
| KR-020 | Высокий | Изолированные вложенные `find`, `slice`, `concat`, в main и пользовательской функции | Text runtime helpers не включаются; C compilation failure, смешанная программа маскирует проблему |
| KR-021 | Высокий | `f64 literal = 100000000000000000000.0` совпадает с `10.0 ^ 20.0` в f64 | Генерируется oversized C integer literal, значение отличается |
| KR-022 | Средний | Допустимое имя Skadi `unsigned` или функция `send` | Имена не отделяются от C namespace: C keyword, а на Windows функция Winsock; C compilation failure |
| KR-023 | Критический | `new Int List copied = original`; допустимое индексное изменение, штатный выход | Shallow backing storage получает двух освобождающих owners; обычный, не инструментированный executable завершается `0xC0000374` на Windows |
| KR-024 | Критический | Worker отправляет struct с allocated Text через Channel, завершается, consumer читает поле | Поле сообщения содержит освобождённый Text; poisoning выдаёт `XXXXXX` вместо `hello` |
| KR-025 | Высокий | `label/tag List`: создание, индексная запись и pop | Frontend и codegen support check принимают; не генерируются `SkadiList_Status/Direction` и методы; C compilation failure |
| KR-026 | Высокий | `Channel(label/tag)` между task и main | Не генерируются nominal send/receive helper specializations; C compilation failure |
| KR-027 | Средний | f64 `-0.0` сохраняет IEEE sign; `1.0 / negative_zero < 0.0` | Литерал становится C integer `-0`, знак исчезает; сравнение выдаёт `false` |
| KR-028 | Высокий | `skadi-cli quick-run` читает существующий файл с кириллицей в имени | Windows/GCC на текущем host: `read` выдаёт пустой Text; ASCII имя работает. UTF-8 filename compatibility не обеспечена |
| KR-029 | Высокий | Heap Text освобождается при `break`/`continue` из цикла | Break оставляет одну аллокацию, пять continue оставляют пять; обычное завершение тех же Text scopes проходит положительный контроль |
| KR-030 | Высокий | Настроенный `Int = i8/i16/i32` принимает свой минимальный отрицательный literal | Frontend принимает, но codegen support выдаёт `SC-CG-302` для положительной magnitude 128/32768/2147483648, не учитывая unary minus |
| KR-031 | Критический | Присваивание Text из внутреннего scope во внешний Text binding сохраняет действительное значение | Inner scope освобождает allocation; обычное `saved = text` оставляет dangling pointer; poisoning выдаёт `XXXXXX` |

KR-023 не задаёт решение, должны ли списки копироваться глубоко, разделять
хранилище или требовать явной передачи. Дефект здесь — crash для принятой
программы, независимо от будущего выбора aliasing-контракта. Mutation List
через unmarked value parameter также наблюдалась; требование deep-copy не
выдумывается тестом. Это отдельная неясность контракта, не дополнительный KR.

Есть также рассогласование описания closed resources: общий ownership guide
разрешает обработать `closed/maybe closed` через `on error`, а
`tests/file_resource_model.rs::closed_file_cannot_be_used_again` закрепляет
статический отказ `File.read_all` после `close` даже с handler. В этом проходе
не выбирается новая политика и не переписываются существующие правила.
Перед исправлениями нужно уточнить, является ли File намеренным исключением
или общее описание обещает больше текущей реализации.

KR-028 подтверждён только на текущем Windows host. POSIX или Windows с UTF-8
ACP может не воспроизводить его; причина связывается с narrow-path native
I/O, но полный разбор кодировок и всех fs-операций пока не проведён.
Culture ANSI code page локально равна 1251; это не измерение ACP процесса C.
Сбой чтения произошёл после успешной CLI/C-сборки, а не при загрузке .skd.

KR-012 демонстрирует нарушение разумного времени проверки. Экспоненциальное
размножение путей подозревается по структуре анализатора; точный профиль
сложности в данном проходе не измерялся.

KR-008/018/019 измеряются наблюдателем Skadi heap allocations в тестовом C.
Он не является универсальным leak detector: не учитывает все native malloc,
окна, внешние библиотеки и утечки при аварийном завершении. Его положительный
контроль подтверждает, что штатная очистка top-level List и Text не даёт
ложного срабатывания. Poisoning освобождённого текста не заменяет ASan.

## Как повторять

```sh
cargo test --test builtin_contracts --test composition_contracts --test method_contracts --test numeric_contracts
cargo test --test runtime_sanitizer_contracts -- --nocapture
cargo test --test known_regressions -- --ignored --nocapture
cargo test --test audit_contracts --test configured_numeric_audit
cargo test -p skadi-cli --test behavior_audit
cargo test -p skadi-cli --test behavior_audit kr028 -- --ignored --nocapture
cargo test --test configured_numeric_audit kr030 -- --ignored --nocapture
```

Команды известных KR сейчас должны завершаться с ошибкой на воспроизводящем
host: это список
неисправленных дефектов, а не обязательная зелёная release gate.
Для конкретного дефекта: `cargo test --test known_regressions kr007 -- --ignored --nocapture`.

`SKADI_REQUIRE_NATIVE_TESTS=1` запрещает пропуск при отсутствии C-компилятора.
`CC` выбирает конкретный GCC/Clang-совместимый driver без дополнительных
аргументов. `SKADI_REQUIRE_ASAN=1` запрещает пропуск при отсутствии
ASan/UBSan. CI запускает активные контракты на Windows/Linux/macOS и требует
санитайзерный контракт на Ubuntu. Обязательная native gate не запускает KR
как будто они уже исправлены.

## Локальный статус и оставшиеся пробелы

Повторный полный `cargo test --workspace --quiet`, `cargo fmt --all -- --check`,
`cargo clippy --workspace --all-targets -- -D warnings` и strict HTML build
прошли. Явный KR-запуск воспроизводит 36 падений в core-наборе и по одному
в CLI и configured-Int наборах: 38 тестов, 31 уникальный ID. Эти тесты
намеренно отделены от положительных gates; ошибки не исправлены.
Изменений в `src` или `tools/skadi-cli/src` нет.
Docs consistency всё ещё сообщает про отсутствие site route у
`SKADI_TUTORIAL_RU.md` в соседнем незавершённом tutorial draft; это не
исправлялось в аудите.

- Ordinary и `-O2` проходы выполнены локально на Windows/GCC.
- Локальный MinGW не содержит `libasan/libubsan`; sanitizer не выполнен.
- Ubuntu в WSL установлен, но запуск заблокирован
  `HCS_E_HYPERV_NOT_INSTALLED`: виртуализация выключена. Настройки машины
  не менялись; локальные Linux/ASan/TSan результаты не заявляются.
- POSIX/macOS и новые CI jobs должны подтвердиться отдельно, локальное
  исполнение на Windows не считается кроссплатформенным доказательством.
- Window/is_open/present/close и Input/key/Mouse/button имеют существующие
  frontend/shape/input-state проверки в `tests/canvas_model.rs`; это не
  новая полная интерактивная приёмка окон и реального пользовательского ввода.
- Interrupt/RTOS, external resources/C ABI, modules и CLI имеют существующие
  специализированные наборы. Все их сочетания с новым каталогом не перебраны.
- Полные signed/unsigned границы каждого оператора, allocator failure
  injection, concurrent stress schedules, task ownership combinations,
  embedded hardware и MSVC-only исполняемая проверка остаются отдельной работой.
- Положительные проверки возвращённого Text из элемента function-local List
  не доказывают его cleanup: KR-019 может маскировать lifetime-проблему утечкой.
- Scalar math, normalized Angle и mixed f64 проверяются с точностью своего
  типа. `Angle` хранит f32: слишком строгий epsilon и ошибочно ожидаемый
  диапазон `0..TAU` не были записаны как дефекты.

Закрывать KR следует после исправления: снять `ignore`, сохранить корректное
ожидание, провести обычный/оптимизированный/sanitizer проход, обновить этот
реестр. Нельзя просто удалить reproducer или закрепить ошибочный результат.
