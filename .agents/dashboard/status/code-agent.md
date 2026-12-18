# code-agent

**Updated:** 2026-12-18 18:50
**Now:** Полный `cargo test --workspace` после форматирования, clippy и
docs-example sync зелёный (`full-test-9.log`).
**Done:**
- `robot-logistics` check выявил отдельный пробел: `new Type = list.pop() on error`
  не поддержан (см. blocker); язык/игра не менялись без решения;
- полный `cargo test --workspace` зелёный (exit 0, лог `target/full-test-9.log`);
- TUI: стартовый экран и Help в mintty, `--smoke-test` ok, 28 TUI unit-тестов;
- VSIX `0.3.18` собран локально и установлен в отдельный VS Code profile;
- исправлены BOM, `new --help`, шаблон проекта, help подкоманд, output lock,
  window resize, Canvas fingerprints и contract inventory (все правки
  `[unapproved]`, см. `.agents/UNAPPROVED_CHANGES_RU.md`);
- семантические ошибки теперь показывают `line`, `col` и `source: file:line:col`
  (ca13bb7); точный тест `symbol_core` обновлён, добавлен CLI-тест.
**Next:** ждать решения по LG-NUM-004; после docs-агента — финальный
docs consistency + повторный full run; решить LG-ERG-016.
**Waiting for:** docs-agent (pending docs). LG-NUM-004 решён: текущая
C-подобная семантика сохраняется, нужно только объяснить смысл `div` в docs.
