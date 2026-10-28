# UX ядра: ошибки, копии и учебные задачи

Последнее согласование UX: 2026-10-28. Реализованные изменения и предложения разделены явно.
Речь о понятном bounded языке, не о новом enterprise runtime.

## Сделано

- `allow drop` удалён из parser, AST, formatter и обоих C lowering путей.
  Неиспользуемый runtime flag и аргументы allocator initializers удалены.
  Старый исходник получает SC-PARSE-166 с сообщением об удалении, не игнорирование.
  Grow/child/static/clear и guarantees живых значений сохранены.
- SC-AN-401 в analyze/TUI предлагает view для List value-параметра читающей
  обычной функции. Первый проход намеренно консервативный: чистые запросы,
  индексация, арифметика, локальные аккумуляторы, if/while/iterate и output.
  Нет советов для Task entry, неизвестных вызовов, мутаций, уже borrowed
  параметров и прямого возврата самостоятельного списка. Auto-fix отсутствует:
  менять нужно и параметр, и ordinary call site. Намеренный snapshot сохраняется.
- I/O/functions/List справки RU/EN исправлены по поведению default backend:
  checked read/input/args/fs.list, Path List, ошибочные индексы и snapshots.

Проверки: три analysis regression tests, CLI text/JSON seam, curated code blocks
из справки; frontend Memory/Task suites, 94 целевых native ownership/Memory/
container tests и 44 ASan/UBSan cases в WSL. Maintained-example и Unicode CLI
integration suites также проходят. Полный долгий compiler suite в этом проходе
не запускался.

## 1. Единая карта ошибок: исследование до изменений

| Ситуация | Сейчас | Предлагаемый принцип |
| --- | --- | --- |
| Read/input/args/fs.list, File methods, checked conversions, pop | on error | Внешний отказ или отсутствие результата — явно восстанавливаемый путь |
| Whole-file write | Checked statement без результата, обязательный on error | Одобрено и реализовано 2026-10-14; внешняя запись не транзакционна |
| Неверный индекс Text/List, integer overflow, invalid resource lifecycle | Runtime diagnostic / остановка | Ошибка программы: не скрывать пустой строкой или нулём |
| NaN/Infinity и вещественные области | IEEE/math.h, явные queries | Сохранить математическую модель; checked domain helpers только при прикладной необходимости |
| Memory allocation | Creation/placement/danger boundaries; иначе остановка | Согласовать единые правила recovery без скрытого rollback |

On error не универсальный try/catch. Нужно разобрать EOF, отсутствующий файл,
неверный UTF-8, short/failed write, пустой pop, bounds и OOM на коротких программах.
Не менять все формы одновременно: сначала поведение, стоимость и сообщения.
Проверить также fs.is_dir: false может обозначать отсутствие каталога/ошибку,
а не отдельное проверенное filesystem состояние.

### Проверено на default Unicode backend

- Отсутствующий файл и неверный UTF-8 вызывают handler; прежний Text при
  присваивании сохраняется. Пустой файл успешно возвращает пустой Text.
- Input с EOF до данных вызывает handler; пустая строка с переводом строки
  успешна. При failed assignment прежнее значение сохраняется.
- Pop пустого List вызывает handler и сохраняет destination и длину списка.
- Bounds внутри danger fn не перехватывается его caller handler: SC-RT-351 и
  остановка. Recovery не превращает ошибку индекса в успешное значение.
- Whole-file write требует on error и не возвращает значение. Отсутствие parent
  directory вызывает handler на Windows/Linux. Linux /dev/full подтверждает
  обработку отложенного отказа buffered write/fclose. До этого изменения
  существовал статус 0/1; он сохранён только в историческом reference backend.
- Fs.is_dir возвращает false и для отсутствующего пути, и для обычного файла;
  stat/GetFileAttributes OS errors не разделяются с отрицательным ответом.
  Invalid-path/OOM при подготовке аргумента — отдельный failure, не обещание
  тотальной функции, которая всегда возвращает Bool. Checked filesystem query
  пока не добавлен.

Regression suite: tests/error_model_contracts.rs (4 Windows / 5 Linux cases),
tests/unicode_source_io.rs (13 cases), tests/unicode_recovery_lowering.rs (14 cases).
Новые error probes и nested writes проверены с ASan/UBSan в WSL.

