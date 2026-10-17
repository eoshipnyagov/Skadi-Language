# Аудит поведения и известных дефектов

Дата: 2026-10-02. Первый проход: `70d3d03`; расширенный проход: `79735d2`;
проход отказов и workflow: `366144b`; арифметика и startup: `e58712f`.
Это базовые коммиты перед проходами.
Рабочая версия `1.2.0-rc.4`. Зарегистрированы 49 классов дефектов:
KR-001..KR-047 закрыты; KR-042 исправлен scoped Text read guards.
Проверочный проход 2026-10-09 зарегистрировал открытые KR-048 и KR-049.
Checkpoint 2026-10-12 закрывает KR-049 через hypotf/scaled normalization в shared
vector runtime; active regression — unicode_vector_sources. Последующий checkpoint
закрывает KR-048 frontend-анализом эффектов очистки: active regression —
memory_clear_effects, включая исходный и Unicode routes.
Расширенный type-cost проход 2026-10-08 зарегистрировал KR-043..KR-045;
последующий fix checkpoint закрыл их и выявил KR-046, затем исправленный.
Это не доказательство отсутствия других ошибок: дополнительные варианты объединяются
под прежним ID.

Это внутренний документ разработки. Первоначальные проходы меняли тесты и их
учёт, а не реализацию языка; последующий пакет исправлений описан отдельно ниже.
Слово «дефект» не означает, что установлено,
в каком коммите он появился: часть проблем могла существовать раньше.

Последующий [санитайзерный прогон](sanitizer-audit.md) выполнен в работающем
WSL: ASan/UBSan подтвердили проблемы памяти, TSan-наборы прошли. Это уточняет
прежние локальные ограничения. Закрытые дефекты перечислены ниже;
исходные результаты sanitizer audit сохранены как история проверки.

## Что означает покрытие

Наличие теста parser или фрагмента ожидаемого C не доказывает правильность
исполняемой программы. `Y` в старой матрице означает наличие хотя бы одного
теста на соответствующем этапе, а не полноту поведения.

Для функции/метода нужны отдельные свидетельства:

| Уровень | Что проверяется |
|---|---|
| **KR-041** | Checked numeric conversion поддерживает fallible declaration через тот же range-check lowering, что и assignment; handler terminating, binding доступен только после успеха |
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
| `tests/fault_contracts.rs` + `tests/support/fault_cases.rs` | 13 активных сценариев управляемого отказа/частичного I/O, исходный и formatted текст, ordinary/`-O2`, с cleanup observer и без него; indexed Text OOM возвращён в активный набор |
| `tests/workflow_audit.rs` | File move/early return/return error и nested struct borrows с cleanup observer; mixed MPMC, close/stop; отдельно компилируемая C translation unit и partial external failure |
| `tests/arithmetic_audit.rs` + `tests/support/arithmetic_cases.rs` | 1728 независимых i128-ожиданий для всех восьми fixed-width типов; native result либо coded range/domain failure; исходный ordinary и formatted `-O2` |
| `tests/startup_fault_audit.rs` | Task context/launch/native creation и Channel owner/buffer failures: coded exit, отсутствие запуска worker, баланс выделений в отказавшем construction |
| `tests/scalar_composition_audit.rs` | Duration/ByteSize signed extrema, truncating division и overflow; single-evaluation math arguments; исправленные KR-035/036/037/038 |
| `tests/release_fix_contracts.rs` | Float literal shape/precision/sign; bare return Desktop/ESP-IDF; Text/Path pop и empty recovery; независимые/nested place scopes; abs extrema всех signed/configured widths и unsigned identity; edit List push/pop/forwarding; исходный/formatted текст, ordinary/`-O2`, строгие pointer/return проверки C |
| `tools/skadi-cli/tests/behavior_audit.rs` | Официальный CLI: single-file с пробелами, точная передача аргументов, diamond aliases, TOML entry с `#`, Unicode project directory; восстановление после cyclic/missing imports, missing compiler, link failure и frontend failure без запуска старого бинарника; Windows Unicode runtime filename отдельно в KR-028 |

В расширенном проходе каждая из 86 builtin-записей проверена отдельной
программой в двух контекстах. Первоначально семь сочетаний были отнесены к
KR-002/020; после исправлений все 172 сочетания входят в активную ordinary/`-O2` gate. Большой общий executable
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

Дополнительный MPMC-набор запускает три producers и три consumers одновременно
при capacity 1/3/16. Проверяются все 180 уникальных сообщений, а не только сумма.
Close/stop-набор повторяет 30 циклов: допустимы closed либо stopping; timeout
и зависание недопустимы. Handshake подтверждает вход worker в функцию, но
не точный момент блокировки: фиксированный порядок гонки не предполагается.

## Управляемые отказы

Fault injection изменяет только копию сгенерированного C в временной
директории теста. Runtime исходники не меняются. Одноразовый отказ задаётся
перед конкретной операцией через тестовую external function. Ожидаемый
`audit_hits() == 1` не позволяет считать тест успешным, если отказ не случился.

- Отказ calloc для growth chunk и malloc для его buffer после успешной
  первой аллокации; clear и повторное использование региона.
- Восстановление активного parent после отказа во вложенном growing region;
  ранее созданный parent Text остаётся читаемым.
- Неудачный realloc heap List внутри `place in`: прежние len/data сохраняются,
  следующий push после handler работает.
- Неудачный growth при snapshot Text List: trailing handler, clear, новый список.
- File.read_all: отказ Text allocation и частичный fread с error indication;
  terminating handler во вспомогательной функции и повторное чтение владельцем.
- File.write: короткий fwrite и ошибка fflush; handler и следующая операция.
- File.close: ошибка fclose видна handler.
- Короткий fwrite простого `write`: частично записанный файл. Исторический
  reference backend возвращает ненулевой статус; default Unicode backend
  вызывает on error (tests/unicode_write_contracts.rs, включая fclose failure).

Partial I/O не считается атомарным: handler не обязан отменять уже записанные
байты. External danger с `edit Buffer(u16)` проверяется тем же принципом:
изменённый до ошибки первый элемент остаётся изменённым, остальные сохранены.

Наблюдатель считает malloc/calloc/realloc/free и fopen/fclose, видимые из
инструментированной translation unit, и проверяет баланс при штатном выходе.
Положительные проверки File move и return/return error используют тот же
наблюдатель без включения отказа (`hits == 0`). Это не адресный leak detector:
внутренние выделения libc, allocator другой библиотеки, native thread handles
и memory safety санитайзеров он не охватывает. Наблюдатель однопоточный и не
используется в concurrency-наборах.

Read error моделируется парой fread/ferror; следующий read снимает тестовый
одноразовый error flag. Не проверены реальные errno, clearerr и постоянный
отказ устройства. Fclose hook действительно закрывает дескриптор, но
возвращает EOF: это модель delayed close error, не симуляция заполненного диска.
Тесты не заполняют диск, не меняют права пользователя или глобальный allocator.

До исправлений KR-032 проверялся ordinary/`-O2`, до и после format. KR-033
дополнительно воспроизводился без cleanup observer (runtime exit 1) и вообще
без injection: обычный `memory.static(256b)` с длинным индексным Text assignment
также обходил handler. Остаток allocation при аварийном exit не объявлялся
самостоятельным новым leak-дефектом. Оба дефекта теперь закрыты; эти сценарии
сохранены в активных проверках.

## Арифметические границы и startup

Матрица использует семь signed boundary values и пять unsigned values:
весь их Cartesian product для `+`, `-`, `*`, `div`, `mod`, а также степени
с показателями -1/0/1/2/3 (для unsigned без -1) и signed negation. Итог:
1728 случаев, каждый исполняется в ordinary и formatted `-O2` сборках.
Правильный результат проверяется сравнением с независимым Rust i128 oracle;
непредставимый результат, нулевой делитель и отрицательная целая степень
должны завершиться с exit 1 и `SC-RT-350`. Signed MIN mod -1 даёт 0.

