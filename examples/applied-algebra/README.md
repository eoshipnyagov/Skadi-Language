# Applied Algebra

Headless frame-motion example: checked Duration from seconds, vector lerp,
Vec2 rotation and shortest-path Angle interpolation. Source angles use degrees;
as_degrees selects degrees for display. No window or embedded SDK is needed.

The final lines also show compact output for Duration, Angle and Vec2, plus
explicit to_text for an owning report string suitable for Canvas.text or files.
Duration and ByteSize choose readable units automatically; this is display, not
exact serialization. Floating-point steering may leave a tiny nonzero component.

From this directory run `skadi check`, `skadi build`, then `skadi run`.
From the repository root use `skadi quick-run examples/applied-algebra/main.skd`.

Lerp does not clamp its factor. Lerp_angle follows the shortest turn and returns
an Angle in [-180deg, 180deg); the half-turn tie selects -180deg.
Duration conversion rounds to the nearest nanosecond, halfway away from zero,
and requires on error for non-finite or out-of-range inputs.
