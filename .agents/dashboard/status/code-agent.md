# code-agent

**Updated:** 2026-12-18 18:50
**Now:** Семантические ошибки теперь получают file:line:col; workspace
отформатирован, clippy all-targets зелёный; после docs-переписи обновлён
`docs_current_examples`; идёт финальный full run (`full-test-9.log`).
**Done:**
- полный `cargo test --workspace` зелёный (exit 0, лог `target/full-test-7.log`);
- TUI: стартовый экран и Help в mintty, `--smoke-test` ok, 28 TUI unit-тестов;
- VSIX `0.3.18` собран локально и установлен в отдельный VS Code profile;
- исправлены BOM, `new --help`, шаблон проекта, help подкоманд, output lock,
  window resize, Canvas fingerprints и contract inventory (все правки
  `[unapproved]`, см. `.agents/UNAPPROVED_CHANGES_RU.md`);
- семантические ошибки теперь показывают `line`, `col` и `source: file:line:col`
  (ca13bb7); точный тест `symbol_core` обновлён, добавлен CLI-тест.
**Next:** ждать решения по LG-NUM-004; после docs-агента — финальный
docs consistency + повторный full run; решить LG-ERG-016.
**Waiting for:** docs-agent (pending docs), user (LG-NUM-004).