Операнды и ожидаемое значение подаются через небольшие C ABI getters,
читающие десятичные аргументы запуска. Они не выполняют тестируемую арифметику.
Это позволяет проверить i64 MIN/u64 MAX независимо от уже известных
literal-проблем KR-005/006. Матрица не является проверкой всех literals,
смешанных типов, `%`/`/` aliases, `++/--`, float или случайных значений.

Каждая C-программа содержит один небольшой `when` с типизированными
constant i32 selectors. Длинный dispatch через обычные `if` проявил KR-012:
отдельный минимальный reproducer из 32 if также завершается по таймауту после
успешного parse. Этот провал не скрыт переходом test driver на `when`.
Когда frontend нагрузка выросла, остановлены только собственные тестовые
процессы; production код не менялся.

Для startup hooks вводятся до native runtime, а не только до Memory runtime:
Task/Channel definitions генерируются раньше Memory. Проверяются пять отказов:
Task context malloc, launch malloc, CreateThread/pthread_create return failure,
Channel owner calloc и buffer calloc. Worker не запускается ни в одном случае;
наблюдатель проверяет один refusal и нулевой остаток видимых heap allocations.
До запуска worker счётчики остаются однопоточными. Native failure подменяет
конкретный вызов в тестовом C, не системную библиотеку машины. Internal malloc
libc, mutex/condition handles и реальные системные лимиты этим не проверяются.

Duration/ByteSize проверены около signed i64 границ, с отрицательными
промежуточными значениями, division к нулю и runtime overflow. Для min/max/
clamp/sign аргумент-функция с `edit`-счётчиком вызывается ровно один раз.

Проверка полноты каталога сравнивается с самим `src/builtins.rs`, не с
поиском упоминаний имён в тестах. Новая включённая builtin-запись без
сценария делает этот тест красным. Это нижний порог, не доказательство
полноты всех перегрузок и областей значений.

Известные сломанные сочетания не подменены ожиданием неправильного результата.
Например, запуск `args` из функции был сохранён как KR-002; теперь он, как и
Text/Path pop (бывший KR-014), включён в активный набор. Закрытие этих конкретных
случаев не доказывает полного покрытия. У color проверены два наблюдения
палитры, не все значения RGBA. У i64/u64 не закрыт полный literal range.

## Реестр открытых дефектов {#defect-registry}

Исторические базовые симптомы подтверждены локально на Windows/GCC 15.2;
POSIX-вариант namespace collision дополнительно подтверждён в WSL/GCC 12.
Тесты KR используют ожидаемое корректное поведение и намеренно падают
при явном запуске. Ни один из этих дефектов не исправлен в данном аудите.

На предыдущем checkpoint 2026-10-07 открытых зарегистрированных дефектов не было.
Последующий List reclamation audit выявил KR-042, исправленный следующим проходом:

| ID | Критичность | Подтверждённый сценарий / статус |
|---|---|---|
| **KR-042** | Закрыт; исходно высокая, memory safety | Scoped read guards сохраняют raw Text argument до безопасной expression boundary при замене whole List/heap Text owner. Оба reproducers активны и проходят ASan/UBSan. |
| **KR-043** | Закрыт; исходно средняя, build failure | Expected-type lowering типизирует struct field/function/method и Canvas Vec2 literals. Repro: `repros/struct-field-literal.skd`, `repros/canvas-inline-vector.skd`; оба входят в активные contract tests. |
| **KR-044** | Закрыт; исходно средняя, rendering correctness | Rect corners/degenerate edges и circle axes/diagonals смешиваются один раз. Repro: `repros/canvas-alpha-overdraw.skd`; проверяются RGB, coverage и O0/O2. |
| **KR-045** | Закрыт; исходно высокая, undefined behavior | Consumed raster coordinates/radii ограничены finite диапазоном -2147483647..2147483647 до casts. Geometry arithmetic помещается в int64_t. Оба reproducers дают SC-RT-330, без sanitizer UB. |
| **KR-046** | Закрыт; исходно средняя, build failure | Method prototypes предшествуют вызовам, borrowed receiver передаётся напрямую. Shared receiver effects обеспечивают const-correct signatures и отклоняют mutable methods через view/constant. Repro: `repros/borrowed-struct-method.skd` активен в borrowed_method_contracts. |
| **KR-047** | Закрыт; исходно высокая, undefined behavior | Direct len default NULL element Text List вызывал strlen(NULL), подтверждённый GCC12 UBSan. Len и contains теперь используют safe query helpers; invalid slot metadata даёт 0 без header probe. Repro: `repros/text-list-missing-length.skd` активен в text_metadata_contracts. |
| **KR-048** | Закрыт; исходно высокая, memory safety | Interprocedural clear effects инвалидируют caller values и запрещают очистку активных placements. Active suite `memory_clear_effects` покрывает оба исходных repro, forwarding/recursion/methods, factory temporaries, recovery, aliases и повторение циклов; легальный clear/reuse проверен O0/O2. Исходные ignored audit repro также явно перепроверены и зелёные. |
| **KR-049** | Закрыт; исходно средняя, numerical correctness | Hypotf length и scaled normalization сохраняют направление конечных больших/малых Vec2/3/4. Active O0/O2 + ASan/UBSan regression в unicode_vector_sources; старый explicit numeric_range_audit repro тоже зелёный. Length_sq/dot сохраняют IEEE f32 policy. |

