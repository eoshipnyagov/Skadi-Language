# Руководство по стилю диагностических сообщений

Этот документ определяет канонический user-facing формат diagnostics для стадий компилятора и runtime Skadi.

## Канонический формат

`<Kind> error at line <L>, col <C>[, index <I>]: [<CODE>] <message>`

Где:

- `<Kind>` — один из: `Lex`, `Parse`, `Semantic`, `Codegen`, `Runtime`
- `<CODE>` — опционален, но желателен (`SC-LEX-001`, `SC-PARSE-003`, `SC-SEM-020`)
- `line`/`col` — 1-based source coordinates, когда они доступны
- `index` — опциональный token index (сейчас используется в parser entry diagnostics)
- `<message>` — короткое, прикладное и точное описание ошибки

Если location data недоступны:

`<Kind> error: [<CODE>] <message>`

## Соглашения по сообщениям

- Начинать с lowercase, если только не используется имя языкового символа (`ErrorCode`, `Int` и т.д.).
- Предпочитать domain-specific phrasing:

  - `use-before-definition`
  - `type mismatch in assignment`
  - `unknown function 'foo'`
- Связанные имена символов брать в одинарные кавычки.
- Не допускать stack-trace style или внутренний debug noise в user-facing сообщениях.

## Примеры

- `Lex error at line 3, col 12: [SC-LEX-001] unexpected character '@'`
- `Parse error at line 5, col 1, index 14: [SC-PARSE-003] expected '{' after 'if' condition.`
- `Semantic error at line 9, col 7: [SC-SEM-020] type mismatch in assignment to 'x': cannot assign Bool to Int.`

## Карта semantic codes (текущее состояние)

- `SC-SEM-010` — redeclaration in scope
- `SC-SEM-011` — invalid self-referential initialization
- `SC-SEM-012` — use-before-definition
- `SC-SEM-020` — type mismatch
- `SC-SEM-030` — unknown function
- `SC-SEM-031` — argument count mismatch
- `SC-SEM-032` — argument type mismatch
- `SC-SEM-033` — builtin argument mismatch
- `SC-SEM-040` — invalid semantic context
- `SC-SEM-050` — return-path/return-form rule
- `SC-SEM-051` — `ErrorCode` label/variant rule
- `SC-SEM-060` — Memory placement/clear rule
- `SC-SEM-061` — Memory lifetime/escape rule
- `SC-SEM-062` — Memory capability misuse
- `SC-SEM-070` — Task lifecycle/context/boundary rule
- `SC-SEM-071` — Task capability misuse
- `SC-SEM-080` — Channel type/message/lifecycle rule
- `SC-SEM-900` — internal semantic consistency error

## Backend и runtime codes

Backend/runtime error без source location использует форму:

`<Kind> error: [<CODE>] <message>`

Текущие и зарезервированные классы:

- `SC-CG-301` — frontend-форма без реализованного lowering; активный gate
  для nested List fields, которым ещё нужен recursive container backend
- `SC-CG-302` — `Int` literal не помещается в выбранную project/target width
- `SC-CG-303` — языковая форма не имеет capability на выбранном target
- `SC-RT-301..305` — task creation/join/state/stop/completion-synchronization failures
- `SC-RT-311..313` — channel allocation/capacity/synchronization failures
- `SC-RT-314` — unhandled operation on a closed Channel
- `SC-RT-315` — unhandled cancellation of a blocking Channel operation
- `SC-RT-340` — bit index/shift count outside the fixed-width value
- `SC-RT-350` — integer overflow, division by zero или другая недопустимая
  целочисленная арифметика во время выполнения
- `SC-RT-351` — чтение/запись по индексу вне границ List, включая отрицательный
  индекс и пустой список
- `SC-RT-355` — чтение Text по индексу вне символьных границ, включая
  отрицательный индекс и пустой Text; не возвращает NUL-заглушку
- `SC-AN-101..104` — structured blocking/timed Channel analysis facts
- `SC-AN-301..322` — ownership, resource, Task и Memory lifecycle facts, включая timed Task wait
- `SC-AN-401` — advisory: читающий List-параметр обычной функции может использовать view; без auto-fix и изменения семантики
- `SC-AN-201` — structured incomplete `when` analysis fact

Runtime code считается публичным только после появления соответствующего runtime
пути и regression test. До этого он является зарезервированным design contract.

## Карта parse codes (текущее состояние)

- `SC-PARSE-001..003` — parser entry/wrapper diagnostics (`parser/mod.rs`)
- `SC-PARSE-101..148` — statement-level parser diagnostics (`parser/statements.rs`)
- `SC-PARSE-201..226` — expression parser diagnostics (`parser/expressions.rs`)
- `SC-PARSE-227` — ожидался `external` перед внешним объявлением
- `SC-PARSE-228` — параметры `external fn` не являются явно типизированными value-параметрами
- `SC-PARSE-229` — после сигнатуры `external fn` обнаружено тело или иной лишний токен
- `SC-PARSE-230` — `external` поставлен перед неподдерживаемым видом объявления
- `SC-PARSE-231` — `external struct` содержит метод вместо чистого field layout
- `SC-PARSE-232` — у `external resource` отсутствует корректное имя типа
- `SC-PARSE-233` — после имени `external resource` обнаружен лишний синтаксис
- `SC-PARSE-234` — после `on error` типизированного объявления отсутствует `{`

### Диапазоны parse codes

- `SC-PARSE-10x` — block/function structure и ожидания сигнатур
- `SC-PARSE-11x` — structural expectations для loop/when
- `SC-PARSE-12x` — ожидания для `if/while/loop/return`
- `SC-PARSE-13x` — shape expectations для assignment и danger-call
- `SC-PARSE-14x` — structural expectations для declaration/on-block
- `SC-PARSE-20x` — ожидания expression parser и unexpected tokens
