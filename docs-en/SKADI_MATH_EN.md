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
without another function or implicit unit mixing. Direct output of VecN/Angle/
Duration/Time/ByteSize is still rejected; print components and explicit units.
Vector lerp, rotate(Vec2, Angle), angle_delta and lerp_angle are implemented.
Use deg literals and as_degrees for a degree-first interface. Duration from
fractional seconds uses duration_from_seconds with on error. A general
value-to-Text conversion is not implemented yet.
Runnable headless project: [applied-algebra](../examples/applied-algebra/README.md).
Use skadi check/build/run from its directory, or
`skadi quick-run examples/applied-algebra/main.skd` from the repository root.
Duration ratios are Float, not exact integer counts; use as_nanoseconds for an
exact nanosecond count. The same distinction applies to ByteSize ratios versus
as_bytes. Display preferences do not change the stored nominal type.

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