### Одобрено и реализовано: checked write

Whole-file write переведён в checked statement без полезного
результата: `write(path, text) on error { ... }`, как File.write. Это убирает
два разных способа проверки одной категории внешнего отказа. Read/input остаются
checked value producers; fs.is_dir остаётся лёгким predicate, не подтверждением
доступности filesystem. Если нужен точный статус metadata/permissions, сначала
нужен отдельный прикладной сценарий, а не молчаливое расширение predicate.

Failed write не обещает rollback файла: open может его очистить, а write/close
могут оставить часть данных. Для atomic save потребуется отдельный контракт
temporary file + replace, не автоматическая транзакция каждого write. Bounds,
overflow и неверный resource lifecycle остаются ошибками программы; Math
NaN/Infinity не переименовываются в I/O errors. Читаемые typed error details
в handler реализованы ниже как desktop Unicode slice.
Диагностика unchecked output остаётся отдельным вопросом.

Tests/unicode_write_contracts.rs закрепляет parser/formatter/lowering, exact-once
arguments и lifetime path, nested recovery, OOM payload до открытия, short fwrite
и fclose failure. В fault probes используется настоящий fclose и проверяется,
что handler уже не держит открытый дескриптор; short-write fixture содержит
записанный префикс, подтверждая отсутствие rollback. CLI seam проверяет
format/check/build/run/quick-run и frontend rejection старого status-style.

### Причина ошибки в handler: реализовано для desktop Unicode

Решение пользователя 2026-10-28: необязательное имя ошибки записывается сразу
после `on error`, без `as`, скобок или нового ключевого слова:

```text
operation() on error failure {
    output(failure)
}
```

Реализовано 2026-10-28: parser/AST сохраняют необязательное имя, formatter
выполняет round-trip, semantic проверяет scope/readonly, а Unicode lowering
создаёт локальный снимок до очистки failure state. Обычная форма
`on error { ... }` сохраняется без изменений. Historical reference и embedded
получают явный отказ для именованного handler; их runtime не расширяется.

#### Переменная ошибки

- `failure` — произвольное имя переменной, не зарезервированное слово.
  Допустимы другие имена, например `details` или `read_failure`.
- Тип выводится как стандартный `ErrorInfo`; писать `new`, тип или `constant`
  в заголовке handler не требуется.
- Имя доступно только в своём handler. Binding и его поля неизменяемы;
  вне handler, в попытке операции и на успешном пути этого имени нет.
- Сохраняются обычные правила конфликта имён и запрета shadowing. Для вложенных
  handler используются разные имена, а не особое исключение для ошибок.
- Снимок относится к отказавшей попытке и не меняется из-за вызовов или вложенного
  `on error`. Это не доступ к глобальной «последней ошибке».

```text
write(path, report) on error write_failure {
    write("fallback.log", "report was not saved") on error log_failure {
        output("Log failure: ", log_failure)
        output("Original failure: ", write_failure)
    }
}
```

#### Реализованный API

Концепция и запись приняты пользователем. Каталог и platform mapping закреплены
целевыми semantic/native tests; публичный API:

| Форма | Смысл |
| --- | --- |
| `failure.reason` | Стандартный nominal `tag ErrorReason`, пригодный для if/when |
| `output(failure)` | Читаемое описание без промежуточного owning Text |
| `failure.matches(ErrorCode.InvalidInput)` | Совпадение только с указанной пользовательской ошибкой |

Реализованный каталог: `EndOfInput`, `NotFound`, `PermissionDenied`, `InvalidUtf8`,
`InvalidPath`, `InvalidValue`, `EmptyList`, `OutOfMemory`, `TimedOut`, `Closed`,
`Stopped`, `UserError`, а также `IoError` для внешнего I/O-отказа без более
точной классификации. Не назначать этим вариантам публичные числовые коды.
`InvalidValue` для checked conversion не превращает неверный индекс в
восстанавливаемую ошибку. Пустой файл или введённая пустая строка — успех,
а не `EndOfInput`.