После checkpoint 2026-10-12 KR-001..KR-049 закрыты. Подробная исходная методика, counters и compiler/version:
[расширенный аудит стоимости типов](TYPE_COST_AUDIT_RU.md#extended-2026-10-08).
В измерительном проходе исправления не делались; последующий fix checkpoint
описан в конце документа.
Это не доказательство полноты поиска ошибок;
bounded interprocedural Memory.clear теперь проверяется статически, но полный
borrow alias analysis по-прежнему не заявляется.
[Контракт текущей проверки](internal/MEMORY_CLEAR_EFFECTS_RU.md).

Проверочный проход 2026-10-09: `4962b7c`, Windows/GCC 15.2 и WSL/GCC 12.3.
119 existing native tests, 4 новых positive/negative lifecycle tests, 120 выбранных
ASan/UBSan tests и 48 tests существующего TSan script прошли. Новые lifecycle
tests отдельно прошли TSan; дополнительный retry-send delivery прогнан на Native,
ASan и TSan. Эти successful suites не включают явные failing repro runs: KR-048
на момент аудита давал два failed ignored safety tests, KR-049 — один failed ignored numeric test.
Это ожидание правильного поведения, а не закрепление текущего дефекта.

Сводка и ограничения:
[проверочный/lifecycle проход](TYPE_COST_AUDIT_RU.md#lifecycle-2026-10-09).
Для KR-048 недостаточно только запретить clear активного региона: второй repro
вызывает clear вне placement, после region-returning factory. Приёмка требует
reject/invalidation в caller либо controlled failure до invalid access в обоих
вариантах; проверять также aliases/child, OOM и cleanup. Для KR-049 нужен stable
norm/normalization (scaled arithmetic/hypot) или явно ограниченный и проверяемый
домен; f32 overflow `length_sq` сам по себе не обязан считаться ошибкой.

Подробности и варианты решения:
[List snapshot reclamation audit](LIST_SNAPSHOT_RECLAMATION_AUDIT_RU.md).
Это correctness-дефект, не только стоимость retained history COST-04.

## Закрытые дефекты

Дата: 2026-10-02. Все девять дефектов сложности 1 закрыты, затем исправлен
KR-010 из группы повреждений памяти. Прежние reproducers больше не ignored:
они выполняются в обычном `cargo test`. ID не перенумеровываются.

| Закрытый ID | Исправление |
|---|---|
| **KR-042** | Text/Path value arguments защищены scoped stack records; heap release переносится на окончание последнего активного чтения. Guards охватывают методы, sibling evaluation, finite struct fields, Text/Path iteration и error unwind; без eager payload-copy и tracing GC |
| **KR-007** | Copyable struct владеет Text/Path snapshots, включая конечные вложенные struct; return и Task results передают owner, value parameters копируются |
| **KR-011** | Field assignment использует allocator структуры и сохраняет payload до освобождения старого; copies/pop/iteration не разделяют освобождающий owner |
| **KR-018** | Owned expression results имеют statement/condition cleanup с stack bookkeeping; nested calls, short-circuit, List/struct results, return и error unwinding сохраняют время жизни |
| **KR-024** | Channel копирует Text/Path/struct payload в heap до enqueue; failed send освобождает snapshot, receive передаёт owner, destroy освобождает непрочитанные сообщения |
| **KR-008** | Text/Path binding хранит изменяемый owner descriptor: замена литералом освобождает прежнюю heap allocation, не читая header литерала; value/edit параметры и fallible results используют тот же протокол |
| **KR-031** | Text/Path assignment сохраняет независимый snapshot до освобождения старого значения, в allocator назначения; выход из source scope/Memory.clear больше не оставляет dangling binding |
| **KR-004** | Float literal остаётся C floating operand; numeric integer arguments классификаторов явно преобразуются в double, без повторного вычисления |
| **KR-013** | Bare return в desktop main возвращает 0; ESP-IDF app_main сохраняет void return |
| **KR-014** | Text/Path pop принимает `const char**` без несовместимого cast |
| **KR-021** | Большой целый по значению f64 literal не становится oversized C integer |
| **KR-027** | Floating zero сохраняет знак IEEE 754 |
| **KR-032** | Builtin write проверяет fclose независимо от результата fwrite |
| **KR-034** | Place body/handler и независимые placement blocks имеют реальные C scopes |
| **KR-037** | Each when получает уникальный temporary ID, независимый от глубины блока |
| **KR-038** | Integer abs сохраняет ширину; signed MIN завершает выполнение с SC-RT-350; unsigned abs сохраняет значение |
| **KR-010** | Push/pop используют borrowed List pointer напрямую; borrowed pop target также не получает лишний уровень адресации |
| **KR-003** | Отдельный последующий фикс: индексные Text/Path сравниваются по содержимому; null fallback не передаётся в strcmp; индексы вычисляются однократно |
| **KR-001** | Общий обход statement/expression обнаруживает вложенные fs.list/is_dir/join, включая методы и условия |
| **KR-002** | Args читает аргументы процесса, сохранённые в main; функции, методы и workers больше не используют чужие локальные argc/argv |
| **KR-020** | Contains/find/slice/concat включают text runtime по вызову, без необходимости объявлять дополнительную Text-переменную |
| **KR-016** | Output сохраняет Bool для Channel.try_send, timed_out/stopping и результата Task(Bool), включая multipart output |
| **KR-035** | When сохраняет Float/f64 и fixed-width тип subject; выражение вычисляется однократно |
| **KR-036** | Unsigned output использует uint64_t helper, в том числе для fields/indexes/functions/workers, math и wrapping вызовов |
| **KR-012** | Анализ lifecycle Task объединяет только полностью совпадающие состояния, не перечисляя одинаковые истории ветвления |
| **KR-005** | Представимые отрицательные integer constants понижаются целиком, без промежуточного platform Int negation |
| **KR-009** | Контекстное типизирование fixed-width List распознаёт отрицательные integer constants и проверяет диапазон |
| **KR-015** | 0b распознаётся как нулевой ByteSize; 0b1010 остаётся двоичным integer literal |
| **KR-030** | Проверка configured Int учитывает знак литерала; минимумы i8/i16/i32 собираются и выполняются |
| **KR-025** | Label/tag List получают C-specializations; nominal type сохраняется при разборе объявления контейнера |
| **KR-026** | Channel(label/tag) получает typed send/receive wrappers; общая модель хранения не меняется |
| **KR-028** | Read/write/fs.open используют UTF-8 paths через Windows wide fopen; POSIX сохраняет обычный fopen |
| **KR-029** | Break/continue освобождают инициализированные локальные owners до границы текущего цикла; выход из вложенных place восстанавливает регион, цикл внутри place сохраняет его |
| **KR-033** | Text/Path indexed setter сообщает OOM без изменения списка; placement handler и явный danger handler могут обработать отказ; infallible helper propagates failure между операторами |
| **KR-006** | Parser хранит полный i64/u64 диапазон; semantic target bounds остаются обязательными; C lowering использует INT64_MIN/UINT64_C без переполнения промежуточного signed literal |
| **KR-017** | Canvas checksum возвращает настоящий настроенный Int, включая i8/i16/i32/i64; сумма ограничена его неотрицательным диапазоном |
| **KR-022** | Внутренние функции получают отдельный C namespace; C keywords и служебные binding/field/type names экранируются; external ABI names и исходные debug names сохраняются |
| **KR-019** | Локальные List регистрируются в lexical cleanup; ordinary/return/error/loop exits освобождают backing storage и Text snapshots, возвращаемый локальный owner передаёт хранилище вызывающему коду |
| **KR-039** | Automatic cleanup после Memory.clear не читает освобождённые growth chunks: Text provenance фиксируется до clear, region-owned List не обходит уничтоженный snapshot payload |
| **KR-023** | Принят и реализован value-copy контракт List: независимые backing storage и Text/Path payload, copy-by-value parameters, allocator-preserving atomic replacement, ownership transfer для return/fresh results |
| **KR-040** | Контракты происхождения результатов функций/методов проходят через Memory arguments и forwarding; зависимости от нескольких регионов сохраняются, clear инвалидирует прежние значения даже после reuse |

`runtime_dependency_contracts` проверяет три последних исправления отдельно
и вместе: main/function/method, trailing recovery/when expressions, повторный
args, пустой список аргументов, пробелы и пустой аргумент, worker и сохранённый
SC-CG-303 для ESP-IDF. Тесты используют исходный/formatted текст и ordinary/`-O2`.
Санитайзерные native сценарии размещают временные значения в явном Memory:
это штатный пользовательский путь, не отключение LeakSanitizer и не исправление
отдельных heap temporary/local List утечек KR-018/019.

После этого пакета `cargo test --workspace --quiet --no-fail-fast` на Windows
дал **645 passed, 0 failed, 32 ignored**; `cargo fmt --all -- --check` и
`cargo clippy --workspace --all-targets -- -D warnings` прошли.
Ignored-тесты не считаются подтверждением правильного поведения.

В последующем немеморийном проходе добавлен `scalar_fix_contracts`: восемь
проверок typed output/when, Task flow, negative constants, ByteSize, nominal
containers и Unicode file paths. Native сценарии запускаются в исходном/formatted
виде и ordinary/`-O2`; отдельные отрицательные проверки закрепляют диапазоны,
nominal mismatch и неверный lifecycle Task. Исходные KR reproducers возвращены
в активный набор; runtime ownership/cleanup механизм в этом проходе не менялся.

KR-003 дополнительно проверяется в `release_fix_contracts`: equality/inequality,
literal с обеих сторон, empty Text, view List, Char/Int контроль и out-of-range
нулевой fallback. Для fallback сохранено сравнение нулевых значений между
собой, а не новая политика превращения отсутствующего элемента в пустой Text.

2026-10-05: `loop_cleanup_contracts` закрепляет десять проверок lexical cleanup:
while/iterate/loop, вложенные циклы и when, inferred Text, File/Canvas/Memory,
обработчик fallible call, вложенные place и три workers. Исходный и formatted
текст проверяются ordinary/`-O2`, с allocation/file observers и без них.
KR-029 возвращён в активный набор, включая два исходных reproducer-сценария.
Cleanup выполняется в обратном порядке объявления; внешний owner не затрагивается.
Ограничения на owning Channel внутри цикла и выход из handler fallible declaration
не смягчены. Backing storage локального List этим исправлением не управляется.

Windows file observer теперь учитывает `_wfopen`, а отдельный positive control
намеренно пропускает fclose и подтверждает обнаружение одной утечки файла.
Четыре codegen shape assertions синхронизированы с уже исправленным lowering
отрицательных литералов; runtime-ожидания не ослаблены.

Windows workspace-прогон охватил 696 тестов: **677 passed / 2 failed / 17 ignored**.
Два падения: встроенный до обновления документа снимок открытого реестра и
старый shape assertion для отрицательного индекса в `edge_matrix`.
После синхронизации повторные `builtin_contracts` (5), `edge_matrix` (9) и
`known_regressions` (24 passed / 17 ignored) прошли; extended catalog inventory
также прошёл отдельно. Итого все 679 активных тестов проверены с учётом
повторных запусков, но исходный полный запуск сам по себе не был зелёным.
Fmt, Clippy с `-D warnings`, ASan/UBSan и TSan целевого cleanup-набора прошли.
Docs consistency сохраняет прежнюю ошибку маршрута `SKADI_TUTORIAL_RU.md`;
работа над учебником этим checkpoint не изменяется.

Следующий приоритет: единый ownership/lifetime проход для Text, содержащих
Text структур и List: KR-007/008/011/018/019/023/024/031. В частности,
KR-008 нельзя исправлять простым free старого указателя: сначала нужно
учесть алиасы, RHS с самоссылкой, переназначение через edit и выходы из scope.
KR-023 не требует выбора новой copy policy без отдельного решения.

2026-10-05, следующий checkpoint: KR-033 закрыт. `indexed_text_failure_contracts`
содержит десять проверок: fixed/growing regions, injected allocation failure,
атомарность snapshot и retry, OOM при подготовке индекса/RHS, single evaluation,
edit forwarding и return-call forwarding,
вложенные placements, danger recovery, move-parameter cleanup и Task join boundary.
Оба исходных KR-033 reproducer-теста больше не ignored. Bounds error SC-RT-351
остаётся fatal, не превращается в memory error. Region escape проверки не ослаблены.

При отказе внутри infallible функции pending region failure останавливает
следующие операторы и передаётся вызывающему placement. Danger функция переводит
его в ненулевой status; обработчик вызова может восстановиться без повторного
срабатывания placement handler. Это не rollback и не неявное исключение внутри
выражения: ошибка проверяется между операторами, как текущая placement boundary.
Локальные owners и move-параметры освобождаются перед таким возвратом.

Если в покидаемой функции есть started/unjoined Task, вместо небезопасного
освобождения его окружения выдаётся SC-RT-303. После wait recovery доступна.
Неявная отмена/ожидание workers не вводится; функция с незавершённым Task
не получает обещания автоматического exception unwinding.

KR-007 не исправлен этим проходом. Его полноценный фикс должен согласовать
возвращаемый payload и cleanup вызывающего кода, включая struct и Task;
просто пропустить free в функции недостаточно и создаёт утечку.

В checkpoint KR-033 WSL-прогон дополнительно подтвердил POSIX-вариант KR-022:
функция `index` конфликтовала с libc string header. Тогда он был сохранён как
Linux-only ignored reproducer, не новый ID; namespace lowering тем checkpoint
не менялся. Последующий namespace-проход вернул его в активные тесты. Рабочий fixture
проверки single evaluation использует нейтральное имя `choose_index`.

Финальный Windows `cargo test --workspace --quiet --no-fail-fast` после этого
checkpoint прошёл: **691 passed / 0 failed / 15 ignored**, 706 Rust-тестов всего.
Последняя правка `const char*` в setter отдельно проверена двадцатью тестами
indexed-failure/index-assignment и повторным ASan/UBSan-прогоном всех десяти
новых контрактов. Targeted TSan Task boundary, format check и strict Clippy
также прошли. Оставшиеся ignored tests не считаются исправленными.

Ранний Windows workspace-прогон до последующих checkpoint: 636 passed / 0 failed / 37 ignored
(673 Rust-теста всего). Остальные ignored reproducers сохраняют правильные
ожидания и в том прогоне были связаны с 28 открытыми ID. `fmt` и strict HTML build
прошли; docs consistency сохраняет прежний незаведённый маршрут учебника.

2026-10-05, namespace/numeric checkpoint: закрыты KR-006/017/022, остаются
восемь ownership/lifetime ID. `scalar_namespace_contracts` содержит десять
контрактов: независимый оракул hash-функции для checksum на четырёх ширинах Int;
i64 MIN/u64 MAX в decimal/binary/octal/hex с `_`, formatter roundtrip,
List/index/fields/parameters/return/Channel/Task и непосредственный output;
отрицательные parser/semantic/configured-Int границы; C keywords, native/runtime
имена, qualified calls, external ABI spelling и source debug names.

Checksum сохраняет публичный тип Int и маскируется до его положительного
диапазона. Это намеренно меняет численную сумму для Int уже, чем i64; при той
же ширине и framebuffer результат детерминирован. Внутренний i128 в AST
нужен только для литералов и не является новым runtime-типом.

Function namespace отделён от C, а dangerous bindings/fields/type names
экранируются в копии AST для backend. Runtime C и пользовательские strings
не переписываются regex-заменой; semantic/formatter работают с исходным AST.
External names сохраняются как ABI-контракт. Обычный/formatted код проверен
ordinary/`-O2`; десять новых контрактов прошли ASan/UBSan с leak detection,
два Task/Channel сценария прошли targeted TSan. POSIX `index` reproducer
теперь активен и отдельно прошёл в WSL.

Первый полный Windows workspace-прогон этого checkpoint: 702 passed /
3 failed / 11 ignored, 716 Rust-тестов всего. Два shape assertions ещё
ожидали прежние C-имена функций; inventory gate была скомпилирована до
обновления registry-документа. Все три проверки повторно прошли после
синхронизации. Финальные namespace-контракты и 46 codegen shape tests прошли
отдельно; ASan/UBSan также повторно прошёл все десять новых контрактов.

Финальный полный `cargo test --workspace --quiet --no-fail-fast` после всех
правок прошёл: **705 passed / 0 failed / 11 ignored**, 716 Rust-тестов всего.
Format check, strict Clippy и diff check прошли. Дополнительный обычный WSL
прогон C ABI/Canvas/codegen/Task frontend/embedded дал 112 passed / 0 failed.
Остальные ignored memory-reproducers сохранены и не объявляются исправленными.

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

Ещё одно ограничение поверхности: прямой chained member access/assignment
`bundle.item.score` не поддерживается текущей грамматикой. Исполняемый nested
struct сценарий использует промежуточный Item и запись `bundle.item = changed`.
Это отмечено как вопрос полноты API, не как дополнительный KR: документация
обещает `obj.field`, но явно не задаёт произвольные цепочки nested lvalues.

Literal cases у `when i32` сейчас имеют тип Int и отвергаются; named constant
i32 cases работают. Это отмечено как пробел contextual typing, а не новый KR:
fixed-width контракт запрещает неявное смешивание типов, конкретное удобство
литералов в when ещё следует согласовать.

KR-038 закрыт с сохранением integer return type: непредставимый модуль signed
MIN вызывает существующий `SC-RT-350` range failure. Reproducer проверяет
статус и текст ошибки снаружи процесса: проверка `abs(x) >= 0` внутри C оказалась
недостаточным оракулом, поскольку compiler может свернуть саму проверку.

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
cargo test --test fault_contracts --test workflow_audit
cargo test --test arithmetic_audit --test startup_fault_audit --test scalar_composition_audit
cargo test --test scalar_composition_audit -- --ignored --nocapture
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

## Исторический статус до исправлений и оставшиеся пробелы

Повторный полный `cargo test --workspace --quiet`, `cargo fmt --all -- --check`,
`cargo clippy --workspace --all-targets -- -D warnings` и strict HTML build
прошли. Явный KR-запуск воспроизводит 41 падение в known_regressions, четыре
в scalar_composition_audit и по одному в CLI и configured-Int наборах:
47 тестов, 38 уникальных ID. Эти тесты
намеренно отделены от положительных gates; ошибки не исправлены.
Изменений в `src` или `tools/skadi-cli/src` нет.
Docs consistency всё ещё сообщает про отсутствие site route у
`SKADI_TUTORIAL_RU.md` в соседнем незавершённом tutorial draft; это не
исправлялось в аудите.

- Ordinary и `-O2` проходы выполнены локально на Windows/GCC.
- Локальный MinGW не содержит `libasan/libubsan`; native Windows sanitizer
  не выполнен. Последующий ASan/UBSan прогон выполнен в Ubuntu/WSL2.
- Прежний WSL blocker `HCS_E_HYPERV_NOT_INSTALLED` после перезагрузки больше
  не воспроизводится. ASan leak detection выявляет четыре провала активных
  тестов, соответствующие KR-018/019; подробности в sanitizer audit.
- POSIX/macOS и новые CI jobs должны подтвердиться отдельно, локальное
  исполнение на Windows не считается кроссплатформенным доказательством.
- Window/is_open/present/close и Input/key/Mouse/button имеют существующие
  frontend/shape/input-state проверки в `tests/canvas_model.rs`; это не
  новая полная интерактивная приёмка окон и реального пользовательского ввода.
- Interrupt/RTOS, external resources/C ABI, modules и CLI имеют существующие
  специализированные наборы. Все их сочетания с новым каталогом не перебраны.
- Все сочетания operators/AST contexts, полный перебор allocation failure
  points после успешного запуска Task/Channel, постоянные OS I/O errors,
  concurrent stress schedules, task ownership combinations,
  embedded hardware и MSVC-only исполняемая проверка остаются отдельной работой.
- Положительные проверки возвращённого Text из элемента function-local List
  не доказывают его cleanup: KR-019 может маскировать lifetime-проблему утечкой.
- Scalar math, normalized Angle и mixed f64 проверяются с точностью своего
  типа. `Angle` хранит f32: слишком строгий epsilon и ошибочно ожидаемый
  диапазон `0..TAU` не были записаны как дефекты.
- Concurrency/workflow сценарии теперь прошли локально под TSan в WSL.
  Все возможные schedules не покрыты. CI native matrix включает fault/workflow
  наборы; прежние обязательные sanitizer jobs сохранены.

Закрывать KR следует после исправления: снять `ignore`, сохранить корректное
ожидание, провести обычный/оптимизированный/sanitizer проход, обновить этот
реестр. Нельзя просто удалить reproducer или закрепить ошибочный результат.

## Checkpoint времени жизни List и Text

2026-10-06: KR-019 исправлен. Обычный выход, return/error return,
break/continue и implicit failure recovery используют lexical cleanup; владельцы
освобождаются в обратном порядке acquisition. Cleanup привязан к storage binding,
а не к сортировке имён в общей таблице. Возвращаемый локальный List передаёт
storage вызывающей стороне; borrowed параметры не получают destructor.

Фикс не ограничен включением free: это сделало бы возвращённые элементы
локального Text List висячими. Поэтому новые Text/Path bindings из существующих
значений получают snapshots; прямые Text/Path results передают owner либо
создают snapshot до cleanup. Внутренние функции, методы и Task(Text) используют
одну result ownership convention. External ABI spelling и borrow signatures
не меняются. Runtime dependencies проверены для inferred Text и Path-only кода.

`list_lifetime_contracts` содержит 21 targeted тест: исходный/formatted
текст, ordinary/-O2, allocation observer, borrowed parameters, sibling branches,
return/error paths, Text elements/results, Task и placement snapshot OOM.
Прямой KR-007 reproducer включён в обычный набор, но KR-007 остаётся открытым
для вложенного payload struct. Оба KR-019 reproducer сохранены и активны.

Дополнительная проверка выявила KR-039: после clear растущего региона implicit
cleanup читал освобождённый header/Text List storage. ASan reproducer сохранён
как `kr039_clearing_growth_regions_does_not_make_cleanup_read_freed_payload`.
Heap provenance Text фиксируется при acquisition, region List уничтожает только
локальный descriptor. Trace: `target/list-region-clear-before.log`.

Теперь закрыто 32 ID из 39, открыто 7. Не исправлены Text reassignment/temporary
ownership, вложенный payload struct/Channel и List copy policy.
Независимая List copy предложена для обсуждения, но не принята и не реализована
в этом checkpoint. Это не завершение всей модели памяти.

Финальная проверка пакета compiler в WSL: **608 passed / 0 failed / 8 ignored**;
Windows targeted frontend/runtime/shape проверки: **199 passed / 0 failed /
8 ignored**. ASan/UBSan с leak detection: **41 passed / 0 failed**; два TSan
сценария: **2 passed / 0 failed**. Strict compiler Clippy, форматирование
изменённых Rust-файлов и diff check прошли. Общий workspace и HTML site не
объявляются проверенными: CLI/TUI и docs tooling параллельно дорабатываются.

## Принятый List copy контракт: KR-023

2026-10-06, после предыдущего checkpoint: пользователь подтвердил независимое
копирование по умолчанию. Реализованы declaration/assignment и обычные
параметры функций/методов; view/edit сохраняют оригинал, return передаёт owner.
Свежие factory results и List literal arguments принимаются без дополнительной
копии, которая оставила бы временный container без владельца.

Text/Path и текстовые поля copyable structs, включая вложенные структуры,
получают list-owned snapshots. Новые bindings/parameters используют активный
регион; replacement сохраняет allocator существующего List. Подготовка нового
payload выполняется до освобождения прежнего, отказ сохраняет старое значение.
Вставка struct в List исправляет соответствующий KR-011 reproducer, но field
assignment самостоятельных struct остаётся открытым.

Owning resource containers отклоняются статически. Nested List fields имеют
SC-CG-301 вместо невалидного C; recursive container backend остаётся TODO.
`list_copy_contracts` содержит 18 tests с original/formatted и ordinary/-O2
вариантами, allocation observer, scalar/nominal/vector cases, region/OOM и
copy-by-value versus explicit borrow checks. Исторический KR-023 reproducer
сохранён и проверяет независимость original[0], не только отсутствие crash.
Дополнительная проверка зафиксировала KR-040: factory return не переносит
provenance переданного Memory в caller binding. Frontend reproducer подтверждён
отдельно; это не исправляется независимым List copy. До фикса нельзя читать
исходный region-owned factory result после clear. Runtime cleanup после clear
без чтения payload остаётся корректным (KR-039).
Реестр: 33 закрытых / 7 открытых ID из 40; модель памяти целиком не завершена.

Финальный compiler-прогон WSL: **628 passed / 0 failed / 7 ignored**.
Windows targeted: **183 passed / 0 failed / 7 ignored**. ASan/UBSan с leak
detection: **59 passed / 0 failed**; TSan five-worker copy scenario:
**1 passed / 0 failed**. Strict compiler Clippy, rustfmt и diff check прошли.
Первый compiler-прогон выявил старое ожидание allocator rebinding в
list_index_assignment; оно заменено проверкой нового copy contract и запрета
clear активного региона. KR-040 воспроизведён отдельным запуском ignored-теста.
CLI/TUI workspace и HTML generation не являются частью этой приёмки.

## Factory Memory provenance: KR-040

2026-10-06: KR-040 исправлен. Function/method contracts вычисляют возможное
происхождение результата до проверки caller: active caller allocator,
Memory/value argument, receiver или local region. Контракты проходят через
forwarding и recursive call graph до fixed point, не зависят от порядка функций.
Зависимости от нескольких регионов сохраняются как множество; unused Memory
argument не связывает независимый heap result.

Clear инвалидирует прежние bindings, в том числе при последующем reuse региона;
view/edit проверяют ту же lifetime boundary. Local-region escape через wrapper
отклоняется. Copy-by-value List parameter и Text receiver snapshot остаются
независимыми от региона входного значения. Никаких новых syntax forms, lifetime
annotations или изменений C ABI этим пакетом не добавлено.

`factory_provenance_contracts`: 16 targeted tests, original/formatted,
ordinary/-O2; representative direct, forwarded, method/danger, multiple-region,
unused-argument, snapshot, reuse и conditional-clear cases. Исторический
KR-040 reproducer активен. WSL compiler: **645 passed / 0 failed / 6 ignored**;
Windows targeted: **148 passed / 0 failed / 6 ignored**; ASan/UBSan lifetime/
copy/provenance: **55 passed / 0 failed**, leak detection включён. Compiler
Clippy с -D warnings и format checks прошли. Реестр: 34 закрытых / 6 открытых
классов из 40. KR-008/031 и остальные payload ownership defects не закрыты
этим semantic-only checkpoint.

## Text/Path replacement: KR-008 и KR-031

2026-10-06: оба дефекта исправлены единым runtime-протоколом. Каждый binding
имеет изменяемый owner descriptor отдельно от публичного `const char*`.
Cleanup освобождает только принадлежащую binding heap allocation; literal и
borrowed pointer не проверяются на managed header. Region provenance сохраняется
до clear, поэтому cleanup не читает header из уже освобождённого group chunk.

Assignment сначала сохраняет новый payload в allocator назначения, затем
освобождает старый. Borrowed RHS получает независимый snapshot; свежий owned
результат можно принять без копирования, если allocator совпадает. Self-RHS
вычисляется до release. При OOM target не меняется, incoming heap result
освобождается. Region budget при replacement не возвращается поэлементно.

Value Text/Path parameters владеют локальными заменами, не caller allocation.
Edit forwarding передаёт внутренний owner descriptor; view return остаётся
snapshot. C ABI external-функций не меняется. Literal-initialized bindings,
iteration variables, fallible user/method/File results и Task/timed wait
учитывают изменения owner. Text/Path pop делает snapshot до удаления элемента:
при OOM сохраняются и List, и target. Channel receive сохраняет target при
ошибке snapshot, но не возвращает уже принятое сообщение в очередь: общего
rollback side effects у on error нет. KR-024 payload ownership не исправлен.

Semantic provenance согласован с копированием: source Memory.clear не
инвалидирует heap snapshot, но destination-region factory result по-прежнему
инвалидируется. Старые negative examples о запрете Text assignment из scratch
заменены настоящими случаями region-owned use-after-clear и struct-field escape;
negative guards не отключены. Private C lowering shape assertions обновлены
под owner descriptor, end-to-end showcase execution сохранён.

`text_assignment_contracts` содержит 24 теста: original/formatted и ordinary/-O2
для пользовательских сценариев, heap observer, native OOM injection, bounded
region overflow и один focused runtime probe. KR-008/031 reproducers активны.
Реестр: 36 закрытых / 4 открытых класса из 40. Остаются KR-007/011/018/024;
этот checkpoint не объявляет весь runtime sanitizer-clean.

Проверка финального checkpoint: WSL compiler **671 passed / 0 failed / 4 ignored**;
Windows targeted **119 passed / 0 failed / 4 ignored**; ASan/UBSan Text/lifetime/
provenance **61 passed / 0 failed**, leak detection включён; TSan Task/timed wait
**1 passed / 0 failed**. Compiler Clippy с -D warnings, owned-file rustfmt,
diff check и audit script syntax check прошли. CLI/TUI workspace и HTML build
не входят в этот прогон: они дорабатываются параллельно.

## Struct, Channel и temporaries: KR-007/011/018/024

2026-10-07: оставшиеся четыре класса закрыты. Copyable struct хранит собственные
Text/Path snapshots и скрытые owner descriptors, включая конечные nested structs.
Value parameters и объявления копируются; view/edit работают с оригиналом;
return передаёт sole owner или создаёт snapshot borrowed результата. Field и
whole assignment сохраняют allocator назначения, готовят payload до release
старого и оставляют target действительным при OOM. Pop/iteration также имеют
независимых owners. Текстовые поля сравниваются по содержимому, не по адресам.

Owned expression results имеют stack-based temporary frames, без heap bookkeeping,
GC или reference counting. Они освобождаются после оператора, после каждого
while-condition, при return/loop exits и placement failure. Adopted results
исключаются из temporary cleanup. Nested calls, short-circuit и direct indexing
temporary Lists сохраняют payload до завершения чтения; failed len/contains
не разыменовывают NULL до передачи ошибки placement handler.

Channel создаёт heap snapshot до enqueue; failed send освобождает его, receive
передаёт owner, destroy освобождает unread backlog. Копии не зависят от worker
scope. Task snapshot arguments создаётся до запуска worker; неиспользованные
wait results освобождаются. Пять producers и heap-source mutation закреплены
тестами, включая TSan. Drop callbacks устанавливаются при создании channel,
не изменяются конкурентно. External scalar-only C struct layout не меняется.

`payload_ownership_contracts`: 21 тест с original/formatted, ordinary/-O2,
heap counters, ASan/UBSan/TSan, partial-copy OOM, queue full/closed/timeout,
abandoned messages, Task results, region snapshots и interrupt/static gates.
KR reproducers активны, extended ownership scenarios больше не исключены.
Nested List fields остаются SC-CG-301; allocating ISR/static ESP-IDF payloads
отклоняются. Региональные Task/Channel guards и bounded analysis не расширены
до произвольного interprocedural Memory.clear effect tracking.

Все 40 зарегистрированных классов закрыты; это не доказательство отсутствия
неизвестных ошибок и не завершение всей будущей memory model.

Приёмка: полный compiler в WSL **696 passed / 0 failed / 0 ignored**;
Windows targeted **158 passed / 0 failed / 0 ignored**. Полный официальный
ASan/UBSan audit: **243 passed / 0 failed**, exit status 0; финальные focused
payload tests отдельно: **21 passed / 0 failed** под ASan/UBSan и столько же
под TSan. Leak detection не отключён. Clippy -D warnings, rustfmt checks,
diff check и syntax check audit script прошли. CLI/TUI workspace, HTML build
и проверка ESP-IDF на реальной плате не входят в эту приёмку.

## Local Text indexing и conversion declarations: KR-041

2026-10-07: сообщение пользователя проверено на текущем compiler. Local owned
Text indexing уже исправлялся в предыдущем checkpoint; теперь отдельный тест
закрепляет `block[index]`, `option[0]` и inferred Text без `.data` lowering.
Out-of-range по-прежнему возвращает Char `'\0'`; UTF-8 рассматривается по байтам.

KR-041: `new i64 x = as_i64(value) on error { return ... }` и остальные checked
integer/f32 conversions используют тот же range-check lowering, что assignment.
Declared type обязателен; handler terminating и не видит новый binding. Numeric
source, arity и target compatibility проверяются; initializer вычисляется один раз.

Text/Path owner metadata хранит длину. Присваивание обновляет её после успешного
replacement, OOM сохраняет прежнюю metadata. Binding/field indexing и len имеют
O(1) доступ; value/view parameter измеряется при входе в функцию. Indexed binding
helper читает актуальный pointer/length после вычисления индекса, не полагаясь
на порядок C argument evaluation. Fallback для unbound temporary/контейнерного
элемента может сканировать строку; публичный ABI Text не меняется.

`text_index_conversion_contracts`: 8 тестов, original/formatted, ordinary/-O2,
negative semantic guards, conversion targets/bounds, edit/field replacement и
side effects. Отдельная strlen instrumentation проверяет 4096 байтов: direct
binding scan делает 0 strlen calls, view parameter scan — 1, включая сборку -O0.
Это regression по числу операций, а не нестабильный benchmark по времени.

Приёмка: WSL compiler **704 passed / 0 failed / 0 ignored**; Windows targeted
**72 passed / 0 failed**; ASan/UBSan indexing/conversion/Text/payload suites
**53 passed / 0 failed**, leak detection включён. Clippy -D warnings, owned-file
rustfmt, diff check и audit script syntax check прошли. Установленный CLI и
соседняя tooling worktree не переустанавливались; HTML build не запускался.

## Slice length follow-up, 2026-10-07

Slice действительно сканировал весь source на каждом вызове. Binding/field
lowering теперь передаёт metadata в отдельный helper; границы вычисляются до
чтения актуального binding, нормализация и UTF-8 byte semantics не меняются.
Стоимость O(k) для k байтов результата; unbound source сохраняет O(n + k)
fallback. `slice_length_contracts`: 5 tests, O0/O2, formatted source, extreme
bounds, edit/field replacement, side effects и OOM. 256 коротких slices из
4096-байтного source делают 0 source strlen. Compiler baseline: 709 passed /
0 failed / 0 ignored; focused ASan/UBSan: 34 passed, Windows: 88 passed.

## List snapshot lifetime investigation, 2026-10-07

Семь `list_snapshot_lifetime_contracts` закрепляют nested call-scoped reading,
Text/Path set/pop, shared slots, independent bindings/returned values, whole-list
replacement после независимой extraction и caught OOM. Original/formatted и
O0/O2 проверяются с cleanup observer; ASan/UBSan с leak detection включены.
Runtime не изменён. Предыдущие zero-open claims выше относятся к прежним checkpoints.

При прямом вызове двух новых KR-042 reproducers ASan подтвердил heap-use-after-free:
whole List assignment освобождает old storage через sk_list_text_free, standalone
Text edit — через sk_text_drop. Reads проходят через raw value parameter. Оба
сценария приняты текущим frontend; compiler не запрещает это пересечение aliases.
Reproducers требуют корректного output и по политике открытых KR пока ignored.
Общий green run с ними ignored не является подтверждением memory safety.

Приёмка исследования: Windows **7 passed**, WSL ASan/UBSan **7 passed**;
два KR-042 reproducers отдельно явно запущены и ожидаемо упали. Poison hooks
в них не включены. Полный compiler suite, CLI/TUI и HTML build не запускались.

Рекомендованный порядок: lifetime-защита KR-042, затем bounded reclamation COST-04.
Local threshold не заменяет tracking активных обращений, текущие temp frames не
образуют полный root set. Heap reclamation и fixed-region block reuse — разные задачи.

Последующее решение: [контракт Text](text-contract-v1.md) уточнён как value
с immutable содержимым; view/edit явно относятся к оригиналу. Самостоятельность
значения не требует отдельной heap allocation, но unprotected raw alias нарушает
контракт. KR-042 остаётся открытым; backend lifetime mechanism не выбран.

## Scoped Text read protection: KR-042

2026-10-07: KR-042 исправлен. Исторические open/ignored claims выше относятся
к исследованию до фикса. Ordinary Text/Path argument получает stack read record
в существующем temporary frame до входа в функцию; nested forwarding сохраняет
внешний record. При попытке освободить heap allocation runtime проверяет активные
records и передаёт release самому долгоживущему подходящему reader. Его cleanup
освобождает payload, когда допустимые чтения завершены. Нет history/whole-heap sweep,
heap metadata allocation для guard или изменения C ABI. Headers читаются только
у managed allocation владельца, никогда у произвольного reader pointer.

Простое чтение не копирует payload. Без активных readers проверка release имеет
constant fast path; с readers lookup пропорционален активным temporary records,
не длине текста/истории списка. Conservative frame capacity учитывает аргументы.
Это scoped ownership bookkeeping, не threshold collector и не общий refcounted Text.

`text_argument_lifetime_contracts`: 22 теста, original/formatted, O0/O2, cleanup
observer и баланс readers/frames; nested aliases, whole owner replacement,
Path/shared slots, методы/struct, return/reassignment, short-circuit/while,
iteration/break/continue, pre-entry argument evaluation, builtin sibling calls,
compound literal fields, many args, NULL/literals, allocation refusal, workers,
file path siblings и Window title lowering. If/while predicate readers освобождаются
до входа в body; Window проверен по C shape без GUI launch.
Counters закрепляют 128 reading calls без heap allocation/copy и без дополнительного
strlen сверх прежней parameter metadata. Two KR-042 reproducers больше не ignored.

Retained List snapshots пока не сокращены: COST-04 отдельный следующий шаг.
Individual region free, interprocedural Memory.clear analysis и полный alias
checker этим исправлением не добавляются. Heap release и region reuse не смешаны.

Приёмка KR-042: Windows **80 targeted passed**, sanitizer-enabled WSL suites
**125 passed** с ASan/UBSan и leak detection, отдельный TSan worker test **1 passed**.
Числа включают semantic/shape guards внутри наборов; Window проверен только по
lowering. Clippy -D warnings, owned rustfmt, diff check и sanitizer script syntax
check прошли. Полный language suite и CLI/HTML build не запускались; установленный
CLI не переустанавливался. COST-04 остаётся отдельным performance backlog.

## COST-04: heap slot ownership, 2026-10-08

Heap snapshot chain заменена владением через slots/prepared values. Snapshot
имеет size_t usage counter, а не next/previous links. Last slot release удаляет
payload через KR-042 protection; shared slots сохраняют его до последнего owner.
Reads не обновляют counter. Partial struct push/set rollback освобождает подготовленные
heap fields; pop сначала создаёт independent result, затем освобождает slot.
Temporary List cleanup сохраняет len в существующем entry без отдельной metadata
allocation. Destructor проходит текущие slots, не историю замен.

Первый 24-byte linked-node вариант отклонён после замеров metadata overhead.
Итоговый node на этом x86-64 снова 8 bytes; region prefix/chain и bump budget
остались прежними. Region capacity recovery не является частью этого исправления.

См. [полный before/after отчёт](LIST_STORAGE_COST_REPORT_RU.md): replacement heap
при 65536 записях 64-byte Text уменьшен с 7930057 до 201 bytes, peak — 322.
Reuse имеет дополнительную CPU цену; её данные приведены без замалчивания.
Это performance change, не новый KR ID и не новая syntax/GC surface.

Приёмка: Windows 74 selected passed; ASan/UBSan-enabled suites 136 distinct passed
с leak detection, TSan worker 1 passed. Полный language suite не запускался.
Отдельный paired report сравнил 40 baseline и 40 final конфигураций с различными
размерами/optimizations; counter сборки отделены от timings. CLI/HTML не обновлялись.

## COST-02: typed temporary frame budgets, 2026-10-08

Синтаксический подсчёт calls с глобальным множителем максимального числа Text
fields заменён планированием по AST, типам результатов и реально защищаемым
аргументам. Scalar/query statements не создают temporary frames. Owned results
и read guards сохраняют прежний cleanup protocol; runtime и C ABI не изменены.
Short-circuit branches дают консервативную верхнюю границу. Text iteration
по-прежнему защищена отдельным scoped read record.

См. [before/after отчёт](TEMPORARY_FRAME_COST_REPORT_RU.md): в тесте queries
GCC work-frame при O2 уменьшился с 14048 до 160 bytes; scalar — с 10816 до 16.
Text reader резервирует один entry, nested concat — четыре. Это не замер полного
call-chain stack high-water. Timings отделены от counters; reader O2 оказался
немного медленнее, поэтому универсальный CPU-speedup не заявляется.

Приёмка: Windows 86 selected passed; ASan/UBSan-enabled suites 142 distinct passed
с leak detection; отдельный TSan worker 1 passed. Числа включают semantic/shape
guards. KR-042 и COST-04 regression coverage зелёная. Clippy -D warnings, owned
rustfmt, diff check и sanitizer script syntax check прошли. Полный language suite,
CLI reinstall и HTML build не запускались.

## Canvas и I/O cost checkpoint, 2026-10-08

KR-043..KR-045 закрыты активными native contracts. Canvas geometry проверяет
числовые границы до casts; прозрачные outlines не дублируют coverage.
COST-08: fill loops ограничены viewport; line сохраняет Bresenham phase после
пропуска невидимых steps; large circle посещает только minor-axis intervals,
которые могут попасть в viewport. Pixel reference comparisons включают оба
направления line и все octants, без GUI launch.

COST-06 fs.list/args: synchronous snapshot берётся прямо из readdir/argv,
до следующего readdir и без передачи raw pointer в List. One-snapshot бюджеты
проверены при n=32/128/512, O0/O2; ownership и OOM policy прежние.
Channel fast reject, narrow struct replacement и Text metadata ещё предстоят.

Дополнительная комбинация выявила KR-046, не спрятанный в green acceptance:
его frontend проходит, но отдельный GCC build repro ожидаемо отклоняется.
См. [результаты и границы](CANVAS_IO_COST_FIXES_RU.md).

Приёмка: Windows 145 distinct selected passed; ASan/UBSan-enabled suites
40 distinct passed с leak detection и float-cast-overflow для geometry;
отдельный TSan args worker 1 passed. Clippy -D warnings, owned rustfmt,
diff check и sanitizer script syntax check прошли. Полный compiler suite,
CLI reinstall, HTML build и GUI manual acceptance не запускались.

## KR-046 и COST-06 native Channel, 2026-10-08

KR-046 закрыт: method prototypes предшествуют calls; borrowed receiver не
получает лишний address-of. Shared receiver-effect summary поддерживает
const-correct method signatures. View/constant отвергают изменение receiver,
в том числе транзитивное и через danger method. Протокол Text/List параметров
не изменён; нет hidden receiver copy или cast-away const.

COST-06: native Text/struct try_send делает nonblocking locked preflight
до snapshot. Raw enqueue recheck сохраняет close/full races и cleanup.
Rejected steady state при n=32/128/512 имеет 0 payload allocations/scans/copies.
Accepted path сохраняет snapshot и имеет дополнительную try-lock попытку.
ESP-IDF closed preflight добавлен без новой RTOS API; full-queue preflight
до allocation пока не реализован. Scalar/blocking/timed sends не менялись.

Приёмка: Windows 201 distinct selected passed; ASan/UBSan-enabled suites
52 distinct passed с leak detection; TSan 2 selected passed. Новые contracts
включают C warnings-as-errors, recursive receiver effects, constant guards,
Windows/POSIX contention и injected close/full transition cleanup.
Полный compiler suite, CLI reinstall, HTML/GUI и hardware smoke не запускались.
См. [контракт и результаты](RECEIVER_CHANNEL_FIXES_RU.md).

## COST-05 struct ownership checkpoint, 2026-10-09

Nested struct assignment готовит только child payload, затем обновляет root
owner slots этого поддерева. Соседние fields/storage не копируются и не
освобождаются. Partial OOM оставляет старый child и parent metadata действительными;
KR-042 guards сохраняют активный reader старого Text. Region bump budget не
возвращается поэлементно, включая отказавшую подготовку.

Fresh compatible struct results принимаются value parameters/Task capture без
повторного snapshot. Named values и allocator mismatch по-прежнему копируются.
Task worker получает sole-owner capture с предварительно очищенными context
owner slots; mutation, return и discarded results не дают двойного release.
Source syntax, Text capture и external C ABI не менялись.

Приёмка: Windows 118 distinct selected passed; ASan/UBSan-enabled suites
51 distinct passed с leak detection; TSan 3 selected passed. Paired report
сравнил 12 before и 12 after configurations без общих racy Task counters.
Полный compiler suite, CLI reinstall, HTML/GUI и hardware smoke не запускались.
Clippy -D warnings, owned rustfmt, diff check и bash syntax check прошли.
См. [измерения и границы](STRUCT_COST_REPORT_RU.md).

## COST-03 known metadata и KR-047, 2026-10-09

Text value parameters получают private pointer/length pair в одном evaluation,
с прежним scoped reader guard. View forwards live owner metadata; return view
по-прежнему создаёт independent snapshot. Task Text entry читает длину только
из proven exact capture, не произвольного char pointer. Public C ABI не менялся.

Text/Path List len/index/slice и iteration используют managed slot header
без новых arrays/allocations. Exact-result cache ограничен concat/join/slice;
file capacity и unknown C strings не используются как logical length.
Sibling mutation, OOM, first NUL, UTF-8 bytes и region/reuse покрыты contracts.

KR-047 before C принят frontend; UBSan остановил strlen(NULL). Active after
repro возвращает 0; contains missing element безопасно false. Это correction
прежнего unsafe lowering, не новая error model. Полный alias analysis и metadata
unknown producer returns не добавлялись. Подробности в
[paired report](TEXT_METADATA_COST_REPORT_RU.md).

Приёмка: Windows 184 distinct selected passed; ASan/UBSan-enabled suites
88 distinct passed с leak detection; TSan 1 worker-local contract passed.
Paired reports — 24 before и 24 after configurations. Clippy -D warnings,
owned rustfmt, diff check и sanitizer script syntax check прошли.
Full compiler suite, CLI reinstall, HTML/GUI и hardware smoke не запускались.

## KR-048: clear effects checkpoint 2026-10-12

Дефект закрыт общим Rust frontend analysis для Unicode и legacy reference:
hidden clear инвалидирует caller values и запрещает очистку active placement.
Проверяются forwarding/recursion, методы, temporary factory readers, алиасы,
продолжающийся recovery и повторение циклов. Новых runtime checks/GC нет.

24 активных tests `memory_clear_effects` зелёные Windows O0/O2; 68 selected
ASan/UBSan tests WSL/GCC12 прошли с leak detection. Оба исходных audit repro
явно перепроверены: теперь frontend rejection вместо invalid memory access.
Legal clear/reuse и heap snapshots сохранены; это bounded analysis, не
доказательство общей memory safety. Установленный CLI обновлён и проверен.
CLI unit suite: 106/107; известный Unicode debug-probe gate `SC-CG-303` остаётся.
[Контракт, ограничения и проверки](internal/MEMORY_CLEAR_EFFECTS_RU.md).
