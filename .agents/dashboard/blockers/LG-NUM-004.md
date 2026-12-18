# LG-NUM-004 — семантика `/`, `div`, `mod`

**Priority:** Resolved
**Status:** decided — current C-like model stays; docs note pending
**Owner:** user + code-agent
**Updated:** 2026-12-18

Решение: семантику не меняем. `/` type-directed: для `Int`/fixed-width —
целочисленное деление с усечением к нулю, для `Float`/`f64` — полное
деление. `div` — явное имя для целочисленного деления; на целых он совпадает
с `/`, но выражает намерение и образует пару с `mod`; на `Float` следует `/`.
`mod` — остаток; `%` в языке нет, `//` — комментарий. `div` не является
вторым округлением.

Документация: `.agents/PENDING_DOCS_RU.md` — нужно объяснить смысл `div`
и обновить статус аудита N9/B9.

Детали: `docs/internal/LANGUAGE_AUDIT_RU.md` (N9/Q5),
`docs/internal/LANGUAGE_BACKLOG_RU.md`, `docs/internal/STABLE_RELEASE_READINESS_RU.md`.

