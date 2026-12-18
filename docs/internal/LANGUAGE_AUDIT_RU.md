# Аудит языковых сегментов

Статус: **рабочий реестр**, второй сегмент в работе.
Дата: 2026-11-30.
Назначение: систематически проверять, что язык обещает, что реально делает,
насколько это skadi-way и чем покрыто. Отдельно фиксируются **недокументированные
поведения** — даже если они намеренные.

## Протокол

Для каждого сегмента:

1. Собрать канонические и переходные формы из публичных RU/EN-доков.
2. Пройти parser → semantic → codegen → runtime и записать реальные правила,
   включая backend-различия.
3. Сопоставить docs и реализацию: найти расхождения и **поведение, которого нет
   в доках**.
4. Сравнить с 2–3 языками: не изобретаем ли колесо, какие классы ошибок известны,
   чем Skadi сознательно отличается.
5. Проверить тесты: какие обещания покрыты, какие нет.
6. Вынести решения: `fix`, `document`, `accept`, `reject`, `needs RFC`.
7. Обновить публичные доки/бэклог только после решения.

Классы находок:

- `D` — документировано и подтверждено;
- `U` — реализовано, но не документировано;
- `X` — docs и реализация расходятся;
- `T` — пробел в тестах;
- `Q` — дизайн-вопрос, нужно решение.

## Реестр

| Сегмент | Статус | Карточка |
|---|---|---|
| Fallible declarations / `on error` | основной проход завершён; A10 и Q2 открыты | ниже |
| Числа и конверсии | в работе | ниже |
| Структуры, places, field access | не начат | — |
| Пути и FS | не начат | — |
| Списки и Text | не начат | — |
| Управление потоком | не начат | — |
| Модули и видимость | не начат | — |
| Task/Channel/Memory | не начат | — |
| Canvas/Visual | не начат | — |
| CLI и tooling | не начат | — |

---

# Сегмент 1: fallible declarations / `on error`

## 1. Формы

- `value = operation() on error { ... }` — assignment;
- `new Type value = operation() on error { ... }` — declaration;
- `operation() on error { ... }` — statement;
- именованный handler `on error failure { ... }`;
- `danger fn` + `return error Variant`;
- `on error` у checked builtins (`read`, `write`, `split`, `as_*`, `fs.list`,
  `File.*`, Channel/Task/Memory);
- `pass` в handler;
- loop-control в declaration handler (новое).

## 2. Что обещают документы

Основные источники: `SKADI_ERROR_HANDLING_RU/EN`, `SKADI_FUNCTIONS_ERRORS_RU/EN`,
`SKADI_CONTROL_FLOW_RU/EN`, quick reference, `SKADI_SYNTAX_STATUS`.

| Обещание | Где |
|---|---|
| handler выполняется только при отказе, success его пропускает | error-handling |
| named handler даёт `ErrorInfo` с `.reason` и `.matches(ErrorCode.X)` | error-handling |
| имя handler выбирает автор; вложенному нужно другое имя | error-handling |
| binding declaration существует только после success | error-handling, syntax status |
| declaration handler обязан завершить путь: `return`/`return error`; в цикле — `break`/`continue` | error-handling (обновлено) |
| assignment сохраняет прежнее значение при отказе; handler может продолжить | error-handling |
| statement handler может `pass` | error-handling |
| `return error` только в `danger fn`; `Ok = 0` обязателен | functions-errors |
| `on error` не общий try/catch; bounds/overflow не перехватываются | error-handling |
| named handlers только desktop Unicode | error-handling |

## 3. Реализация

- parser: `on error [name] { ... }` для declaration/assignment/statement и
  специализированных форм (`memory`, `place`, `wait`).
- semantic:
  - `Statement::VarDecl` fallible path: требует явный тип, непосредственный
    `danger fn` call, завершающий handler, binding после success;
  - `Statement::Assignment`: цель уже существует, при отказе значение
    сохраняется; handler может продолжить;
  - `Statement::ExpressionStatement`: операция без результата;
  - `danger fn`: `return error` только внутри, все пути завершаются;
  - `ErrorInfo`/`ErrorReason`: поля, `matches`, scoping, immutable;
  - handler termination: `block_guarantees_handler_exit` (loop-control),
    отдельно от `block_guarantees_termination` (danger/loop ownership).
