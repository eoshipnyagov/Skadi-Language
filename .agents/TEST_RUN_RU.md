# Full test run journal

Заход: 2026-12-18, ветка `docs/tutorial-draft`.
Команда: `cargo test --workspace` из `v01/` (без `--skip e2e_`).
Логи: `v01/target/full-test*.log`.

## Попытки

1. **Первый прогон** остановился на `diagnostics::call_result_field_hint_suggests_binding`.
   Тест ожидал ошибку для `make().x`, но read-only FieldAccess уже разрешён для
   value-only полей. Исправлен тест (26ff69c).
2. **Второй прогон** остановился на `runtime_baseline_tests::emitted_runtime...`:
   Canvas fingerprints устарели после Canvas host/image изменений. Обновлены
   (e720c9f).
3. **Третий прогон** остановился на `builtin_contracts`: у `images.load_rgba8`
   не было contract-кейса; `fs.working_directory`/`fs.executable_directory`
   не были в Unicode-only списке. Исправлено (e720c9f).
4. **Четвёртый прогон** остановился на `loop_cleanup_contracts`: тест ожидал
   запрет `new File ... on error { break }`, но LG-ERG-013 разрешил loop-control
   в обработчике объявления. Тест обновлён (827a25c).
5. **Пятый прогон** остановился на `smoke::tui_help_and_smoke_mode_work`:
   общий help-fallback перехватил `skadi tui --help`; TUI оставлен со своей
   справкой (cdee963).
6. **Шестой прогон** остановился на `window_damage_respects_pixels_lifetimes_repaint_and_input`:
   - после успешного present не сбрасывался `state->resized`, поэтому каждый
     следующий present считался resize и делал полный transfer; исправлено
     (bae0f1f);
   - ожидание damage для линии обновлено на фактический clipped box
     `0,9,5,2`; fingerprint `canvas_window` обновлён (bae0f1f).
7. **Седьмой прогон — успешен.** `cargo test --workspace` завершился `exit 0`;
   doc-tests: 0. Лог: `v01/target/full-test-7.log`.

## Итог

Финальный полный прогон: **exit 0** (2026-12-18).
Попутно исправлено 5 причин падения и 2 устаревших ожидания; все правки
помечены `[unapproved]` и перечислены в
[UNAPPROVED_CHANGES_RU.md](UNAPPROVED_CHANGES_RU.md).

## Отдельно от тестов

UX-находки и быстрые исправления — в
[UX_FINDINGS_RU.md](UX_FINDINGS_RU.md). Документационные правки не делались,
список для docs-агента — в [PENDING_DOCS_RU.md](PENDING_DOCS_RU.md).

## Замеченные независимые исправления

- `output` под concurrency склеивал строки двух tasks; Unicode output теперь
  держит stdio lock на всю строку (e1376c1, `[unapproved]`). Это не связано с
  документацией, но было причиной падения `canvas_batch_probe`.
- `atan2`/`images.load_rgba8` — contract inventory; fs directory builtins —
  Unicode-only список (e720c9f, `[unapproved]`).

## Что не запускалось

- `cargo test --workspace -- --ignored` — отдельный прогон не запускался;
  стандартный full run не включает ignored-тесты.

## Дополнительно

- `cargo fmt --all --check` — зелёный после `[unapproved]`-форматирования
  `824d77f` (49 файлов, только whitespace/formatting).
- `cargo clippy --workspace --all-targets -- -D warnings` — зелёный после
  `c0ecc68`.
- 2026-12-18: после изменения семантических позиций (`ca13bb7`) прогнаны
  `symbol_core`, `diagnostics`, `semantic_smoke`, `error_details`,
  `memory_clear_effects`, `nested_index_assignment`, `unicode_join_symbols`,
  `unicode_replace_bytes`, `unicode_scalar_sources` — все зелёные.
- Полный suite после `ca13bb7`/format/clippy запущен отдельно
  (`target/full-test-8.log`): упал на `docs_current_examples` — docs-агент
  переписал RU error/math/time examples, и тест ожидал удалённые блоки.
- `de1e515` синхронизировал `docs_current_examples` с текущими
  self-contained блоками; `cargo test --test docs_current_examples` зелёный.
- Финальный полный прогон после `de1e515`/format/clippy:
  **exit 0** (`target/full-test-9.log`, doc-tests 0).
- 2026-12-18: реализована declaration-форма `List.pop() on error`
  (`1742590`). Прогнаны `list_pop_declaration`, `composition_contracts`,
  `qualified_places`, `unicode_aggregate_lists`,
  `list_reclamation_contracts`, `list_lifetime_contracts` — зелёные.
- Полный suite после `1742590`: **exit 0** (`target/full-test-10.log`,
  doc-tests 0). `cargo fmt --all --check` и
  `cargo clippy --workspace --all-targets -- -D warnings` зелёные.
- `skadi check` на `robot-logistics` release-бинарником: `check ok`.
  Debug-бинарник на этом большом проекте падает stack overflow — отдельный
  blocker `game-check-debug-stack-overflow`.
- 2026-12-18: после `451e36b` перепрогнаны
  `cargo test -p skadi-cli --test showcases` и
  `cargo test --test showcase_builds` — зелёные; все 19 benchmark/showcase
  программ проходят format/check/build/run и native build.
- 2026-12-18: `d398689` поднял версию исходников до `1.3.0` и обновил
  README. `cargo check --workspace --all-targets` зелёный;
  `cargo test -p skadi-cli --bins` — 111+111 тестов зелёные. Полный suite
  после metadata-bump не перезапускался; `full-test-10` зелёный до него.
- 2026-12-18/19: release-prep gates на `6bd9df9`/`1576bcc`:
  `cargo test --workspace --locked` — **exit 0** (`target/full-test-11.log`);
  `cargo fmt --all --check` — зелёный;
  `cargo clippy --workspace --all-targets -- -D warnings` — зелёный;
  `check_docs_consistency.py` — 174 Markdown / 146 routes / 107 builtins;
  `sync_docs_site.py` + `mkdocs build --strict` — зелёные;
  `test_syntax_highlighting.py` — 6/6; `test_package_release.py` — 7/7;
  `package_release.py verify-version --version 1.3.0` — ok.