Текст описания не используется для управления программой и не является
стабильным машинным идентификатором. Ветвление работает по `reason` и `matches`.
Публичного универсального Int-поля `.code` не предлагается: пользовательские
ErrorCode, категории runtime и коды ОС не должны случайно совпадать.
Без пользовательского `label ErrorCode` обычный I/O-handler тоже допустим.

```text
new Text name = ""
name = input("Name: ") on error failure {
    if failure.reason == ErrorReason.EndOfInput {
        output("Input ended")
        return 0
    }
    output("Input failed: ", failure)
    return 1
}
```

```text
// Здесь предполагаются danger fn parse_limit и label ErrorCode с InvalidInput.
new Int limit = 10
limit = parse_limit(source) on error failure {
    if failure.matches(ErrorCode.InvalidInput) {
        output("Enter a positive integer")
    } else {
        output("Cannot obtain limit: ", failure)
    }
}
```

`matches` проверяет категорию пользовательской ошибки и идентичность ErrorCode,
а не только raw number. Системный отказ или OOM не совпадает с пользовательским
вариантом, даже если внутренние коды равны. `return error InvalidInput` сохраняет
нынешний явный способ сообщить или преобразовать пользовательскую ошибку.
Новая форма автоматического проброса или `return error failure` не добавляется
этим согласованием.

#### Требования к реализации

- Получение ErrorInfo не выделяет память и не зависит от живого placement:
  обработчик OutOfMemory должен получить свои сведения без новой аллокации.
- Снимок захватывается до очистки текущего failure state и сохраняется через
  cleanup; cleanup не должен затереть исходную причину отказавшей операции.
  В ErrorInfo нельзя удерживать указатель на региональный payload или временный
  OS message buffer. Форматирование для output не создаёт owning Text.
- Это не обещание успешного I/O: `output(failure)` сохраняет обычный Int-статус
  ошибки записи. Выделяющий память `to_text(ErrorInfo)` не входит в первый slice.
- Nested recovery и Task workers не используют общий изменяемый error object.
  Поддержка ErrorInfo как payload List/struct/Task/Channel здесь не утверждается;
  это отдельная матрица value transport, не условие чтения ошибки в handler.
- Внутренние kind/code не открываются напрямую: recovery_attempt захватывает
  ErrorInfo до очистки thread-local failure. Open сохраняет errno до освобождения
  временного wide path; fs.list захватывает errno/GetLastError у отказавшего
  вызова. Неизвестный статус остаётся IoError. Числовые checked conversions и
  непрозрачные foreign statuses отделены от пользовательского return error.
- Неизвестный внешний отказ классифицируется как IoError, не выдуманная
  NotFound/PermissionDenied. Подробный platform mapping требует regression tests.
- Имя после on error не расширяет множество recoverable операций. Bounds,
  обычный integer overflow и invalid resource lifecycle остаются ошибками
  программы; IEEE math и non-danger predicates не получают handler автоматически.
- Сохраняются прежний destination при failed assignment, правила новой
  переменной при failed declaration и отсутствие rollback внешней записи.
- `timed_out` сохраняется. `stopping` остаётся запросом состояния задачи,
  а не полем общего объекта ошибки. Embedded в этот спринт не входит.

Acceptance: parser/formatter обеих форм; scope/read-only и
negative tests; EOF/empty input, invalid UTF-8, failed open/write, empty pop,
checked conversion и OOM; user ErrorCode с совпадающим raw number у другого
класса; сохранность внешней ошибки при nested recovery; no-allocation probe
для capture/output; default CLI smoke и пользовательская RU/EN справка после
реализации. Полный compiler suite не нужен для каждого локального изменения.

Evidence: tests/error_details.rs — parser/formatter, typing, nested recovery,
source/Memory/Channel/Task причины, user/foreign numeric collision и операция
output; allocation probe на 1/64/1024 повторениях при O0/O2. CLI integration:
tools/skadi-cli/tests/error_details.rs; пример examples/error-details. Существующие
recovery/File/filesystem/write tests сохраняют правила cleanup и destination.
Пользовательская справка RU/EN и подсветка VS Code/docs обновлены.

## 2. View и игра-полигон

Показать разницу между самостоятельной копией и чтением original binding;
проверять подсказки на настоящих алгоритмах. Не предлагать view только потому,
что список большой: нужный независимый snapshot является осмысленной семантикой.