- codegen: `recovery_attempt`, `propagate_failure`, `unwind_failure`,
  cleanup-слой; `sk_unicode_failure`; ErrorInfo snapshot.
- runtime: `SkUnicodeFailure`, `SkUnicodeTextError`, ErrorInfo/ErrorReason.

## 4. Тесты

| Область | Файлы |
|---|---|
| три формы, сохранение состояния, EOF/empty/UTF-8 | `error_model_contracts` |
| named handler, scoping, `matches`, `.code`, вложенность | `error_details` |
| recovery lowering, zero ErrorCode, очистка | `unicode_recovery_lowering` |
| fault matrix | `fault_contracts`, `support/fault_cases` |
| declaration termination, constant, typed handlers | `checked_channel_declarations` |
| loop-control в declaration handler | `fallible_handler_loop_control` |
| field assignment/qualified places | `qualified_places` |
| danger ABI/external | `c_abi_model`, `unicode_c_abi` |

## 5. Сравнение

| Язык | Модель | Отличие Skadi |
|---|---|---|
| Rust | `Result<T,E>` + `?` | Skadi не пробрасывает неявно: каждый вызов требует видимого handler. Нет `?`. |
| Swift | `throws` + `do/catch` | Skadi типизирует `ErrorCode` и даёт `ErrorInfo`, но не вводит единый `Error` protocol/catch-all. |
| Zig | error union + `try`/`catch` | Похожая идея явного отказа; Skadi запрещает default-значение для declaration и требует завершения пути. |
| Go | `if err != nil` | Skadi группирует recovery в блок и сохраняет binding-модель; нет error-interface. |

Сознательные отличия Skadi: отказ виден в месте вызова, нет неявного
проброса, нет default-значения для новой переменной, handler обязан завершить
путь. Это последовательно skadi-way.

## 6. Находки

### D — подтверждено

- D1: три формы и их поведение при отказе (docs + tests).
- D2: named handler, `ErrorInfo.reason`, `matches`, immutable/scoped (docs + tests).
- D3: declaration binding только после success, handler не видит binding
  (docs + tests).
- D4: assignment сохраняет старое значение; statement handler может `pass`
  (docs + tests).
- D5: `on error` не ловит bounds/overflow (docs + tests).
- D6: loop-control в declaration handler (docs + tests, новый RFC).

### U — недокументировано, найдено

**U1. `return error Ok` — это успех, а не ошибка.** *(решено: отклонять)*
`Ok = 0`; codegen считает статус 0 успехом. `danger fn f() { return error Ok }`
возвращал успешный результат, handler не вызывался. Это выглядело как C-status,
а не семантика ошибки. Теперь semantic отклоняет `return error` для любого
варианта `ErrorCode` со значением `0`:
«ErrorCode value 0 is the success status; return a value instead.»

**U2. Fallible declaration требует непосредственного `danger fn` call.**
`new Int value = make() + 1 on error { ... }` отклоняется:
«requires a direct danger fn call before 'on error'». Docs говорят
`operation()`, но не фиксируют запрет выражения. Нужно документировать.

**U3. `constant` нельзя инициализировать fallible-объявлением.**
`constant Int value = make() on error { ... }` даёт SC-SEM-040
«fallible declaration must use 'new'; a constant cannot be initialized through
an out parameter». Docs не упоминают. Формулировка «out parameter» — C-ABI-термин,
не skadi-way; диагностику стоит переписать.

**U4. Fallible-присваивание полю поддерживается.**
`obj.field = danger() on error { ... }` работает и сохраняет старое значение;
docs описывают только `value =` и не упоминают поля/квалифицированные places.
Нужно документировать и покрыть тестом на сохранение значения.

**U5. Fallible index assignment не поддерживается.**
`xs[0] = danger() on error { ... }` падает с parse error. Docs не говорят,
что это ограничение; нужна явная фраза/диагностика.

