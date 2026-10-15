# Math

## Implemented core

The default Unicode CLI supports scalar math, Angle, Vec2/3/4, Time/Duration and
ByteSize through functions, structs/Lists and value-safe Task/Channel boundaries.
Experimental means an unfrozen API, not a missing implementation. Angle/VecN use
f32; Duration/Time and ByteSize use signed i64. These scalar values need no heap
allocation; Lists and newly produced Text have separate storage costs.
Canvas/Window are owning resources, not implicitly copied values.

## Frame motion and duration

```skadi
new Vec2 velocity = {x = 120.0, y = 0.0}
new Duration step = 16ms
new Float seconds = step / 1s
new Vec2 displacement = velocity * seconds
new Angle heading = atan2(displacement.y, displacement.x)
new ByteSize budget = 2kb
output("dx: ", displacement.x, ", heading: ", rad_to_deg(heading), "deg")
output("step: ", step / 1ms, "ms, budget: ", as_bytes(budget), "b")
```

Duration / Duration already yields a numeric ratio: step / 1s expresses seconds
without another function or implicit unit mixing. Output accepts VecN, Angle,
Duration and ByteSize directly; Time is not directly printable.
Vector lerp, rotate(Vec2, Angle), angle_delta and lerp_angle are implemented.
Use deg literals and as_degrees for a degree-first interface. Duration from
fractional seconds uses duration_from_seconds with on error. Explicit
to_text(value) produces owning Text for a file, Canvas or further processing.
Runnable headless project: [applied-algebra](../examples/applied-algebra/README.md).
Use skadi check/build/run from its directory, or
`skadi quick-run examples/applied-algebra/main.skd` from the repository root.
Duration ratios are Float, not exact integer counts; use as_nanoseconds for an
exact nanosecond count. The same distinction applies to ByteSize ratios versus
as_bytes. Display preferences do not change the stored nominal type.

## Readable output and Text

```skadi
new Vec2 point = {x = 1.0, y = 2.5}
output(point, " | ", 90deg, " | ", 16ms, " | ", 1536b)
// (1, 2.5) | 90deg | 16ms | 1.5kb
new Text caption = concat("Position: ", to_text(point))
output(caption)
```

Output formats these values in bounded stack storage without temporary Text.
Its existing Int write-failure status is unchanged. To_text creates owning Text
in the current allocator: OOM follows existing Memory/place/danger boundaries,
not a mandatory handler at each call. The result works with Canvas.text, write,
Lists, Tasks and Channels.

| Value | Representation |
| --- | --- |
| Angle | Degrees with deg, e.g. 90deg; no implicit normalization |
| Vec2/3/4 | Parenthesized components, e.g. (1, 2.5), (1, 2, 3) |
| Duration | Largest applicable ns/us/ms/s/min/h unit; 1500us -> 1.5ms |
| ByteSize | Largest applicable binary b/kb/mb/gb/tb unit; 1536b -> 1.5kb |

Angles/vector components use up to six significant digits, with scientific
notation for very small/large numbers. Duration/ByteSize use up to six fractional
places, rounded nearest with ties away from zero. Unit selection uses magnitude;
rounding at a unit boundary can promote the unit. Trailing zeros are removed.
Zero is 0deg/0ns/0b; floating negative zero becomes 0. Nonfinite values are nan,
inf, -inf. Decimal separators are always dots, independent of the process locale.
Angle retains its suffix for nonfinite values as well: nandeg, infdeg, -infdeg.

To_text also accepts Int/fixed-width integers, Float/f64, Bool, Symbol and Text.
Integers keep all digits; floating values use the same compact six-significant-
digit representation. Bool becomes true/false; Symbol becomes its Unicode scalar,
including NUL; Text copies preserve contents and metadata. Path, Char, Time,
Lists, structs and resources are not implicitly converted. Use text_from_utf8
for byte data. Existing output(Float/f64) keeps its six fractional places.

Display is not exact serialization or a round-trip parsing promise. Stored values
are unchanged: use as_nanoseconds/as_bytes for exact counts and explicit ratios
for a chosen unit. Printed 1.5ms/1.5kb do not introduce fractional unit literals.

## Scalar math

`PI`, `TAU`, `E`, and `EPSILON` are import-free `Float` constants.

Scalar functions: `abs`, `min`, `max`, `clamp`, `floor`, `ceil`, `round`,
`sign`, `trunc`, `fract`, `sqrt`, and `root`. Range helpers are `lerp`,
`inverse_lerp`, `remap`, and `smoothstep`. `fract(x)` is `x - floor(x)`, so
`fract(-1.25) == 0.75`; `lerp` deliberately does not clamp its interpolation
factor.

Integer `abs` preserves the argument's type and width, including unsigned
types. The magnitude of a signed type's minimum value is unrepresentable:
execution fails with numeric runtime error `SC-RT-350`, rather than wrapping.

```skadi
new Angle heading = 90deg
new Float vertical = sin(heading)
new Float slope = tan(heading)
new Angle direction = atan2(y, x)
new Angle measured = asin(0.5)
new Angle wrapped = normalize_angle(direction)
new Float degrees = rad_to_deg(direction)
new Float radians = as_radians(direction)
```

`sin`, `cos`, and `tan` require `Angle`; `asin`, `acos`, `atan`, and `atan2`
return `Angle`. Floating-point domain results follow IEEE 754 / `math.h`. Use
`is_nan`, `is_finite`, and `is_infinite` for explicit validation.

Vector functions: `dot`, `length`, `length_sq`, `normalize`, `distance`,
`distance_sq`, and Vec3-only `cross`.

```skadi
new Vec2 velocity = {x = 3.0, y = 4.0}
new Float speed = length(velocity)
new Vec2 direction = normalize(velocity)
```

Matrix2D, generic vectors, and a SIMD contract are not implemented.
