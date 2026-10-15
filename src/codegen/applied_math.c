/* Bounded value-only helpers. No allocation, clock access or implicit unit mixing. */
static bool sk_applied_duration_seconds(double seconds, int64_t *result) {
    if (!isfinite(seconds)) return false;
    double nanos = round(seconds * 1000000000.0);
    /* The positive bound is exclusive: (double)INT64_MAX rounds to 2^63. */
    if (!isfinite(nanos) || nanos < -9223372036854775808.0 || nanos >= 9223372036854775808.0) return false;
    *result = (int64_t)nanos;
    return true;
}
static float sk_applied_wrap(double radians) {
    const double pi = (double)(float)M_PI;
    double value = fmod(radians, 2.0 * pi);
    if (value >= pi) value -= 2.0 * pi;
    else if (value < -pi) value += 2.0 * pi;
    float result = (float)value;
    return result >= (float)M_PI ? -(float)M_PI : result;
}
static float sk_applied_angle_delta(float from, float to) {
    return sk_applied_wrap((double)to - (double)from);
}
static float sk_applied_lerp_angle(float from, float to, double t) {
    return sk_applied_wrap((double)from + t * (double)sk_applied_angle_delta(from, to));
}
static Vec2 sk_applied_rotate(Vec2 value, float angle) {
    double c = cos((double)angle), s = sin((double)angle);
    return (Vec2){(float)(value.x*c - value.y*s), (float)(value.x*s + value.y*c)};
}
/* Double intermediates avoid overflowing b-a for finite f32 endpoints. */
static Vec2 sk_applied_vec2_lerp(Vec2 a, Vec2 b, double t) {
    return (Vec2){(float)((double)a.x + ((double)b.x-a.x)*t), (float)((double)a.y + ((double)b.y-a.y)*t)};
}
static Vec3 sk_applied_vec3_lerp(Vec3 a, Vec3 b, double t) {
    return (Vec3){(float)((double)a.x + ((double)b.x-a.x)*t), (float)((double)a.y + ((double)b.y-a.y)*t), (float)((double)a.z + ((double)b.z-a.z)*t)};
}
static Vec4 sk_applied_vec4_lerp(Vec4 a, Vec4 b, double t) {
    return (Vec4){(float)((double)a.x + ((double)b.x-a.x)*t), (float)((double)a.y + ((double)b.y-a.y)*t), (float)((double)a.z + ((double)b.z-a.z)*t), (float)((double)a.w + ((double)b.w-a.w)*t)};
}