**U6. Имя error-binding не может конфликтовать с существующим именем.**
`new Int failure = 1; ... on error failure { ... }` → SC-SEM-010
«error binding 'failure' conflicts with an existing name». Docs лишь говорят,
что имя выбирает автор и вложенному нужно другое; запрет shadowing не описан.

**U7. ErrorInfo/ErrorReason — закрытая поверхность.**
Нет `.code`, нет `==` для ErrorInfo, `matches` принимает только ErrorCode,
`ErrorReason` нельзя объявить своим `tag`, сравнивать с Int нельзя.
Docs описывают `.reason`/`matches`, но не перечисляют эти ограничения.
Нужно либо документировать, либо сделать surface явным.

**U8. Handler’ы специализированных форм.**
`memory(...)`, `place in ...`, `wait ... for ...` принимают named handler;
`timed_out`/`stopping` доступны только в соответствующем контексте. Docs
перечисляют операции, но не показывают форму `on error failure` для этих
случаев. Скорее docs-gap.

**U9. Ошибка «direct danger fn call» и «constant cannot be initialized through
an out parameter» используют implementation-лексику.**
Первое — нормальное правило, второе — C-ABI-утечка. Нужна skadi-way формулировка:
«fallible declaration creates a new binding; initialize a constant separately».

### T — пробелы тестов

- T1: нет теста, что `new Int value = make() + 1 on error` отклоняется
  (U2). **Закрыто:** `error_contract_audit::fallible_declaration_requires_a_direct_danger_call`.
- T2: нет теста на сохранение старого значения для **field** assignment
  (U4). **Закрыто:** `error_contract_audit::field_assignment_preserves_the_old_value_on_failure`.
- T3: нет негативного теста на index assignment с `on error` (U5).
  **Закрыто:** `error_contract_audit::index_assignment_rejects_on_error_with_a_clear_diagnostic`.
- T4: нет теста на `return error Ok` как **документированного** контракта;
  текущий тест кодирует legacy-поведение, но docs молчат (U1).
  **Закрыто:** `tests/return_error_contracts.rs` проверяет отказ, а
  `unicode_recovery_lowering` обновлён на негативный сценарий.
- T5: нет теста, что `ErrorInfo` можно передать в обычную функцию/скопировать
  (docs обещают; U7). **Закрыто:** `error_contract_audit::error_info_can_be_passed_to_an_ordinary_function`.
- T6: нет теста на named handler для `place in`/`memory`/`wait` в runtime
  (только parse/format). **Закрыто частично:**
  `error_contract_audit::specialized_forms_accept_named_handlers` компилирует
  `memory`/`place`; runtime-сценарий отказа отдельно в `error_details`.

### Q — дизайн-вопросы

- Q1: `return error Ok` — **решено: reject**. Semantic отклоняет вариант
  `ErrorCode` со значением 0; docs и тесты обновлены.
- Q2: нужен ли `.code` у `ErrorInfo` для диагностики/логирования, или
  `reason`+`matches` достаточно?
- Q3: field/index assignment с `on error` — расширять index или явно
  ограничить field? Сейчас поведение асимметрично.
- Q4: shadowing error-binding — **решено: запрет остаётся**; он описан в
  error-handling.

## 7. Решения (предложение)

| ID | Находка | Решение | Действие |
|---|---|---|---|
| A1 | U1 `return error Ok` | **implemented: reject** | semantic отклоняет вариант со значением 0; тест `return_error_contracts` |
| A2 | U2 direct call | **implemented: document** | добавлено в error-handling RU/EN |
| A3 | U3 constant | **implemented: document + reword** | диагностика больше не говорит «out parameter»; docs обновлены |
| A4 | U4 field assignment | **implemented: document + test** | error-handling + `error_contract_audit` |
| A5 | U5 index assignment | **implemented: document + diagnostic** | SC-PARSE-235 и docs |
| A6 | U6 shadowing | **implemented: document** | error-handling RU/EN |
| A7 | U7 ErrorInfo surface | **implemented: document** | error-handling RU/EN |
| A8 | U8 specialized handlers | **implemented: document** | примеры `memory`/`place`/`wait` |
| A9 | T1–T6 | **implemented** | `return_error_contracts`, `error_contract_audit` |
| A10 | Q3 field/index | needs RFC | решить, расширять ли index |

