# LG-NUM-004 — семантика `/`, `div`, `mod`

**Priority:** P0
**Status:** open / needs decision
**Owner:** user + code-agent
**Updated:** 2026-12-18

Сейчас `/` и `div` на целых оба усекают к нулю: `div` дублирует `/`, а
Python-трио (true division / floor / sign-divisor remainder) не реализовано.
`%` удалён; `//` нельзя использовать как оператор из-за комментариев.

Нужно выбрать и зафиксировать:

- результат `/` для двух целых (`Float/f32` или `f64`) и fixed-width;
- floor-семантику `div` для отрицательных;
- sign-divisor семантику `mod` и поведение `div`/`mod` для Float;
- миграцию существующих примеров, где `/` использовался как целочисленное
  деление.

Детали: `docs/internal/LANGUAGE_AUDIT_RU.md` (N9/Q5),
`docs/internal/LANGUAGE_BACKLOG_RU.md`, `docs/internal/STABLE_RELEASE_READINESS_RU.md`.
