# Labels and Tags

These declarations create distinct types with named variants. Labels assign
numeric codes; tags name symbolic variants. Read [control flow](control-flow.en.md)
first; the special `ErrorCode` is used by [error handling](functions-errors.en.md).

`label` is a numeric nominal type with explicit unique discriminants. `tag` is
a symbolic nominal type without a user-visible numeric contract.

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
    is North { output("north") }
    is South { output("south") }
}
```

Both forms work as value, parameter, and return types and do not mix with
`Int` or another nominal type. `ErrorCode` uses the same label machinery with
the additional requirement that its first variant is `Ok = 0`.