## 8. Итог по сегменту

**Skadi-way:** в целом да — отказ виден в месте вызова, нет неявного проброса,
binding только после success, declaration требует завершения пути. Это
последовательная и читаемая модель.

**Главные риски:** C-ABI-лексика в диагностике constant (исправлена),
недокументированные ограничения ErrorInfo (задокументированы) и асимметрия
field/index assignment (field поддержан и описан, index ограничен и требует RFC).
`return error Ok` больше не риск: semantic отклоняет его.

**Следующий шаг:** A10 — отдельный RFC по index assignment. Затем — сегмент
«числа и конверсии».

---

# Сегмент 2: числа и конверсии

## 1. Формы

- `Int` (ширина из `[numeric] int`, desktop `i32`) и fixed-width
  `i8/i16/i32/i64/u8/u16/u32/u64`;
- `Float`/`f32`, `f64`;
- десятичные, двоичные, восьмеричные, шестнадцатеричные литералы и `_`;
- арифметика `+ - * / div mod ^`, unary `-`; `%` отсутствует;
- сравнения, `min`/`max`/`clamp`/`abs`;
- checked conversions `as_i*`, `as_u*`, `as_f32`, `as_f64`, `as_int`;
- checked overflow, wrapping fixed-width;
- `to_text`/`output` для чисел (форматирование — отдельная граница).

## 2. Что обещают документы

Источники: `SKADI_NUMERIC_TYPES_RU/EN`, `SKADI_MATH_RU/EN`,
`SKADI_LANGUAGE_BASICS_RU/EN`, quick reference, `SKADI_BITS_*`.

| Обещание | Где |
|---|---|
| `Int` настраивается, fixed-width для ABI/битов | numeric-types |
| полный диапазон i64/u64 в литералах; выход за диапазон target — ошибка | numeric-types |
| `Int -> Float` — widening; между fixed-width implicit casts нет | numeric-types |
| checked conversions не усекают: только конечное целое в диапазоне | numeric-types |
| `as_int` — checked conversion в target Int | numeric-types |
| overflow/деление на ноль — runtime `SC-RT-350` | numeric-types |
| `wrapping_*` только fixed-width | numeric-types |
| `abs` сохраняет тип; `abs(signed min)` — runtime error | math |
| `min`/`max`/`clamp` сохраняют целый результат, если все аргументы целые | math |
| `div`/`mod` — checked для целых, IEEE для Float; `%` нет | quick reference, basics, numeric-types |

## 3. Реализация

- literal parsing/range checks: `src/parser`, numeric literal lowering;
- semantic: `numeric` operation typing, implicit Int→Float, checked conversion
  validation, division-by-zero constants;
- codegen: `numeric_support`, `unicode_lowering`, checked arithmetic helpers;
- runtime: `SC-RT-350` (overflow, zero divisor, abs min, division overflow),
  fixed-width wrapping;
- `as_int` uses target `Int` width from profile;
- `%` парсится как infix-оператор, но semantic сразу отклоняет его с подсказкой
  использовать `mod`; в документации `%` больше нет.

## 4. Тесты

| Область | Файлы |
|---|---|
| checked conversions, fractional/NaN/Inf/range | `numeric_contracts` |
| configured Int width, as_int range, min literal | `configured_numeric_audit` |
| fixed-width arithmetic/bit failures, zero divisor | `numeric_contracts` |
| bit operations | `bit_model` |
| applied Duration/ByteSize/Angle algebra | `applied_algebra*` |
| vector/math IEEE edges | `numeric_contracts` |
| numeric literal/range coverage | `unicode_numeric_sources` |
| `%` rejection, signed div/mod | `numeric_audit` |

## 5. Сравнение