Игра-полигон должна измерять полную программу и отдельные операции: число
allocations, объём копий, региональный бюджет, затраты clear/grow и Task/Channel
snapshots. Сравнить frame scratch, долгоживущие данные и копии между ними.
Не перепроектировать Memory без этих результатов. Разработка игры ведётся
отдельно; эта страница не создаёт ещё один игровой проект.

## 3. Вложенная запись: реализовано

Сейчас чтение внутреннего списка как значения создаёт копию:

```skadi
new Int List List matrix = [[1, 2], [3, 4]]
new Int List row = matrix[0]
row[1] = 99
matrix[0] = row
```

Без последней строки matrix остаётся прежней. Чтение `matrix[0][1]` допустимо;
запись `matrix[0][1] = 99` теперь также допустима и меняет original container.

Нет implicit whole-row copy. Все индексы вычисляются один раз слева направо и
фиксируются до RHS; bounds каждого уровня проверяются после RHS на актуальном
контейнере. View/constant запрещают запись. Allocator конечного owner сохраняется;
при OOM подготовки нового payload старый элемент остаётся целым. Не сохраняется
сырой pointer в backing через RHS: оно может заменить или увеличить список.
Если RHS укоротил контейнер, запись останавливается с SC-RT-351. Bounds не
перехватывается on error. Нет транзакционного rollback внешних эффектов или всей
матрицы. Копирование самого нового элемента сохраняет обычный value-контракт.
Старый reference backend явно отклоняет эту форму; CLI использует Unicode backend.

Проверки записи: 12 targeted tests (parser/formatter/types, независимые копии,
Text/Path/nominal/fixed-width/record leaves, порядок индексов, RHS replace/grow,
актуальные bounds, Memory OOM и Task wait в prefix), CLI format/check/build/run/
quick-run seam. Numeric write cost проверен на размерах 1/64/1024: без allocations
во время самой записи. Все 12 cases также проходят ASan/UBSan в WSL. Установленные
Windows skadi/skadi-cli обновлены; quick-run fixture выводит 99. Полный долгий
compiler suite не запускался. RU/EN HTML справка собрана в strict mode.

## 4. Учебный бюджет задач: обсуждение, не реализовано

По решению пользователя slots не являются приоритетом текущего спринта.
Ни numbered-slot syntax, ни runtime cap сейчас не добавляются.

Пользователь уточнил: цель — защита от массового run в цикле, не только warning.
Предыдущий вариант [tasks] soft_limit=8 остаётся лишь исходным предложением.
Для реальной защиты рекомендуется отдельный task-slot budget:

Простой runaway loop уже частично защищён компилятором: локальный Task обязан
пройти wait на всех путях до выхода из owner scope. Завершённый lifecycle внутри
каждой итерации разрешён; накопление забытых handles не является поддержанной
моделью. Slot budget дополняет эту проверку: ограничивает пиковое число живых
задач, в том числе при вложенном/рекурсивном запуске, а не исправляет утечку handles.

```toml
# Предложение: текущий CLI этот контракт ещё не реализует.
[tasks]
slots = 8
```

- Слот занят с reservation перед native launch до wait/join и cleanup.
  Завершение worker само по себе не освобождает slot: handle ещё владеет lifecycle.
- Девятый одновременный launch получает понятный отказ до создания native thread.
  Не превращать этот отказ в OOM и не выдавать его за мягкий warning.
- Нет скрытой очереди, ожидания свободного slot или убийства старой task:
  producer/consumer и вложенные задачи иначе могут получить новый deadlock.
- Launch failure возвращает reservation; failed/timed wait не теряет живой slot;
  успешный wait и stop+wait освобождают его ровно один раз.
- Это process-wide бюджет source Tasks, не лимит всех потоков ОС/SDK/Interrupt.
  Не путать число slots со stack size, CPU cores и числом одновременно работающих CPU.
- Номер 1..8 показывать в TUI/debugger вместе с owner, состоянием и местом run.
  Новый владелец после reuse получает отдельный generation/id; номер не служит
  обходом linear ownership. Не вводить пока syntax вроде run into slot(3).
