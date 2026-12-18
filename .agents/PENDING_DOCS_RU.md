# Pending documentation changes

Ведёт агент кода. Документацию (`docs/`, `docs-en/`) редактирует другой агент.
Правило этого захода: код-агент не правит docs напрямую, а складывает сюда
готовые формулировки и ссылки, чтобы docs-агент мог внести их без конфликтов.

Формат: дата, файл/раздел, что внести, почему, статус.

## 2026-12-18 — числовой аудит

> Решение LG-NUM-004 принято: текущая C-подобная модель сохраняется.

- [x] `SKADI_NUMERIC_TYPES_RU/EN`: объяснён смысл `div` (раздел «Деление: /,
  div и mod»): `/` type-directed, `div` — явное целочисленное деление, `mod` —
  остаток, `%` нет, `//` — комментарий.
- [ ] `SKADI_NUMERIC_TYPES_RU/EN`: зафиксировать mixed numeric rules
  (N3), constant zero divisor vs runtime overflow (N4), negative integer
  exponent (N6), fixed-width literal arithmetic (N7), когда будут приняты
  решения.
- [x] `SKADI_NUMERIC_TYPES_RU/EN`: N8 — Float `div`/`mod` IEEE behavior
  согласован (раздел «Деление» + Python-таблица).

## 2026-12-18 — стабильный релиз

- [x] `STABLE_RELEASE_READINESS_RU.md` P0 item 1: LG-NUM-004 помечен решённым
  (модель сохраняется); аудит N9/Q5/B9 в `LANGUAGE_AUDIT_RU.md` помечены
  решёнными.
- [x] `STABLE_RELEASE_READINESS_RU.md`, P0 item 3: `atan2`/`images.load_rgba8`
  contract gap закрыт (`builtin_contracts` 5/5).
- [ ] Numeric-сегмент: N3/N4/N6/N7 остаются открытыми (не div/mod).

## 2026-12-18 — UX-находки

- [x] `ca13bb7`: обновлён пример в `SKADI_TASK_MODEL_MVP_CONTRACT_RU.md` —
  семантические ошибки теперь `Semantic error at line N, col M: ...` +
  `source: file:line:col`.
- [x] BOM, VS Code, TUI, `--help`, `skadi new` format, LSP — внесены ранее.

## 2026-12-18 — pop() declaration form

- [x] `SKADI_LISTS_RU/EN` и error-handling: declaration-форма
  `new Type value = values.pop() on error` задокументирована (`1742590`):
  изменяемый список, точный тип элемента, terminating handler, binding не
  виден при ошибке, оба backend'а, assignment-форма остаётся.

## 2026-12-18 — README review

Критичных несоответствий нет: `v1.2.0-rc.4` совпадает с `Cargo.toml`,
локальные ссылки README резолвятся, примеры `safe_div`/`sum_positive` и
Task/Channel запускаются текущим CLI.

- [ ] `README.md`: «What Exists Today» и «Current Status» — два больших
  пересекающихся списка; свести к одному, чтобы они не расходились.
- [ ] `README.md`: в списках возможностей всё ещё есть «math/core support for
  `v1.1`»; решить, историческая ли это строка или обновить до `v1.2`.
- [ ] `README.md`: при желании добавить текущие факты — checked Unicode
  backend по умолчанию, семантические ошибки `file:line:col`,
  declaration-форма `List.pop()`, VS Code syntax extension (без LSP).
- [ ] Не менять предупреждение о том, что published release может отставать
  от source build, пока это не проверено по фактическому релизу.
