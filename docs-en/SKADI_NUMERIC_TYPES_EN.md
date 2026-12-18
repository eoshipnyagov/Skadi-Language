# Numeric Types and Conversions

Read [basics](language-basics.en.md) first. Use this page when widths, precision,
and conversions matter. See [integers and bits](bits.en.md) for bit operations.

## Width and precision

`Int` follows the target profile and may be pinned through
`[numeric] int = "target|i8|i16|i32|i64"` in `skadi.toml`; desktop targets
currently default to `i32`. Use fixed-width types for ABI, FFI, protocols, and
bit operations. `Float`/`f32` are 32-bit; explicit `f64` preserves double
literal and math precision. Integer literals
support `0b`, `0o`, `0x`, and `_` separators. Decimal floating literals support
exponents: `1e3`, `1.5e-2`, `1.5E+2`. `1e3` is a floating literal; if the value
does not fit `Float/f32`, declare it as `f64`.

## Integer literals and bounds

The full `i64` and `u64` ranges are supported, including their endpoint literals:

```skadi
new i64 minimum = -9223372036854775808
new u64 maximum = 18446744073709551615
new u64 mask = 0xffff_ffff_ffff_ffff
output(minimum, ": ", maximum)
```

Use explicit fixed-width types for storage and arithmetic at these widths;
ordinary `Int` does not widen automatically. Out-of-range target values are
errors. The compiler's wider literal representation does not add an `i128`
language type.

## Checked conversions

Use explicit types for lists, structs, vectors, tasks, and channels. Scalar
values can be inferred. `Int -> Float` is the supported widening conversion.
Fixed-width integer variables do not convert implicitly; use the checked
`as_i8..as_i64` or `as_u8..as_u64` family with `on error`. Float inputs must be
finite, integral, and in range. `as_f32(...) on error` is checked narrowing;
`as_f64(...)` is safe widening. A fitting integer literal can be written
directly at the required fixed width.

`as_int(value) on error` is a checked conversion into the target `Int`. The
source is any numeric value: a `Float`/`f64` source must be finite and integral,
while fixed-width integer sources are range-checked against the `Int` width from
`[numeric] int`. Its target is exactly `Int`, not a fixed-width type. There is
no implicit conversion: without `as_int` neither a real coordinate nor an `i32`
from C can be used as `Int`.

```skadi
new Float height = 3.0
new Int cell = as_int(height) on error {
    return 1
}
new Int List tops = [0, 1, 2, 3]
output(tops[cell])
```

A fractional value needs an explicit rounding choice: `as_int` neither truncates
nor rounds, it checks integrality. Canonical forms:

```skadi
new Int down = as_int(floor(value)) on error { down = 0 }   // down, toward -infinity
new Int cut = as_int(trunc(value)) on error { cut = 0 }     // toward zero
new Int near = as_int(round(value)) on error { near = 0 }   // nearest
```

There is deliberately no separate truncating conversion: it would be a second
spelling of `as_int(trunc(...))` and would hide the lost fraction.

Checked conversions support declarations and assignments:

```skadi
new f64 source = 42.0
new i64 number = as_i64(source) on error { return 1 }
number = as_i64(source) on error { output("conversion failed") }
```

A fallible declaration needs an explicit type and a terminating return/return-error
handler: the new binding exists only on success. Assignment preserves the old
value on failure.

## Overflow

Ordinary integer arithmetic checks overflow and division by zero and reports
runtime code `SC-RT-350`. Intentional overflow is explicit through
`wrapping_add/sub/mul/neg` and is available only for fixed-width integers.

## Division: /, div and mod

`/` is type-directed: for `Int` and fixed-width integers it is integer division
that truncates toward zero, for `Float`/`f64` it is full division. `div` is the
explicit name for integer division: on integers it matches `/`, but expresses
intent and pairs with `mod`; on `Float` it follows `/`. `mod` returns the
remainder; there is no `%` operator, and `//` is a comment. `div` is not a second
rounding and does not change the semantics of `/`.

## Coming from Python

| Python | Skadi | Note |
|---|---|---|
| `a // b` | `a div b` | Python floors, Skadi truncates toward zero: `-7 // 2 == -4`, `-7 div 2 == -3` |
| `a % b` | `a mod b` | Python's remainder follows the divisor, Skadi's follows the dividend: `-7 % 2 == 1`, `-7 mod 2 == -1` |
| `a / b` | `a / b` | Two integers also divide to an integer (toward zero) in Skadi; Python returns a float. Float/f64 matches |
| `a ** b` | `a ^ b` | Integers are checked; a negative integer exponent is an error |

For `Float`, `div` behaves like `/` and `mod` like `fmod`; division by a zero
Float follows IEEE (`inf`/`nan`) rather than `SC-RT-350`.