- Настройка в TOML прозрачна. Значение, отключение лимита, политика refusal и
  применимость к quick-run/embedded требуют утверждения. До этого нет default cap 8.

Начать с учебных сценариев: восемь независимых задач; девятая до wait;
многократный reuse после wait; вложенный запуск; Channel меньше числа workers;
timeout и stop; native launch failure. Очередь/thread pool — другая модель,
не обязательная часть этого предложения.

## 5. Прикладная математика и читаемый вывод: реализовано

Сверка 2026-10-14: Vec2/3/4 с dot/cross/length/normalize/distance, Angle с
тригонометрией/normalize_angle, Time/Duration и ByteSize уже работают. Не
планировать их повторную реализацию. Duration / 1s уже выражает секунды как
Float; отдельный as_seconds не обязателен. Общая dimensional algebra, calendar,
quaternions, generic vectors и SIMD не требуются для текущего bounded ядра.

| Кандидат | Прикладная причина | Статус |
| --- | --- | --- |
| lerp(VecN, VecN, scalar) | Анимация положения/направления и сглаживание sensor values | Реализовано; endpoints одной размерности, factor не ограничен |
| rotate(Vec2, Angle) | Steering и 2D-движение без повторения sin/cos формулы | Реализовано; +90deg переводит (1,0) в (0,1) |
| angle_delta(from, to) | Кратчайший поворот через границу диапазона | Реализовано; target-source в [-180deg,180deg), tie -180deg |
| lerp_angle(from, to, t) | Кратчайший поворот, включая extrapolation | Реализовано; factor не ограничен, результат normalized [-180deg,180deg) |
| duration_from_seconds(numeric) | Внешние fractional seconds | Реализовано; checked declaration/assignment, nearest ns с half-away-from-zero, finite/i64 checks |

Уточнение 2026-10-15: degree-first source API. Angle хранится в radians, но
пользователь пишет deg и выводит as_degrees; старый rad_to_deg сохранён.
Нормализация результата lerp_angle отдельно одобрена пользователем. Integer
seconds конвертируются точно без промежуточного double; Float/f64 следуют
точности входного числа. Все helpers без heap allocation и clock/OS calls.
Default Unicode backend поддержан; historical reference path явно отклоняет
новые helper names, vector lerp использует общий C helper.

Evidence: tests/applied_algebra.rs (7 parser/semantic/native/composition cases),
tests/applied_algebra_cost.rs (no allocations at 1/4096 iterations, O0/O2),
registry inventory with ordinary/boundary observations for all 101 builtins,
existing Unicode numeric/unit/vector suites and official CLI showcase smoke.
ASan/UBSan проверяет новый slice в WSL. Full slow compiler suite не запускается
для этого bounded addition. VS Code 0.3.14 и docs lexer знают все новые names.

Не добавлять VecN * Duration: это спрятало бы, в каких единицах задана скорость.
Сегодня `velocity * (step / 1s)` корректен и прозрачен. Для базовой ByteSize
арифметики достаточно существующих точных integer operations; fractional-byte
scaling без прикладной необходимости не добавлять.

### Читаемый вывод и получение Text — разные операции

Реализовано 2026-10-15. Пользователь отклонил fixed-six-fractional formatting и
потребовал компактные значения и автоматические единицы для времени/размеров.

- Output(VecN/Angle/Duration/ByteSize) форматирует в bounded stack buffer без
  выделения Text. Существующий Int write status и склейка аргументов сохранены.
- To_text(value) явно создаёт owning Text в текущем allocator; OOM использует
  обычные Memory/place/danger boundaries. Numeric/Bool/Symbol/Text также поддержаны.
  Нет implicit conversion для Path/Char/Time/контейнеров/ресурсов.
- Angle выводится в deg без нормализации; VecN — (x, y, ...). До 6 значащих
  цифр, scientific notation допускается. Signed zero -> 0; nan/inf/-inf стабильны.
- Duration: ns/us/ms/s/min/h; ByteSize: бинарные b/kb/mb/gb/tb. Крупнейшая единица
  по модулю, до 6 дробных знаков, nearest ties-away, без хвостовых нулей.
  Integer quotient/remainder исключают скрытую потерю i64 точности до округления.
  Округление границы может повысить единицу. Это display, не serialization.
