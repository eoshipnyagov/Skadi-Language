# Canvas и I/O: safety и стоимость операций

Дата: 2026-10-08. Внутренний fix checkpoint после расширенного type-cost аудита.
KR-043..KR-045 закрыты; COST-08 реализован; COST-06 закрыт только для fs.list/args.

## Контракт геометрии

Используемые raster coordinates, rectangle endpoints и radius должны быть
конечными и находиться в диапазоне **-2147483647..2147483647 до округления**.
Отрицательный radius по-прежнему ошибочен. Rectangle с неположительным размером
по-прежнему ничего не рисует. Positive-size rectangle проверяет также x+width
и y+height. Invalid consumed geometry завершает программу с **SC-RT-330**;
это существующая модель Canvas panic, не новый danger/on error API.

Округление — nearest с половиной от нуля. Проверка и округление используют
double intermediate, даже при f32 входе, чтобы сложение 0.5 не потеряло точность
раньше преобразования. Диапазон намеренно уже int64: максимальная разность
координат, error terms и сумма двух squared radii гарантированно помещаются
в int64_t. Line product при вычислении пропущенной Bresenham phase использует
uint64_t с тем же доказуемо ограниченным входом.

## Coverage и bounded rasterization

- Rect corners, совпавшие edges и circle axes/diagonals смешиваются один раз
  на primitive. Отдельные вызовы рисования могут законно накладываться друг на друга.
- Filled rectangle посещает только пересечение с viewport: O(visible area).
- Rectangle outline посещает только видимые части исходных edges: O(width+height).
  Clipping не создаёт искусственных edges на границе экрана.
- Line сохраняет исходную Bresenham phase и direction; не перезапускает алгоритм
  с округлённых clipped endpoints. Число steps ограничено major axis viewport.
- Small circle сохраняет midpoint path. Для большого radius объединяются
  потенциально видимые minor-axis intervals; integer square root восстанавливает
  midpoint x без обхода skipped offsets. Цена O((width+height) log radius),
  а не O(radius). Общие intervals не создают повторного alpha blending.
- Filled circle проверяет только pixels пересечения bounding box и viewport:
  O(viewport area), без обхода requested radius².

`canvas_geometry_contracts` сравнивает framebuffer с reference line/circle/fill
на 73355 комбинациях за одну optimization configuration. Дополнительно проверены
midpoint x для radii 0..1024, translucent degenerate outlines, huge geometry,
NaN/Infinity и допустимые числовые границы. Обычные операции проверяются O0/O2;
nonfinite cases — O2. GUI и Win32 event loop в этих тестах не запускаются.

## Метрики до и после

Baseline — расширенный аудит перед этими правками. После — постоянные operation
contracts, не wall-clock thresholds. Величины одинаковы в проверенных O0/O2 сборках.

| Операция | До | После |
|---|---:|---:|
| fs.list, 512 имён: allocations | 1025 | 513 |
| fs.list, 512 имён по 10 bytes: explicit copied bytes | 10752 | 5632 |
| fs.list, те же имена: strlen calls | 1024 | 512 |
| Невидимый fill_rect 512×512: attempted pixels | 262144 | 0 |
| Огромный fill_rect на Canvas 8×8, покрывающий экран | requested area | 64 pixels |
| Огромный fill_circle на Canvas 8×8, покрывающий экран | requested bounding area | 64 pixels |
| Diagonal line через Canvas 8×8 | requested line length | 8 steps |

`args()` также закреплён при n=32/128/512: n+1 allocations, n strlen,
11n copied bytes для десятибайтовых аргументов. Отдельного измеренного before
для args нет; старый duplicated path был установлен статически.

fs.list и args получают snapshot прямо из borrowed readdir/argv storage до
следующего изменения источника. List не хранит эти raw pointers. Прежняя
best-effort policy при невозможности сохранить отдельное имя не меняется.
Capacity growth realloc считается отдельно; libc/syscall allocations не входят
в эти counters. Уменьшение counters не объявляется универсальным CPU speedup.

## Литералы и оставшиеся вопросы

KR-043: expected type передаётся в lowering struct field assignments,
ordinary scalar-struct function/method arguments и Canvas vector arguments.
Compound literals используют C representation ожидаемого типа; syntax не меняется.
Original/formatted reproducer sources входят в contextual_literal_contracts.

В отдельной комбинации обнаружен KR-046: method call через view struct parameter
не получает корректного receiver lowering и declaration ordering. Его repro
проходит frontend, но GCC отклоняет C; он не входит в green acceptance.
Исторические воспроизводители прежних дефектов сохранены, а не удалены.

Далее: KR-046, затем Channel fast reject (COST-06), narrow struct/Task ownership
(COST-05), internal/container Text metadata (COST-03) и неохваченные COST-07 paths.
Region block reuse, worker pool, GUI profiling и redesign публичного Text ABI
этим checkpoint не добавляются.

## Приёмка

Windows: 145 различных selected tests зелёные (включая semantic/shape guards
в выбранных наборах). ASan/UBSan-enabled suites: 40 различных tests зелёные,
leak detection включён; geometry contracts дополнительно включают
float-cast-overflow sanitizer. Отдельный TSan args worker contract — 1 passed.
Clippy с -D warnings, rustfmt, diff check и bash syntax check прошли.
Полный compiler suite, HTML build, installed CLI update и GUI manual acceptance
в этот проход не входят. KR-046 отдельно воспроизведён отрицательным GCC build.
