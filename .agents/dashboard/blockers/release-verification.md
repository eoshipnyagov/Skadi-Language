# Release verification

**Priority:** P1
**Status:** ready for preview; release CI cross-platform smoke pending
**Owner:** code-agent
**Updated:** 2026-12-19

Сделано для preview 1.3.0:

- `cargo test --workspace --locked` — exit 0 (`target/full-test-11.log`);
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` — зелёные;
- docs consistency/sync/mkdocs strict — зелёные;
- syntax highlighting 6/6, release packaging tests 7/7;
- Windows archive 1.3.0 упакован и установлен локально;
- 19/19 showcase/benchmark зелёные;
- release workflow default 1.3.0; локальный tag `v1.3.0` создан, remote
  push/release assets ещё не выполнены.

Не входит в preview-gate (или проверяется release CI): ignored/sanitizer
прогоны, Linux/macOS installer smoke, stable-readiness N3/N4/N6/N7 и
LG-ERG-016. Debug-бинарник игры stack overflow — отдельный открытый пункт.