- Десятичная точка не зависит от locale; global setlocale не вызывается.
  Старый output(Float/f64) пока сохраняет прежние шесть дробных знаков.
- Time — monotonic point с непубличной epoch, не дата; остаётся без to_text/output.
- Закрыт пробел алгебры: unary -Duration/-ByteSize с checked i64 negation;
  INT64_MIN даёт SC-RT-350. Unary -Time запрещён.

Tests/applied_display.rs проверяет output/conversion parity, unit thresholds,
rounding и i64 extremes, Unicode/NUL, Memory OOM с сохранением destination,
Task/Channel/file composition и стоимость (одна Text allocation на conversion
при 1/4096 iterations, без Text allocation для output). Полный compiler suite
для bounded addition не запускается. Registry дополнен до 102 builtins.

### Output(List): реализовано

Реализовано 2026-10-17 в основном Unicode backend: прямой читаемый вывод List
без owning Text, копирования списка или его вложенных payload.

Согласованный формат: [1, 2, 3], ["cat", "dog"], [[1, 2], [3, 4]], [].

- Поддержать пустые и вложенные Lists с уже печатаемыми типами элементов,
  включая VecN, Angle, Duration и ByteSize; использовать их согласованный формат.
- Text внутри списка заключать в двойные кавычки и экранировать кавычки,
  обратную косую черту, переводы строк и NUL, чтобы границы элементов были ясны.
  Верхнеуровневый output(Text) сохраняет прежнее поведение без кавычек.
- Не копировать List, вложенные списки или Text payload ради вывода; не создавать
  промежуточный owning Text. Сохранить гарантии ownership и lifetime.
- Стоимость пропорциональна объёму выводимого представления; служебное хранение
  зависит от глубины вложенности и bounded scalar formatting, не от всего
  размера списка. Обычная стоимость вычисления аргумента учитывается отдельно:
  например, создание List literal само по себе может выделять память.
- Неподдерживаемые типы элементов отклонять при компиляции, в том числе внутри
  вложенных списков. Не печатать адреса ресурсов и не вводить автоформатирование
  произвольных structs. Не обрезать список молча.
- Сохранить порядок аргументов, разделители между ними, один финальный перевод
  строки и существующий Int write-failure status output. Ошибки I/O не скрывать.

Acceptance: положительные и отрицательные semantic tests; native output для
пустых, числовых, Text/Symbol, unit/vector и вложенных Lists; Unicode/NUL/escaping;
exact-once evaluation и lifetime временных аргументов; failed-write status;
проверки отсутствия дополнительных копий/аллокаций на нескольких размерах List;
CLI smoke и синхронизация пользовательской RU/EN справки. Evidence:
tests/list_display.rs и tools/skadi-cli/tests/core_ux_contracts.rs; проверки
allocation-free чтения whole List и indexed row на размерах 1/64/1024.
На ESP-IDF позднейший mutating argument после borrowed List отклоняется:
аргументы вычисляются до output mutex, скрытая копия не создаётся.

To_text(List) — отдельная последующая задача, не часть этого изменения output:
она потребует owning Text и памяти под полное представление, с обычными
allocator/OOM boundaries. Это не разрешение first-class range или output(range).

## 6. Числовые диапазоны без списка

Связанный bounded UX slice 2026-10-17: реализован range(stop), range(start, stop)
и range(start, stop, step) как прямой источник iterate/for-in, не новый value-type
или List. Оба C backend используют общий stack cursor O(1). Start включён,
stop исключён; default start=0, step=1. Неверное направление даёт пустой обход.
Нулевой literal-шаг отклоняется semantic pass; computed zero — SC-RT-350 даже
для пустого диапазона. Ошибка шага не перехватывается on error.

Границы/шаг вычисляются один раз слева направо до binding переменной цикла.
Переменная получает отдельное значение на каждой итерации; её изменение не
меняет cursor. Поддержаны Int и одинаковые signed fixed-width types с fitting
literal operands; width не угадывается только по внешней форме выражения.
Unsigned/Float/Bool, mixed widths и first-class range expressions отклоняются.
Последний шаг не выполняет переполняющее сложение: unsigned distance/stride
сравниваются до продвижения, включая полный i64 span и INT64_MIN step.

