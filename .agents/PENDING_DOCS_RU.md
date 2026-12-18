# Pending documentation changes

Ведёт агент кода. Документацию (`docs/`, `docs-en/`) редактирует другой агент.
Правило этого захода: код-агент не правит docs напрямую, а складывает сюда
готовые формулировки и ссылки, чтобы docs-агент мог внести их без конфликтов.

Формат: дата, файл/раздел, что внести, почему, статус.

## 2026-12-18 — числовой аудит

> Решение LG-NUM-004 принято: текущая C-подобная модель сохраняется, менять
> семантику `/`, `div`, `mod` не нужно. Нужно только объяснить смысл `div`.

- [ ] `SKADI_NUMERIC_TYPES_RU/EN`: объяснить, зачем нужен `div` при текущей
  модели. Формулировка-основа:
  - `/` type-directed: для `Int`/fixed-width это целочисленное деление с
    усечением к нулю, для `Float`/`f64` — полное деление;
  - `div` — явное имя для целочисленного деления; на целых он совпадает с `/`,
    но выражает намерение и образует пару с `mod`; на `Float` следует `/`;
  - `mod` — остаток; `%` в языке нет, `//` — комментарий;
  - `div` не является вторым округлением и не меняет семантику `/`.
- [ ] `SKADI_NUMERIC_TYPES_RU/EN`: зафиксировать mixed numeric rules
  (N3), constant zero divisor vs runtime overflow (N4), negative integer
  exponent (N6), fixed-width literal arithmetic (N7), когда будут приняты
  решения.
- [ ] `SKADI_NUMERIC_TYPES_RU/EN`: N8 — Float `div`/`mod` IEEE behavior
  уже описано в текущих docs; проверить согласованность с решением LG-NUM-004.

## 2026-12-18 — стабильный релиз

- [ ] Внутренний документ готовности и LG-NUM-004: решение принято —
  семантика сохраняется; обновить статус с «важный техдолг» на
  «решено/оставить как есть», а в аудите N9/B9 зафиксировать объяснение `div`.
  Docs-агенту нужна только эта правка.
- [x] `STABLE_RELEASE_READINESS_RU.md`, P0 item 3: `atan2`/`images.load_rgba8`
  contract gap закрыт тестами (`builtin_contracts` 5/5); строку документа
  обновил 2026-12-18 (пробел помечен закрытым, inventory gate зелёный).
- [ ] Внутренний аудит N9/LG-NUM-004 остаётся открытым; не считать numeric
  сегмент закрытым до решения по `/`/`div`/`mod`.

## 2026-12-18 — UX-находки

- [ ] После `ca13bb7` семантические ошибки показывают `line`/`col` и
  `source: file:line:col`; проверить примеры в docs, где показан голый
  `Semantic error:` (например, `SKADI_TASK_MODEL_MVP_CONTRACT_RU.md`), и при
  необходимости обновить формат.

- [x] BOM: внесено в `SKADI_LANGUAGE_BASICS_RU.md` (раздел «Исходный файл и
  выполнение»): ведущий UTF-8 BOM в начале файла допустим.
- [x] VS Code: внесено в `SKADI_INSTALLATION_RU.md` (раздел «Редактор VS Code»):
  сборка VSIX через `npx @vscode/vsce package --allow-missing-repository` и
  установка `code --install-extension`.
- [x] TUI: интерактивный сценарий уже покрыт разделом TUI в
  `SKADI_CLI_REFERENCE_RU.md`; новых багов не выявлено — отдельная правка не
  нужна.
- [x] `--help`: внесено в `SKADI_CLI_REFERENCE_RU.md` (после таблицы команд):
  `--help` у подкоманд печатает общую справку и не выполняет действие команды.
- [x] `skadi new` шаблон проходит `format --check` (исправлено кодом `9466c58`);
  docs-правка не нужна.
- [x] LSP/VS Code diagnostics — помечено как будущий этап (раздел «Редактор
  VS Code»; в `SKADI_CLI_REFERENCE_RU.md` уже есть «Что запланировано»).

## 2026-12-18 — pop() declaration form

- [ ] `SKADI_LISTS_RU/EN` и error-handling: declaration-форма
  `new Type value = values.pop() on error` теперь поддержана (`1742590`).
  Описать:
  - list должна быть изменяемой (локальная/`edit`, не `view`/`constant`);
  - объявленный тип должен точно совпадать с типом элемента (не
    приведения вроде `Int -> Float`);
  - handler обязан завершать путь (`return`/`return error`/`break`/`continue`),
    binding в handler не виден и не создаётся при ошибке;
  - поддержаны оба backend'а; assignment-форма `value = values.pop() on error`
    остаётся.
  Ранее docs описывали только assignment-форму; игра использовала declaration. 
