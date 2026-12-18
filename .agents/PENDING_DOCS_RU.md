# Pending documentation changes

Ведёт агент кода. Документацию (`docs/`, `docs-en/`) редактирует другой агент.
Правило этого захода: код-агент не правит docs напрямую, а складывает сюда
готовые формулировки и ссылки, чтобы docs-агент мог внести их без конфликтов.

Формат: дата, файл/раздел, что внести, почему, статус.

## 2026-12-18 — открытые пункты numeric-аудита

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
- [ ] `STABLE_RELEASE_READINESS_RU.md`, P0 item 3: `atan2`/`images.load_rgba8`
  contract gap закрыт тестами (`builtin_contracts` 5/5); строку документа
  нужно обновить после синхронизации с docs-агентом.
- [ ] Внутренний аудит N9/LG-NUM-004 остаётся открытым; не считать numeric
  сегмент закрытым до решения по `/`/`div`/`mod`.

## 2026-12-18 — UX-находки

- [ ] Если будет принято пропускать BOM: описать в разделе запуска/исходников,
  что UTF-8 BOM в начале файла допустим (сейчас отклоняется).
- [ ] VS Code: добавить в публичную установку/README инструкцию установки
  расширения и синхронизировать имя VSIX (`0.3.18` vs фактический `0.3.7`).
- [ ] Если меняется набор подкоманд: описать единое поведение `--help` для
  `new/check/build/format`; сейчас `new --help` создаёт проект.
- [ ] `skadi new` шаблон должен проходить `skadi format --check`; если это
  исправляется кодом, docs-правка не нужна.
- [ ] LSP/VS Code diagnostics — пометить как будущий UX-трек, не обещать в
  текущей установке.

