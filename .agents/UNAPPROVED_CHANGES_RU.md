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
- `6fe1a69` — checkpoint/handoff (не является изменением языка). Baseline
  до этого — `cf164f1`.