Tests/range_iteration.rs: формы/formatter, пустые и обратные ranges, exact-once
side effects, shadowing/item mutation, break/continue/return и resource cleanup,
signed widths/Int profiles, i64 boundaries, Task/Memory recovery и отсутствие
allocator calls при 1/4096 iterations. CLI seam проверяет format/check/build/run/
quick-run; пример examples/range-counting. Public RU/EN control-flow справка
описывает реализованный контракт; registry содержит 103 builtins.

## 7. Точка входа: реализовано

Решение пользователя 2026-10-17: запретить смешивание верхнеуровневого
исполняемого кода с main и явный вызов main из исходника. Реализовано в
semantic pass для обоих backend; смешанные программы отклоняются до codegen.

Два взаимоисключающих режима:

- Скрипт: main отсутствует, верхнеуровневые инструкции выполняются по порядку.
- Программа: main присутствует, исполняемый код находится внутри функций;
  runtime вызывает main автоматически один раз. Imports, объявления функций
  и типов рядом с main разрешены и сами по себе не считаются смешиванием.

Инициализатор переменной с вызовом функции или выделением памяти является
исполняемым кодом, а не обходом запрета через слово «объявление». Все top-level
VarDecl, включая constant и literal initializers, запрещены. Допускаются только
FunctionDef, StructDecl, LabelDecl и TagDecl; скрытой глобальной инициализации нет.
Импорты не должны обходить запрет исполняемой инициализации в main-режиме.

Явный вызов entrypoint main запрещён в любом исходном коде: на верхнем уровне,
внутри main и других функций, а также через run main или разрешённый alias.
Повторяемую логику выносить в обычную функцию. Проверять разрешённую сущность,
а не слепое совпадение имени: одноимённый метод не становится entrypoint.
Автоматический вызов, создаваемый backend, не является нарушением.

Отказ — coded Semantic error у исполняемой инструкции или явного вызова,
с подсказкой перенести действие в main/обычную функцию. Не менять порядок
молча, не игнорировать код и не выбирать один из режимов эвристически.
Выбор входного файла через build.entry/quick-run остаётся прежним; сигнатура
main и код завершения этим решением не расширяются.

Acceptance: script-only и main-only программы; допустимые соседние объявления;
отказ смешанных программ, включая инициализаторы и imports; прямой, рекурсивный,
вложенный и task-вызов entrypoint; проверки name resolution; сохранение порядка
скрипта и единственного автоматического запуска main. Parser/formatter должны
сохранять форму исходника; semantic/native/CLI tests фиксируют контракт.
Evidence: tests/entrypoint_contracts.rs и CLI core_ux_contracts: script/main,
смешивание и imported initializers, сигнатура, recursive/task/qualified calls,
обычный метод main, автоматический единственный запуск и exit status.
Справка RU/EN обновлена; script-only template остаётся корректным.
On interrupt пока top-level-only: для регистрации использовать script mode.

## 8. Memory.reset и обычный clear: реализовано

Уточнённое решение пользователя 2026-10-17: операция сброса региона называется
Memory.reset(), а object.clear() разбирается как обычный вызов метода по типу
receiver. Переименование не должно ослаблять гарантии Memory. Пообъектный free
не добавляется; reset не закрывает регион и допускает повторное размещение.
Parser больше не перехватывает clear. Специализированная standalone-форма
Memory.reset() использует прежний внутренний Statement::MemoryClear с проверкой
receiver в semantic pass; переименование IR/runtime helpers не требуется.

- Parser не должен решать по одному имени clear и отсутствию аргументов, что
  receiver является Memory. Разрешение метода, arity и допустимость контекста
  определяются semantic pass по типу объекта.
- Memory.reset() сохраняет текущую операцию сброса региона. Memory.clear()
  больше не является корректной формой: выдавать подсказку использовать reset,
  без молчаливого alias. Обновить поддерживаемые примеры, тесты и справку.
  Canvas.clear(Color)
  сохраняет заливку Canvas. Пользовательский метод clear() разрешается по обычным
  правилам методов; совпадение имени не придаёт ему эффекты очистки региона.
- Внутренняя специализированная IR-операция для Memory допустима после проверки
  типа: убрать раннюю parser-привязку, а не обязательную информацию об эффектах.
