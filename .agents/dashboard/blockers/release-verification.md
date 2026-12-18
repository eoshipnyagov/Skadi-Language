# Release verification

**Priority:** P1
**Status:** in progress
**Owner:** code-agent
**Updated:** 2026-12-18

Сделано:

- `cargo test --workspace` — exit 0 на Windows (лог `target/full-test-7.log`);
- TUI smoke + 28 unit-тестов;
- VSIX `0.3.18` локально устанавливается в отдельный profile.

Осталось до предварительного релиза:

- `cargo test --workspace -- --ignored` — не запускался;
- sanitizer-проходы и Linux/macOS target'ы — не проверены;
- `cargo fmt --all --check` — 204 pre-existing diff-файла;
- финальный прогон после закрытия docs-хвостов; LG-NUM-004 уже решён
  (семантика сохраняется).
