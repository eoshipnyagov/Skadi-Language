# UX ядра: ошибки, копии и учебные задачи

Сверка 2026-10-14. Реализованные изменения и предложения разделены явно.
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
| Whole-file write | Int status, без on error | Рассмотреть checked write с обязательным handler; переход ещё не одобрен |
| Неверный индекс Text/List, integer overflow, invalid resource lifecycle | Runtime diagnostic / остановка | Ошибка программы: не скрывать пустой строкой или нулём |
| NaN/Infinity и вещественные области | IEEE/math.h, явные queries | Сохранить математическую модель; checked domain helpers только при прикладной необходимости |
| Memory allocation | Creation/placement/danger boundaries; иначе остановка | Согласовать единые правила recovery без скрытого rollback |

On error не универсальный try/catch. Нужно разобрать EOF, отсутствующий файл,
неверный UTF-8, short/failed write, пустой pop, bounds и OOM на коротких программах.
Не менять все формы одновременно: сначала поведение, стоимость и сообщения.
Проверить также fs.is_dir: false может обозначать отсутствие каталога/ошибку,
а не отдельное проверенное filesystem состояние.

## 2. View и игра-полигон

Показать разницу между самостоятельной копией и чтением original binding;
проверять подсказки на настоящих алгоритмах. Не предлагать view только потому,
что список большой: нужный независимый snapshot является осмысленной семантикой.

Игра-полигон должна измерять полную программу и отдельные операции: число
allocations, объём копий, региональный бюджет, затраты clear/grow и Task/Channel
snapshots. Сравнить frame scratch, долгоживущие данные и копии между ними.
Не перепроектировать Memory без этих результатов. Разработка игры ведётся
отдельно; эта страница не создаёт ещё один игровой проект.

## 3. Вложенная запись: предложение, ещё не реализация

Сейчас чтение внутреннего списка как значения создаёт копию:

```skadi
new Int List List matrix = [[1, 2], [3, 4]]
new Int List row = matrix[0]
row[1] = 99
matrix[0] = row
```

Без последней строки matrix остаётся прежней. Чтение `matrix[0][1]` допустимо;
запись `matrix[0][1] = 99` пока не представлена текущим indexed-lvalue AST.

Предлагается естественная запись в original container, без implicit whole-row
copy. Все индексы вычисляются один раз слева направо, затем RHS; bounds каждого
уровня проверены. View запрещает запись. Allocator конечного owner сохраняется;
при OOM подготовки нового payload старый элемент остаётся целым. Проверить
side-effect RHS, aliasing, pop/grow внутри RHS и изменение container до commit.
Не сохранять сырой pointer в backing через вычисление RHS: оно может заменить
или увеличить список. Перед записью разрешить путь снова и проверить актуальные
bounds; точное поведение таких side-effect выражений входит в review контракта.
Не обещать транзакционный rollback внешних эффектов или одновременно всей матрицы.

## 4. Учебный бюджет задач: обсуждение, не реализовано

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