| Язык | Целочисленное деление/остаток | Преобразования | Литералы |
|---|---|---|---|
| Rust | `/` и `%` усекают к нулю; remainder имеет знак делимого; overflow panic в debug | `as` усекает, checked API отдельно | экспонента в float-литералах |
| Zig | `@divTrunc`, `@rem`; safety checks | явные builtins/`@intCast` | экспонента |
| Swift | `/` и `%` усекают; remainder знак делимого; overflow trap | явные initializers, проверяемые | экспонента |
| C | `/` и `%` усекают; `INT_MIN / -1` и `% 0` — UB | неявные/усекающие | экспонента |
| Skadi | `div`/`mod` усекают, checked для целых; `%` нет | checked, без усечения | экспонента не поддержана |

Skadi сознательно отличается checked-арифметикой и точными конверсиями.
Отрицательный remainder теперь задокументирован; `%` удалён из docs.

## 6. Находки

### U — недокументировано/расхождение

**N1. `%` обещан, но не работает.** *(решено: удалён из docs)*
`7 % 2` давал `SC-SEM-020` «unsupported type Unknown»; `%` отсутствовал в
semantic operation match, хотя quick reference и basics перечисляли его.
Решение: `%` не нужен, docs переведены на `mod`; semantic теперь даёт явную
подсказку «use 'mod' for the remainder», а `concurrency_cost_contracts`
мигрирован на `mod`.

**N2. Знак `div`/`mod` не описан.** *(задокументировано)*
Фактически: `-7 div 2 = -3`, `-7 mod 2 = -1`, `7 mod -2 = 1` — усечение к
нулю, remainder имеет знак делимого. Это совпадает с Rust/Swift/C; теперь
зафиксировано в numeric-types и basics, для Python приведена таблица отличий.

**N3. Смешанные числовые операции не описаны.**
Фактически:
- `Int + i32` — ошибка «cannot mix integer types Int and I32»;
- `Int + Float`, `Float + f64` — работают и дают float-результат;
- `Int == i32`, `1 == 1.0` — работают;
- `min(1, 2.0)`/`clamp(1, 0.0, 2.0)` — возвращают Float.
Docs говорят только про `Int -> Float` widening и отсутствие implicit casts
между fixed-width; правила сравнений и math-функций не зафиксированы.

**N4. Constant zero divisor — compile-time, overflow — runtime.**
`1 div 0` — `SC-SEM-020` «zero divisor»; `2147483647 + 1` компилируется и
падает runtime `SC-RT-350`. Docs говорят про runtime `SC-RT-350` для
overflow и деления на ноль, не упоминая constant folding.

**N5. Экспоненциальные литералы не поддерживались.** *(решено: реализовано)*
`1.5e2`, `1e40` ранее давали parse error. Теперь лексер принимает
`1e3`, `1.5e-2`, `1.5E+2`; литерал с экспонентой считается вещественным.
`1e40` в `Float/f32` отклоняется semantic с требованием `f64`; в `f64`
работает. Документировано в numeric-types.

**N6. Отрицательный целый показатель степени.**
`2 ^ -1` — compile-time semantic error; `2 ^ e` при `e = -1` — runtime
`SC-RT-350` «negative integer exponent». Docs описывают `^` как степень, но
не правило для negative exponent.

**N7. Fixed-width literal inference в арифметике не описано.**
`new i32 b = 2; b + 2` работает; `Int + i32` — нет. Docs говорят, что
подходящий литерал можно записать в fixed-width, но не описывают, как
литерал участвует в смешанной арифметике.

**N8. `div`/`mod` перегружены для Float, хотя docs называют их
целочисленными.** *(задокументировано, дизайн-вопрос открыт)*
`7.5 div 2.0 = 3.75`, `7.5 mod 2.0 = 1.5`; `1.0 div 0.0 = inf`,
`1.0 mod 0.0 = nan`. Теперь quick reference/basics/numeric-types явно
разрешают Float и описывают IEEE-поведение. Остаётся вопрос, нужен ли
отдельный `div` на Float, если он совпадает с `/`.

