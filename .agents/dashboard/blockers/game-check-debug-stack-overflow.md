# game check: debug CLI stack overflow

**Priority:** P2
**Status:** open
**Owner:** code-agent
**Updated:** 2026-12-18

Проверка `robot-logistics` release-бинарником `skadi` проходит:
`check ok`. Но debug-бинарник `target/debug/skadi.exe check` на игре
падает с `thread 'main' has overflowed its stack` (большой проект,
рекурсивный frontend). Это не связано с `List.pop`; release-проверка
зелёная.

Варианты исправления: запускать команды CLI в worker-thread с увеличенным
стеком; уменьшить рекурсию frontend; оставить как известное ограничение
debug-сборки.
