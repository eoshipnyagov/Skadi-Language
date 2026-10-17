# Label и tag

Эти объявления создают собственные типы с именованными вариантами.
`label` задаёт числовые коды, `tag` — символические варианты. Прежде прочитайте
[ветвления](control-flow.md); специальный `ErrorCode` применяется в
[обработке ошибок](functions-errors.md).

## Label и tag

`label` является числовым nominal-типом с обязательными явными уникальными
дискриминантами. `tag` является символическим nominal-типом без доступного
пользователю числового контракта.

```skadi
label ExitCode {
    Success = 0
    InvalidInput = 64
}

tag Direction {
    North
    South
}

new Direction direction = Direction.North

when direction {
    is North {
        output("north")
    }
    is South {
        output("south")
    }
}
```

Обе формы работают как типы значений, параметров и результатов функций.
Варианты не смешиваются с `Int` и с другими nominal-типами. Специальный
`label ErrorCode` использует тот же механизм, но дополнительно требует первым
вариантом `Ok = 0` для `danger/on error` flow.
