# code-agent

**Updated:** 2026-12-19 01:05
**Now:** 1.3.0 preview RC: local `master` обновлён fast-forward до
`2737c82`, создан локальный tag `v1.3.0`; осталось push в origin и
публикация draft release.
**Done:**
- master fast-forward: `origin/master` -> `docs/tutorial-draft` (tutorial
  branch остаётся отдельной; docs/ассеты включены);
- release prep: `CHANGELOG [1.3.0]`, installer URLs на 1.3.0, release
  workflow default 1.3.0, syntax highlighting fix, docs/mkdocs green;
- `README.md`/`Cargo.toml`/`Cargo.lock`: `v1.3.0`; README консолидирован,
  добавлены Unicode backend, diagnostics, List.pop declaration form, VS Code
  extension; installer URLs оставлены на published `v1.2.0-rc.4`;
- `List.pop()` declaration form поддержана (`1742590`): mutable list,
  точный тип элемента, terminating handler; тесты на legacy/Unicode,
  Text/record, loop-control, qualified place; `robot-logistics` check
  проходит release-бинарником;
- все 19 showcase/benchmark программ проходят format/check/build/run и
  native build; `bench_05_push_pop.skd` обновлён на declaration form
  (`451e36b`);
- найден отдельный debug-only stack overflow при check игры (blocker);
- полный `cargo test --workspace` зелёный (exit 0, лог `target/full-test-10.log`);
- TUI: стартовый экран и Help в mintty, `--smoke-test` ok, 28 TUI unit-тестов;
- VSIX `0.3.18` собран локально и установлен в отдельный VS Code profile;
- исправлены BOM, `new --help`, шаблон проекта, help подкоманд, output lock,
  window resize, Canvas fingerprints и contract inventory (все правки
  `[unapproved]`, см. `.agents/UNAPPROVED_CHANGES_RU.md`);
- семантические ошибки теперь показывают `line`, `col` и `source: file:line:col`
  (ca13bb7); точный тест `symbol_core` обновлён, добавлен CLI-тест.
**Next:** docs-хендофф по `List.pop()`; решить debug stack overflow; после
docs-агента — финальный docs consistency и проверки. LG-NUM-004 решён,
LG-ERG-016 (packaging assets) остаётся.
**Waiting for:** docs-agent (pending docs).
