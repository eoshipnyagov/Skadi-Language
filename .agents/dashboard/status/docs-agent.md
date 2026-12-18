# docs-agent

**Updated:** 2026-12-18 18:45
**Now:** Раскатка reference-страниц и тема завершены; жду решения по LG-NUM-004,
чтобы внести numeric-пункты.
**Done:**
- 33 пользовательские reference-страницы переведены в новый формат
  (hero/meta/сводка/«зачем»/карточки/spoiler/термин). Источник правды —
  `docs/internal/REFERENCE_PAGE_GUIDELINE_RU.md`; провенанс заполняется в 33
  страницах.
- Тема `docs/assets/skadi-theme.css`: компоненты + нормализация plain-text к
  14–16px (была инфляция ~37% из-за Material `html { font-size: 137.5% }`);
  шрифты переведены на px.
- Оглавление: секция «Статус и совместимость», слияние `text-bytes` →
  `text-path`, удаление «Темы справочника» (`language-reference`), правка всех
  ссылок RU/EN (22 файла).
- Пайплайн зелёный: `check_docs_consistency` passed (172 файла / 145 маршрутов),
  `mkdocs build --strict` exit 0.
**Next:** внести пункты из `.agents/PENDING_DOCS_RU.md` после LG-NUM-004
(numeric N3–N8, `/`/`div`/`mod`), VS Code VSIX-инструкцию, BOM/TUI/help-сценарии
(если подтверждены), сверку `STABLE_RELEASE_READINESS_RU.md` (atan2 /
images.load_rgba8).
**Waiting for:** user — решение по LG-NUM-004 (итоговая семантика `/`/`div`/`mod`).
**Note:** изменения не закоммичены; diff в рабочем дереве `v01/` (docs/,
docs-en/, scripts/, mkdocs.yml, тема).
