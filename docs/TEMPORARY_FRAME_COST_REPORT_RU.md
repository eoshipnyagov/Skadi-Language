# COST-02: temporary frames и stack budgets

Дата: 2026-10-08. Область: Rust C backend, служебные temporary records.
Синтаксис, C ABI и runtime cleanup протокол не изменены.

## Что изменено

Прежний budget считал любой вызов и его аргументы, добавлял запас и умножал
результат на число текстовых полей самой большой структуры всей программы.
Так pure scalar/query expressions получали frames, а несвязанная структура
могла увеличивать stack reserve для каждого len/abs.

Новый planner считает owning Text/List results, реальные текстовые fields
owning struct results и явные KR-042 read guards. Budget использует текущие
типы и call signatures. Scalar calls и queries без этих эффектов не создают frame.
Result/argument guards остаются даже у функции с scalar return.
Short-circuit branches суммируются как безопасная верхняя граница; это не
новый interprocedural effect analyzer и не lifetime weakening.

Plain struct/binding copy, непосредственно получающий owner, сам по себе
не является temporary registration. Вложенные factories и защищённые operands
учитываются. Array literals в assignments/parameters получают budget по реальному
элементу; prepared output fallible call не считается ещё одной owned temporary.
Отдельный guard frame Text/Path iteration сохранён.

Call-signature resolution общий с emitter. Capacity planning основан на AST/types,
не на поиске helper names в строке generated C: текстовые literals не влияют на budget.
SC-RT-350 overflow assertion и KR-042 runtime protection не отключены.

## Методика

`tests/temporary_frame_report.rs`: 8192 итерации в четырёх программах;
в каждой объявлена несвязанная структура с 64 Text fields. Она не создаётся
во время работы и нужна для выявления прежнего глобального multiplier.

Counters считают frames, aggregate reserve и peak active reserve. Последние
два — размер служебных arrays/frames, не RSS и не фактическая глубина native stack.
Peak включает frame на calling expression и measurement seams старого backend.
Число frames тоже включает постоянные measurement seams; n-зависимые расходы
дополнительно закреплены отдельными contract tests.

Отдельная plain C сборка без counters измеряет median пяти запусков после warm-up.
Таймер work включает его вызов, payload setup и cleanup, но не launch/output.
GCC `-fstack-usage` отдельно сообщает размер stack frame функции work: это
не сумма всего call chain и не измерение stack high-water mark работающего процесса.
O0/O2 измерены на WSL Linux x86-64, GCC 12.3.0.

Before C-файлы захвачены до изменения planner и повторно перекомпилированы через
`SKADI_FRAME_REPORT_REPLAY=1`. Before и after выполнены последовательно без
параллельных sanitizer tests. CSV, C и Skadi sources, environment — в
`target/frame-cost-report/{before,after}/`.

## Результаты

| Сценарий | Frames до -> после | Peak active reserve, bytes | GCC work stack O0, bytes | GCC work stack O2, bytes |
|---|---:|---:|---:|---:|
| Scalar abs/min | 8196 -> 0 | 15424 -> 0 | 20208 -> 144 | 10816 -> 16 |
| List/Text len queries | 8197 -> 0 | 13888 -> 0 | 23392 -> 224 | 14048 -> 160 |
| Text value reader | 16388 -> 8192 | 16992 -> 56 | 15616 -> 208 | 6256 -> 128 |
| Nested concat | 16388 -> 8192 | 16960 -> 128 | 27952 -> 304 | 18608 -> 240 |

Нужные frames не удалены: Text reader резервирует одну запись; nested concat —
две owned temporary и два reader records, всего четыре записи.
В contract test small struct result с двумя fields и одним Text argument
резервирует три entries, независимо от несвязанной большой структуры.

| Сценарий | Total O0 до -> после, ms | Total O2 до -> после, ms |
|---|---:|---:|
| Scalar | 0.135 -> 0.112 | 0.0144 -> 0.0041 |
| Queries | 0.138 -> 0.094 | 0.0366 -> 0.0295 |
| Reader | 0.348 -> 0.310 | 0.0551 -> 0.0595 |
| Owned concat | 1.522 -> 1.431 | 0.752 -> 0.722 |

Времена небольшие и шумят. Reader O2 в этом замере немного медленнее; общего
CPU-speedup на все операции не обещается. Основное подтверждение — отсутствие
лишних frames и уменьшение nominal/GCC stack budgets, без новых allocations/copies.
Для программ без больших text-bearing structs исходный эффект будет меньше.

## Повторение

```text
cargo test -p skadi-compiler --test temporary_frame_contracts
```

Report opt-in: задать `SKADI_FRAME_REPORT_PHASE=before` либо `after`:

```text
cargo test -p skadi-compiler --test temporary_frame_report -- --nocapture
```

Replay требует сохранённых C выбранной фазы; label before не восстанавливает
старый compiler. Sanitizer builds не используются для timing.
Полный language suite, CLI reinstall и HTML build в этом проходе не запускались.

Приёмка: Windows — 86 selected tests; ASan/UBSan-enabled suites — 142 distinct
tests с leak detection; отдельный TSan worker test зелёный. Числа включают
semantic/shape guards внутри наборов. KR-042 reproducers активны, COST-04
live/peak bounds сохранены. Clippy с `-D warnings`, rustfmt изменённых Rust-файлов,
diff check и проверка синтаксиса sanitizer script прошли.
