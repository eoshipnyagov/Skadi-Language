# Angles in Skadi

Status: experimental `Angle` MVP in the current `v1.2` line.

`Angle` is a nominal angle type stored as `f32` radians. It is not an alias for
`Float`; source units and semantic intent remain explicit.

Source code can use 90deg and as_degrees(angle); users need not work in radians.
Internal radian storage does not change the chosen source spelling.

## Quick example

```skadi
new Angle heading = 45deg
new Float x = cos(heading)
new Float y = sin(heading)
new Angle measured = atan2(y, x)
new Float measured_degrees = rad_to_deg(measured)
```

## Literals and representation

Integer and fractional joined literals are supported:

```skadi
new Angle quarter_turn = 90deg
new Angle phase = 0.25rad
```

Spaced forms are rejected. Literal conversion must produce a finite `f32`.
Negative angles use unary minus, for example `-45deg`.

## Operations

- `Angle +/- Angle -> Angle`;
- `Angle * scalar`, `scalar * Angle`, and `Angle / scalar -> Angle`;
- `Angle / Angle -> Float`;
- same-type comparisons return `Bool`;
- implicit numeric mixing and `Float <-> Angle` conversions are rejected.

## Math integration

- `deg_to_rad(Int/Float) -> Angle`;
- `atan2(numeric, numeric) -> Angle`;
- `rad_to_deg(Angle) -> Float`;
- `as_degrees(Angle) -> Float` is the clearer degree-extraction name; rad_to_deg remains supported;
- `as_radians(Angle) -> Float`;
- `sin(Angle)`, `cos(Angle)`, and `tan(Angle) -> Float`;
- `asin`, `acos`, and `atan` accept numeric values and return `Angle`;
- `normalize_angle(Angle) -> Angle` in the `[-PI, PI)` range.

Ordinary numeric values are not treated as implicit radians. Math domain
failures follow IEEE 754 / C `math.h`; use `is_nan`, `is_finite`, or
`is_infinite` when a result must be validated.

## Shortest turns

```skadi
new Angle turn = angle_delta(350deg, 10deg)
new Angle middle = lerp_angle(350deg, 10deg, 0.5)
output(as_degrees(turn))   // approximately 20 degrees
output(as_degrees(middle)) // approximately 0 degrees
```

Angle_delta(from, to) is the signed shortest target-source difference.
Lerp_angle follows it and does not clamp t; extrapolation is allowed. Both
results are normalized to [-180deg, 180deg), equivalent to [-PI, PI) radians.
An exact half-turn selects -180deg. At t=0 the direction is preserved, not the
raw representation: 350deg becomes approximately -10deg. IEEE non-finite
results follow the ordinary math policy.

`Angle` is value-safe in structs, Lists, `Task(Angle)`, and `Channel(Angle)`.
The MVP does not include dimensional algebra, angular
velocity or a fixed-point embedded representation. Output(Angle) and to_text(Angle)
use compact degrees with deg; as_degrees/as_radians explicitly extract a numeric value.

Compile-checked showcase: `benchmarks/bench_15_angle_navigation.skd`.
