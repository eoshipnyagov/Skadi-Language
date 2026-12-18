# robot-logistics: `new Type = list.pop() on error`

**Priority:** P1
**Status:** open / needs decision
**Owner:** user + code-agent
**Updated:** 2026-12-18

`robot-logistics/src/simulation.skd:263` использует:

```skadi
new Trail removed = trails.pop() on error {
    return 75
}
```

Текущий язык поддерживает `List.pop()` в fallible-присваивании
(`removed = trails.pop() on error`), но не в fallible-декларации:
`skadi check` на игре падает с
`SC-SEM-030 unknown function 'trails.pop' in fallible declaration`.

Решение нужно выбрать:

- добавить declaration-форму `new Type x = list.pop() on error` в язык
  (parser/semantic/codegen, tests, docs); или
- переписать строку игры на `new Trail removed = ...` + assignment
  (это изменение game-репозитория, не языка).

Код-агент пока ничего не менял: игра — отдельный репозиторий, а форма
объявления — новый языковой surface.
