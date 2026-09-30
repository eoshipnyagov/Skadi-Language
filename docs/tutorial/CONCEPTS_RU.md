# Учебник: карта понятий и форм языка

**Черновик для педагогической вычитки.** Номера и распределение тем можно менять.
Вернуться к [тематическому плану](../SKADI_TUTORIAL_RU.md).

«Впервые» означает первое объяснение или необходимое короткое знакомство.
«Углубляем» означает возвращение к уже встречавшемуся понятию с новой задачей.
Например, в T04 строка `new Text name = input(...)` нужна для первого диалога,
а T05 разбирает её устройство.

Формы записаны точно как в коде. `new`, `if`, `fn` относятся к синтаксису
языка; `Int` и `Text` обозначают типы; `input` и `output` являются
встроенными функциями; `quick-run` и `doctor` являются командами CLI.
Они не должны все называться «ключевыми словами». Теги ниже служат для поиска
тем; они не являются частью Skadi. Одинаковые теги используются в RU и EN.

| Тема | Впервые: понятия и формы | Углубляем | Теги |
|---|---|---|---|
| T01 | Программа, исходный код, язык, компиляция, исполнение; роль Skadi и AI | Нет обязательных знаний | `#orientation #language #ai` |
| T02 | Терминал, команда, флаг, аргумент, рабочий каталог, путь; shell-команда `cd` | Запуск программы | `#terminal #commands #paths` |
| T03 | Редактор, расширение файла, установка; CLI `doctor` | Команды и рабочий каталог | `#setup #editor #cli` |
| T04 | Кратко: оператор, переменная, тип (`Int/Float/Bool/Text`); `+ - = ==`; вызов, аргумент, текстовый литерал, порядок инструкций; `input/output`, `new Text`, CLI `quick-run` | Файл и команда запуска | `#first-program #console #text #variables #expressions` |
| T05 | Подробный разбор объявления и присваивания; числовой и логический литерал; `true/false` | Имя, значение, тип, `new`, `Int/Float/Bool/Text`, `=`, вывод значения | `#variables #types #literals` |
| T06 | Длина текста и поиск; `len`, `concat`, `contains`; байты и UTF-8 как ограничение измерения | `Text`, литерал, ввод и вывод | `#text #console #encoding` |
| T07 | Выражение, приоритет, скобки; `* / div mod`, `!= < > <= >=` | Первое знакомство с арифметикой и сравнением (`+ - ==`), присваивание и числовые типы | `#expressions #arithmetic #comparison` |
| T08 | Условие, ветвь, блок; `if`, `else`, `and`, `or`, `not` | Логическое значение и сравнение | `#conditions #branching #logic` |
| T09 | Повторение, счётчик, условие завершения; `while` | `if`, изменение переменной, блок | `#loops #termination` |
| T10 | Коллекция, элемент, индекс с нуля; `ElementType List`, `[]`, `push` | `len`, `while`, типы и присваивание | `#lists #indexing #loops` |
| T11 | Обход элементов; `iterate ... as ...` | Список и различие элемента с индексом | `#iteration #lists` |
| T12 | Пользовательская функция, параметр, результат, вызов; `fn`, `returns`, `return` | Аргументы и типы | `#functions #parameters #results` |
| T13 | Декомпозиция, ответственность функции, локальная переменная, базовая область видимости | Параметры, результат, функции и блоки | `#decomposition #scope #functions` |
| T14 | Критерий сортировки и простая сортировка обменами | Ввод, `Text List`, `len`, индексное изменение, циклы, функции | `#practice #sorting #console` |
| T15 | Структура, поле, метод, экземпляр; `struct`, `my`, доступ через `.` | Связанные значения и функции | `#structs #methods #data-model` |
| T16 | Неизменяемое значение; `constant` | Объявление и присваивание | `#constants #variables` |
| T17 | `Char`, `Path`, `i8/i16/i32/i64`, `u8/u16/u32/u64`, `f32/f64`; ширина и диапазон типа | Выбор типа по смыслу, литералы; fallible-преобразования раскрываются в T20 | `#types #paths #numeric-width` |
| T18 | Выбор по значению; `when`, `is` | Ветвления и сравнения | `#branching #states` |
| T19 | Именованные варианты, дискриминант; `label`, `tag` | Типы, `when/is` | `#labels #tags #states` |
| T20 | Ошибка как результат; `danger fn`, `ErrorCode`, `return error`, `on error`; проверяемые числовые преобразования | Функции, `label`, диапазон типа | `#errors #contracts #conversion` |
| T21 | Проект, manifest; `Skadi.toml`; CLI `new/check/build/run` | Одиночный файл, рабочий каталог | `#projects #manifest #cli` |
| T22 | Аргументы программы, каталог; `args`, `fs.list`, `fs.join`, `fs.is_dir` | `Path`, `Text List`, обход | `#filesystem #arguments #paths` |
| T23 | Владелец ресурса, заимствование, передача владения, закрытие; `File`, `view/edit/move`, `fs.open`, `close` | Файловый ввод-вывод, `on error`, время жизни | `#resources #ownership #files` |
| T24 | Модуль, экспорт, прямая зависимость; `import`, `local`, `hide`, local packages | Декомпозиция и проект | `#modules #dependencies #visibility` |
| T25 | Анализ, отладка, точка остановки; CLI `format/analyze/debug/tui` | Чтение диагностики и проверка поведения | `#tooling #debugging #diagnostics` |
| T26 | Единицы измерения и прикладная математика; `Time/Duration/ByteSize/Angle`, векторы | Арифметика, точность, выбор типа | `#math #units #vectors` |
| T27 | Бит, маска, сдвиг; семейство `bit*` | Fixed-width числа и модель состояний | `#bits #numeric-width` |
| T28 | Регион, размещение, очистка; `Memory`, `place in`, `clear`, experimental `allow grow/drop` | Время жизни, бюджет памяти | `#memory #regions #resources` |
| T29 | Задача, канал, кооперативная остановка, ограниченное ожидание; `Task/Channel`, `run/wait` | Владение, ошибки, интервалы | `#concurrency #channels #cancellation` |
| T30 | Framebuffer, координаты, цвет, фигура; `Canvas`, `checksum` | Математика и модель данных | `#canvas #graphics #coordinates` |
| T31 | Окно, кадр, снимок ввода; `Window`, `Input`, `Key` | Canvas, ресурс, отзывчивость цикла | `#window #input #frames` |
| T32 | ABI, нативный адаптер; `external fn/struct/danger fn`, `[native]` | Явные контракты, fixed-width типы, сборка | `#ffi #native #abi` |
| T33 | Требования итогового проекта и контракт показаний | Модули, зависимости, ошибки | `#capstone #architecture` |
| T34 | Предсказуемый демонстрационный источник | Проверка расчётов и история данных | `#capstone #testing #data-model` |
| T35 | Источник метрик ОС | C-адаптер, ошибки, контракт данных | `#capstone #metrics #ffi` |
| T36 | Полный цикл опроса и завершения | Время, история, `Task/Channel`, отзывчивость | `#capstone #sampling #concurrency` |
| T37 | Пользовательский режим итогового проекта | Canvas, окно, консоль, платформенные границы | `#capstone #visualization #ux` |
| T38 | Проверка готовности проекта | Сборка, проверки, антипримеры и объяснение архитектуры | `#capstone #validation` |
| G01 | Игровой цикл, столкновение, счёт | Canvas, Input, состояния, координаты | `#game #canvas #input` |
| E01 | Firmware, target, SDK; `embedded prepare` | Сборка, конфигурация и `doctor` | `#embedded #targets #setup` |
| E02 | GPIO, прерывание, прошивка, serial monitor; `on interrupt` | Каналы, ресурсы, экспериментальный ESP32 backend | `#embedded #interrupts #hardware` |

Список фиксирует учебный порядок, а не обещает полноту каждого API в одном уроке.
Точные возможности сверяются со справочником перед написанием главы.
