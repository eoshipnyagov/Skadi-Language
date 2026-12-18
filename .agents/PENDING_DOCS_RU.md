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
