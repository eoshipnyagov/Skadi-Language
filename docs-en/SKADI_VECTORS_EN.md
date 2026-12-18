# Vectors in Skadi

Status: experimental `Vec2/Vec3/Vec4` MVP in the current `v1.3` line.

Checkpoint 2026-10-12: the scalar vector API, functions/fields/Task values and
VecN Lists are supported by the default Unicode CLI. Length uses hypotf;
normalize scales by the largest absolute component before calculating its norm.
Finite nonzero vectors retain direction at large/tiny scales. Length_sq/dot
remain f32 operations and may overflow/underflow when squared results do not fit.
This checkpoint adds neither matrices nor SIMD.

`Vec2`, `Vec3`, and `Vec4` are built-in value types with `f32` components. The
dimension is part of the type, so vectors of different dimensions never mix
implicitly.

## Construction and components

Vectors use typed structural literals:

```skadi
new Vec2 position = {x = 10.0, y = 20.0}
new Vec3 direction = {x = 1.0, y = 0.0, z = 0.0}
new Vec4 weights = {x = 1.0, y = 2.0, z = 3.0, w = 4.0}
```

The field set must be exact: `x/y`, `x/y/z`, or `x/y/z/w`. Components accept
`Int` or `Float`, are read as `Float`, and can be assigned directly.

## Operations

The MVP supports same-dimension `+` and `-`, unary `-`, multiplication by an
`Int/Float` scalar in either order, and division by an `Int/Float` scalar.
Component-wise vector multiplication/division and vector comparisons are not
supported.

## Built-ins

| Function | Arguments | Result |
|---|---|---|
| `dot` | two same-dimension vectors | `Float` |
| `length`, `length_sq` | `VecN` | `Float` |
| `normalize` | `VecN` | the same `VecN` |
| `distance`, `distance_sq` | two same-dimension vectors | `Float` |
| `cross` | two `Vec3` values | `Vec3` |
| `lerp` | same-dimension VecN endpoints and numeric t | same VecN, without clamping t |
| `rotate` | Vec2, Angle | Vec2 |

`normalize` returns a zero vector for zero input.

Vector lerp mixes components and allows extrapolation; double intermediates avoid
overflowing a finite f32 endpoint difference unnecessarily. Results remain f32
vectors. Rotate uses mathematical orientation: (1,0) rotated by +90deg becomes
approximately (0,1). On a y-down Canvas this looks clockwise. Arguments evaluate
once in source order; these operations allocate no List/Text or heap storage.

## Value boundaries and MVP limits

Output(VecN) prints compact components, e.g. (1, 2.5), with up to six significant
digits. To_text(VecN) creates owning Text with the same display format for Canvas
or a file; it is not an exact serialization format. See [Math](math.en.md).

Vectors are value-safe in structs, Lists, function arguments/results,
`Task(VecN)`, and `Channel(VecN)`. They lower to small C structs containing
`float` components.

Matrices, generic vectors, SIMD-specific lowering, swizzling, user-defined
operator overloading, and separate `f32` vectors are outside this MVP.

Verified showcase: `benchmarks/bench_16_vector_navigation.skd`.
