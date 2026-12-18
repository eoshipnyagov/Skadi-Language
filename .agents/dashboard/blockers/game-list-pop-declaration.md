# robot-logistics: `new Type = list.pop() on error`

**Priority:** Resolved
**Status:** resolved — implemented in `1742590`; docs handoff pending
**Owner:** user + code-agent
**Updated:** 2026-12-18

`robot-logistics/src/simulation.skd:263` использует:

```skadi
new Trail removed = trails.pop() on error {
    return 75
}
```

Реализовано в `1742590`: declaration-форма поддержана для изменяемых list
places, handler обязан завершать путь, тип должен точно совпадать с типом
элемента; binding недоступен при ошибке. Покрыты legacy и Unicode backend,
Text/record-элементы, loop-control и qualified places.

Проверки: `list_pop_declaration` и связанные тесты; полный
`cargo test --workspace` — `full-test-10` exit 0; `robot-logistics`
`skadi check` проходит release-бинарником.

Docs: `PENDING_DOCS_RU.md`, сообщение `code → docs` от 22:55. Игра и
`robot-logistics` не изменялись.
