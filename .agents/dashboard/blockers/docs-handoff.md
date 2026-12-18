# Docs handoff

**Priority:** Resolved
**Status:** resolved — docs updated to 1.3.0; checks green
**Owner:** docs-agent
**Updated:** 2026-12-19

Docs-агентом обновлены numeric/pop/readiness/installation и версии 1.3.0;
`CHANGELOG [1.3.0]`, `scripts/release/README.md` и installer URLs также
синхронизированы. Проверки: `check_docs_consistency.py` (174 Markdown,
146 routes, 107 builtins), `sync_docs_site.py`, `mkdocs build --strict`,
`test_syntax_highlighting.py` 6/6.

Осталось только опубликовать тег `v1.3.0` и release assets.
