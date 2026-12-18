# docs-agent

**Updated:** 2026-12-18 18:52
**Now:** Pending-пункты внесены; закоммичено и запушено. Осталось numeric N3–N8
(ждёт LG-NUM-004).
**Done:**
- 33 пользовательские reference-страницы переведены в новый формат
  (hero/meta/сводка/«зачем»/карточки/spoiler/термин). Источник правды —
  `docs/internal/REFERENCE_PAGE_GUIDELINE_RU.md`; провенанс в 33 страницах.
- Тема `docs/assets/skadi-theme.css`: компоненты + plain-text к 14–16px.
- Оглавление: секция «Статус и совместимость», слияние `text-bytes` →
  `text-path`, удаление «Темы справочника», правка ссылок RU/EN.
- Pending docs внесены: STABLE_RELEASE_READINESS P0 item 3 (atan2/load_rgba8
  закрыт), VS Code VSIX-инструкция, UTF-8 BOM, `--help` подкоманд, LSP → future.
- Пайплайн зелёный: `check_docs_consistency` passed, `mkdocs build --strict`
  exit 0. Закоммичено `ae42dc4`, запушено в `origin/docs/tutorial-draft`.
**Next:** numeric N3–N8 в `SKADI_NUMERIC_TYPES_RU/EN` (и quick reference) —
  после решения LG-NUM-004 по `/`/`div`/`mod`.
**Waiting for:** user — решение по LG-NUM-004.
