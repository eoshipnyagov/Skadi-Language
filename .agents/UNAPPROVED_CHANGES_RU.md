# Unsanctioned/unapproved changes

Здесь перечисляются изменения, внесённые агентом кода на своё усмотрение,
без отдельного согласования. Цель — быстрый возврат или ревью.

Правило: такие коммиты получают префикс `[unapproved]` в subject.
В записи указать: commit, что изменено, зачем, как откатить/что проверить.

## Журнал

- `26ff69c` `[unapproved] Update stale call-result field diagnostic test`.
  Test ожидал ошибку `bind the call result` для `make().x`, но read-only
  FieldAccess теперь разрешён для value-only полей. Тест переведён на owning
  поле `Text` и актуальный текст диагностики. Откат: вернуть старый тест;
  поведение компилятора не менялось.
- `e720c9f` `[unapproved] Refresh runtime fingerprints and builtin contract
  coverage`. Обновлены Canvas fingerprint'ы после изменений runtime (canvas
  host/image API) и добавлены contract-кейсы для `images.load_rgba8`; в
  Unicode-only список добавлены `fs.working_directory`/`fs.executable_directory`.
  Откат: вернуть fingerprints/список; без этих правок full suite красный.
- `e1376c1` `[unapproved] Serialize output lines across tasks`. Unicode output
  теперь держит stdio lock на всю строку (Windows `_lock_file`, POSIX
  `flockfile`, ESP-IDF — существующий mutex), чтобы два task не склеивали
  checksum-строки. Это исправляет падение `canvas_batch_probe`; изменение
  поведение вывода под concurrency, не согласовано.
- `827a25c` `[unapproved] Update loop-lifecycle test for allowed handler
  break`. `new File ... on error { break }` теперь допустим после
  LG-ERG-013; тест проверяет оставшееся ограничение Channel-in-loop и
  фиксирует разрешённый break.
- `9466c58` `[unapproved] Fix BOM handling, subcommand help and project
  template`. Лексер пропускает ведущий UTF-8 BOM; `new/check/build/format/
  doctor/target/embedded --help` печатают общую справку и не создают
  проект; шаблон `skadi new` проходит `format --check`; VS Code grammar
  больше не подсвечивает удалённый `%`.
- `cdee963` `[unapproved] Preserve TUI-specific help`. `skadi tui --help`
  снова обрабатывается TUI (у него своя справка), а не общим help-fallback'ом.
- `bae0f1f` `[unapproved] Clear window resize flag and align damage
  expectation`. После успешного present сбрасывается `state->resized`, иначе
  каждый следующий present считался resize и делал полный transfer; это
  ломало `window_present_cost_contracts`. Ожидание damage для линии обновлено
  на более точный clipped box `0,9,5,2` (runtime теперь считает точные
  endpoints). Fingerprint `canvas_window` обновлён.
- Локально (не в git, `*.vsix` игнорируется) собран
  `tools/vscode-skadi-syntax/skadi-syntax-0.3.18.vsix`; установка в отдельный
  `--extensions-dir` проверена. Публичная инструкция — в pending docs.
- `824d77f` `[unapproved] Format Rust workspace`. `cargo fmt --all` по 49
  Rust-файлам; только форматирование, без изменения семантики. Теперь
  `cargo fmt --all --check` зелёный.
- `c0ecc68` `[unapproved] Fix workspace clippy warnings`. Четыре
  collapsible-if/single-match в CLI/TUI; `cargo clippy --workspace
  --all-targets -- -D warnings` теперь зелёный.
- `de1e515` `[unapproved] Sync docs example snapshot with docs rewrite`.
  Docs-агент переписал RU error/math/time examples; `docs_current_examples`
  обновлён на текущие self-contained блоки (убраны `label ErrorCode` из RU,
  заменены `Vec2 point`/`Float seconds`). Полный suite до этой правки упал
  на `docs_current_examples`.
- `451e36b` `[unapproved] Use List.pop declaration form in push/pop benchmark`.
  `bench_05_push_pop.skd` теперь использует `new Int value = stack.pop() on
  error { break }`; showcase CLI и build suites перепрогнаны зелёными.
- `6fe1a69` — checkpoint/handoff (не является изменением языка). Baseline
  до этого — `cf164f1`.