- Сохранить проверку доступности Memory в текущем контексте, запрет очистки
  активного affected-региона/его активного потомка, инвалидирование старых
  region-owned значений и консервативный анализ условной очистки.
- Сохранить эффекты через функции, методы, aliases, вложенные вызовы, циклы и
  продолжающиеся on error. Недопустимы use-after-clear, обход lifetime/ownership
  проверок и повторное «оживление» старого значения. Самостоятельные копии вне
  региона должны оставаться доступными, как и до рефакторинга.
- Не менять стоимость очистки, allocator policy, recovery boundaries или
  результат сброса Memory под видом унификации вызовов. Receiver/аргументы
  вычисляются один раз по обычным правилам вызовов; имя не заменяет type checking.

Это не добавление List.clear(), Text.clear() или общего протокола очистки всех
объектов. Такие методы требуют своих контрактов и отдельного решения; для типа
без поддержанного метода выдавать coded Semantic error, не трактовать его как
Memory и не выполнять молчаливый no-op.

Acceptance: parser/formatter round-trip обычного вызова; semantic dispatch для
Memory, Canvas и пользовательского clear с проверкой arity/receiver; отрицательные
type/context cases; regression coverage всех Memory clear effects и aliases;
native cleanup/повторное использование региона/сохранность независимых копий;
CLI smoke. Поддержанные C lowering-пути должны сохранить прежнюю семантику.
Пользовательская RU/EN справка, fixtures и подсветка VS Code обновлены.
Evidence: tests/memory_reset_contracts.rs, memory_clear_effects,
memory_model_frontend, unicode_memory_regions и CLI core_ux_contracts.
Существующие проверки SC-SEM-060/061 и runtime cleanup не ослаблены.

## 9. Canvas Linux/macOS: оценка для отдельной реализации

Рекомендация: добавить desktop presenters без смены Canvas source API и без
переписывания software rasterizer. На текущем checkpoint GUI есть только у
Win32; headless POSIX coverage не является Linux/macOS window acceptance.
Embedded display остаётся отдельным проектом; desktop work не расширяет его
контракт и не переименовывает SDK-проверку в hardware acceptance.

Первая версия: open/is_open/present/close, title и фиксированный logical size,
keyboard/mouse Input snapshots с теми же frame edges/focus-loss правилами,
responsive event processing, resource cleanup и coded failures без тихого
headless fallback. Images, shaping, resize API, touchscreen и GPU API не нужны.
High-DPI display нельзя просто проигнорировать: отображаемые pixels и mouse
coordinates должны согласовываться с logical Canvas, даже без нового resize API.

SDL3 является подходящим C-adapter кандидатом для обоих desktop targets:
[platforms](https://wiki.libsdl.org/SDL3/README-platforms).
Это рекомендация, не выбранная зависимость и не утверждение её готовой интеграции.
Native Cocoa/X11/Wayland adapters возможны, но увеличивают отдельную platform
maintenance работу; X11-only MVP нужно объявлять именно X11-only.

Важная граница: SDL_CreateWindow требует main thread;
[официальный контракт](https://wiki.libsdl.org/SDL3/SDL_CreateWindow).
Текущий Win32 runtime допускает отдельные окна worker-задач. Перед переносом
нужно решить, будет ли main-thread правило переносимым ограничением Window либо
явной capability выбранного backend. Не вводить скрытую очередь GUI-dispatch,
которая может deadlock при wait в main. Worker Canvas computation и native UI
thread ownership — разные вопросы. Новое ограничение нельзя выдавать за уже
реализованный общий языковой контракт.

Acceptance: default CLI build/run; реальные close/key/mouse/focus сценарии;
быстрые pressed+released между кадрами; frame snapshot stability; fail/open and
cleanup; coordinate/HiDPI mapping; отсутствие display session и зависимости;
headless checksum parity и unchanged Win32 smoke. На Linux отдельно определить
X11/Wayland coverage, на macOS реально проверить main/event-loop lifecycle.
Зависимости должны учитываться installer/package/doctor, а не требовать от
новичка случайного ручного linker flag. До этой приёмки user docs остаются честно
Windows GUI / POSIX headless / macOS unverified presenter.