**N9. Замысел `div`/`mod` не записан; текущая семантика C-подобная, не
Python-трио.** *(решено — LG-NUM-004: модель сохранена)*
`div`/`mod` присутствуют уже в исходном baseline компилятора (`c810314`);
`f9a7d6c` («stabilize numeric model and checked arithmetic») формализовал их,
но не оставил RFC/backlog-записи с обоснованием. Ни в docs, ни в истории не
найдено записи о намерении «остаток + целочисленное деление как в Python +
полное деление». Фактически сейчас:
- `/` на двух целых усекает к нулю (`-7 / 2 == -3`);
- `div` на целых тоже усекает к нулю (`-7 div 2 == -3`);
- `mod` имеет знак делимого (`-7 mod 2 == -1`);
- полного деления для двух целых, возвращающего Float, нет.
То есть `div` на целых сейчас дублирует `/`, а Python-семантики (`//` floor,
`%` sign divisor, `/` true division) нет. `//` нельзя использовать как
оператор в Skadi: это начало строкового комментария; `div`/`mod` — естественные
слова для Python-трио, но менять их семантику нужно отдельным решением/RFC.
**Решено (LG-NUM-004):** текущая C-подобная модель сохраняется; `div` — явное
имя целочисленного деления (на целых совпадает с `/`, на Float следует `/`),
`mod` — остаток. Смысл `div` задокументирован в `SKADI_NUMERIC_TYPES_RU/EN`.

### T — пробелы тестов

- T1: нет теста на `%` (N1). **Закрыто:** `numeric_audit::percent_points_to_mod_instead_of_unknown_type`.
- T2: нет тестов на знак `div`/`mod` для отрицательных значений (N2).
  **Закрыто:** `numeric_audit::div_and_mod_truncate_toward_zero`.
- T3: нет тестов на смешанные `Int`/`i32`/`Float`/`f64` сравнения и math (N3).
- T4: нет теста на различие constant zero divisor vs overflow (N4).
- T5: нет теста на exponent literals (N5). **Закрыто:**
  `numeric_audit::exponent_literals_are_supported`,
  `exponent_literal_respects_float_range`.
- T6: нет теста на negative exponent constant/variable (N6).
- T7: нет теста на fixed-width literal в смешанной арифметике (N7).

### Q — дизайн-вопросы

- Q1: `%` — **решено: убрать**. Docs используют `mod`; semantic даёт
  подсказку; `concurrency_cost_contracts` мигрирован.
- Q2: нужны ли экспоненциальные литералы, или это осознанное ограничение?
- Q3: mixed numeric comparisons/math — формализовать таблицу или запретить
  смешивание, кроме Int→Float widening?
- Q4: constant zero divisor — оставить compile-time ошибкой и описать это?
- Q5: `div`/`/`/`mod` — **решено:** оставить C-подобное усечение и
  задокументировать `div` (LG-NUM-004); `//` недоступен как оператор из-за
  комментариев.

## 7. Решения (предложение)

| ID | Находка | Решение | Действие |
|---|---|---|---|
| B1 | N1 `%` | **implemented: remove** | docs на `mod`, semantic hint, тест |
| B2 | N2 sign div/mod | **implemented: document** | numeric-types, basics, Python-таблица |
| B3 | N3 mixed numeric | document or tighten | таблица правил |
| B4 | N4 constant zero divisor | document | compile-time vs runtime |
| B5 | N5 exponent literals | **implemented: support** | lexer + docs + `numeric_audit` |
| B6 | N6 negative exponent | document | compile-time/runtime правило |
| B7 | N7 fixed literal arithmetic | document | примеры |
| B8 | T1–T7 | add tests | `numeric_audit`; остальные по мере решений |
| B9 | N9 div/true division | **resolved: keep C-like, document div** | numeric-types, раздел «Деление» |

## 8. Итог по сегменту

**Skadi-way:** checked-арифметика и точные checked-конверсии — сильная и
последовательная часть. `div`/`mod` как явные слова читаются лучше C-style
операторов; `%` убран, для Python-перехода добавлена таблица отличий.

**Главные риски:** отсутствие формальных правил смешивания чисел;
compile-time/runtime асимметрия zero divisor; перегрузка `div`/`mod`
для Float. Экспоненциальные литералы теперь поддержаны.

**Следующий шаг:** решения по N3/N4/N6/N7 и Q2–Q4, затем документация и
тесты. Отдельный вопрос — семантика `div`/`/` в духе Python (floor + true
division) vs текущая C-подобная checked integer division.
