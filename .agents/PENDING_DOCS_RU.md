# Pending documentation changes

Ведёт агент кода. Документацию (`docs/`, `docs-en/`) редактирует другой агент.
Правило этого захода: код-агент не правит docs напрямую, а складывает сюда
готовые формулировки и ссылки, чтобы docs-агент мог внести их без конфликтов.

Формат: дата, файл/раздел, что внести, почему, статус.

## 2026-12-18 — открытые пункты numeric-аудита

> Блокировано LG-NUM-004 (решение по `/`/`div`/`mod` не принято). Вносить сразу
> после решения.

- [ ] `SKADI_NUMERIC_TYPES_RU/EN` (и при необходимости quick reference):
  после решения LG-NUM-004 описать итоговую семантику `/`, `div`, `mod`
  (true/floor division, remainder sign, Float behavior).
- [ ] `SKADI_NUMERIC_TYPES_RU/EN`: зафиксировать mixed numeric rules
  (N3), constant zero divisor vs runtime overflow (N4), negative integer
  exponent (N6), fixed-width literal arithmetic (N7), когда будут приняты
  решения.
- [ ] `SKADI_NUMERIC_TYPES_RU/EN`: N8 — Float `div`/`mod` IEEE behavior
  уже описано в текущих docs; проверить согласованность после LG-NUM-004.

## 2026-12-18 — стабильный релиз

- [ ] Внутренний документ готовности и LG-NUM-004 требуют сверки с
  docs-агентом после решения по числовой семантике.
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
