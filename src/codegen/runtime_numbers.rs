//! Shared math, checked numeric, wrapping and bit runtime.
use super::IntWidth;

pub(super) fn emit_unsigned_unit_runtime(out: &mut String) {
    out.push_str(
        r#"
static uint64_t sk_unit_magnitude(int64_t value) {
    return value < 0 ? (uint64_t)(-(value + 1)) + 1 : (uint64_t)value;
}
static int64_t sk_unit_signed(uint64_t magnitude, bool negative) {
    uint64_t limit = negative ? (UINT64_C(1) << 63) : (uint64_t)INT64_MAX;
    if (magnitude > limit) sk_numeric_panic("unit result outside i64");
    if (negative && magnitude == (UINT64_C(1) << 63)) return INT64_MIN;
    return negative ? -(int64_t)magnitude : (int64_t)magnitude;
}
static int64_t sk_unit_mul_u64(int64_t value, uint64_t factor) {
    return sk_unit_signed(sk_num_mul_u64(sk_unit_magnitude(value), factor), value < 0);
}
static int64_t sk_unit_div_u64(int64_t value, uint64_t divisor) {
    return sk_unit_signed(sk_num_div_u64(sk_unit_magnitude(value), divisor), value < 0);
}
"#,
    );
}

pub(super) fn emit_math_runtime(out: &mut String) {
    out.push_str("#ifndef M_PI\n#define M_PI 3.14159265358979323846\n#endif\n");
    out.push_str("#ifndef M_E\n#define M_E 2.71828182845904523536\n#endif\n\n");
    out.push_str(
        "static int64_t sk_math_min_int(int64_t a, int64_t b) { return a < b ? a : b; }\n",
    );
    out.push_str(
        "static int64_t sk_math_max_int(int64_t a, int64_t b) { return a > b ? a : b; }\n",
    );
    out.push_str("static int64_t sk_math_clamp_int(int64_t v, int64_t lo, int64_t hi) { return v < lo ? lo : (v > hi ? hi : v); }\n");
    out.push_str("static int64_t sk_math_sign_int(int64_t v) { return (v > 0) - (v < 0); }\n");
    out.push_str("static float sk_math_min_float(float a, float b) { return fminf(a, b); }\n");
    out.push_str("static float sk_math_max_float(float a, float b) { return fmaxf(a, b); }\n");
    out.push_str("static float sk_math_clamp_float(float v, float lo, float hi) { return v < lo ? lo : (v > hi ? hi : v); }\n");
    out.push_str(
        "static float sk_math_sign_float(float v) { return isnan(v) ? v : (float)((v > 0.0f) - (v < 0.0f)); }\n",
    );
    out.push_str("static float sk_math_fract_float(float v) { return v - floorf(v); }\n");
    out.push_str(
        "static float sk_math_lerp_float(float a, float b, float t) { return a + (b - a) * t; }\n",
    );
    out.push_str("static float sk_math_inverse_lerp_float(float a, float b, float v) { return (v - a) / (b - a); }\n");
    out.push_str("static float sk_math_remap_float(float v, float in_a, float in_b, float out_a, float out_b) { return sk_math_lerp_float(out_a, out_b, sk_math_inverse_lerp_float(in_a, in_b, v)); }\n");
    out.push_str("static float sk_math_smoothstep_float(float edge_a, float edge_b, float v) { float t = sk_math_clamp_float(sk_math_inverse_lerp_float(edge_a, edge_b, v), 0.0f, 1.0f); return t * t * (3.0f - 2.0f * t); }\n");
    out.push_str("static double sk_math_min_f64(double a, double b) { return fmin(a, b); }\n");
    out.push_str("static double sk_math_max_f64(double a, double b) { return fmax(a, b); }\n");
    out.push_str("static double sk_math_clamp_f64(double v, double lo, double hi) { return v < lo ? lo : (v > hi ? hi : v); }\n");
    out.push_str("static double sk_math_sign_f64(double v) { return isnan(v) ? v : (double)((v > 0.0) - (v < 0.0)); }\n");
    out.push_str("static double sk_math_fract_f64(double v) { return v - floor(v); }\n");
    out.push_str("static double sk_math_lerp_f64(double a, double b, double t) { return a + (b - a) * t; }\n");
    out.push_str("static double sk_math_inverse_lerp_f64(double a, double b, double v) { return (v - a) / (b - a); }\n");
    out.push_str("static double sk_math_remap_f64(double v, double in_a, double in_b, double out_a, double out_b) { return sk_math_lerp_f64(out_a, out_b, sk_math_inverse_lerp_f64(in_a, in_b, v)); }\n");
    out.push_str("static double sk_math_smoothstep_f64(double edge_a, double edge_b, double v) { double t = sk_math_clamp_f64(sk_math_inverse_lerp_f64(edge_a, edge_b, v), 0.0, 1.0); return t * t * (3.0 - 2.0 * t); }\n");
    out.push_str("static float sk_math_normalize_angle(float radians) { float wrapped = fmodf(radians + (float)M_PI, 2.0f * (float)M_PI); if (wrapped < 0.0f) wrapped += 2.0f * (float)M_PI; return wrapped - (float)M_PI; }\n\n");
}

pub(super) fn emit_bit_runtime(out: &mut String) {
    out.push_str(
        "static void sk_bit_panic(const char *operation, int64_t index, int64_t width) {\n",
    );
    out.push_str("    fprintf(stderr, \"Skadi bit runtime error [SC-RT-340]: %s index %lld is outside 0..%lld\\n\", operation, (long long)index, (long long)(width - 1));\n");
    out.push_str("    exit(1);\n}\n\n");

    for (suffix, c_type, unsigned_type, bits) in [
        ("i8", "int8_t", "uint8_t", 8),
        ("i16", "int16_t", "uint16_t", 16),
        ("i32", "int32_t", "uint32_t", 32),
        ("i64", "int64_t", "uint64_t", 64),
        ("u8", "uint8_t", "uint8_t", 8),
        ("u16", "uint16_t", "uint16_t", 16),
        ("u32", "uint32_t", "uint32_t", 32),
        ("u64", "uint64_t", "uint64_t", 64),
    ] {
        emit_bit_helpers_for(out, suffix, c_type, unsigned_type, bits);
    }
    out.push('\n');
}

pub(super) fn emit_numeric_runtime(out: &mut String, int_width: IntWidth) {
    out.push_str(
        "static void sk_numeric_panic(const char *message) {\n    fprintf(stderr, \"Skadi numeric runtime error [SC-RT-350]: %s\\n\", message);\n    exit(1);\n}\n\n",
    );

    let int_spec = match int_width {
        IntWidth::I8 => ("INT8_MIN", "INT8_MAX"),
        IntWidth::I16 => ("INT16_MIN", "INT16_MAX"),
        IntWidth::I32 => ("INT32_MIN", "INT32_MAX"),
        IntWidth::I64 => ("INT64_MIN", "INT64_MAX"),
    };
    for (suffix, c_type, min, max) in [
        ("int", "SkInt", int_spec.0, int_spec.1),
        ("i8", "int8_t", "INT8_MIN", "INT8_MAX"),
        ("i16", "int16_t", "INT16_MIN", "INT16_MAX"),
        ("i32", "int32_t", "INT32_MIN", "INT32_MAX"),
        ("i64", "int64_t", "INT64_MIN", "INT64_MAX"),
    ] {
        out.push_str(&format!(
            "static {c_type} sk_num_add_{suffix}({c_type} a, {c_type} b) {{ if ((b > 0 && a > {max} - b) || (b < 0 && a < {min} - b)) sk_numeric_panic(\"integer addition overflow\"); return ({c_type})(a + b); }}\n"
        ));
        out.push_str(&format!(
            "static {c_type} sk_num_sub_{suffix}({c_type} a, {c_type} b) {{ if ((b > 0 && a < {min} + b) || (b < 0 && a > {max} + b)) sk_numeric_panic(\"integer subtraction overflow\"); return ({c_type})(a - b); }}\n"
        ));
        out.push_str(&format!(
            "static {c_type} sk_num_mul_{suffix}({c_type} a, {c_type} b) {{ if (a == 0 || b == 0) return 0; if ((a == -1 && b == {min}) || (b == -1 && a == {min})) sk_numeric_panic(\"integer multiplication overflow\"); if (a > 0 ? (b > 0 ? a > {max} / b : b < {min} / a) : (b > 0 ? a < {min} / b : a < {max} / b)) sk_numeric_panic(\"integer multiplication overflow\"); return ({c_type})(a * b); }}\n"
        ));
        out.push_str(&format!(
            "static {c_type} sk_num_div_{suffix}({c_type} a, {c_type} b) {{ if (b == 0) sk_numeric_panic(\"integer division by zero\"); if (a == {min} && b == -1) sk_numeric_panic(\"integer division overflow\"); return ({c_type})(a / b); }}\n"
        ));
        out.push_str(&format!(
            "static {c_type} sk_num_mod_{suffix}({c_type} a, {c_type} b) {{ if (b == 0) sk_numeric_panic(\"integer remainder by zero\"); if (a == {min} && b == -1) return 0; return ({c_type})(a % b); }}\n"
        ));
        out.push_str(&format!(
            "static {c_type} sk_num_neg_{suffix}({c_type} value) {{ if (value == {min}) sk_numeric_panic(\"integer negation overflow\"); return ({c_type})(-value); }}\n"
        ));
        out.push_str(&format!(
            "static {c_type} sk_num_abs_{suffix}({c_type} value) {{ if (value == {min}) sk_numeric_panic(\"integer absolute value overflow\"); return ({c_type})(value < 0 ? -value : value); }}\n"
        ));
        out.push_str(&format!(
            "static {c_type} sk_num_pow_{suffix}({c_type} base, {c_type} exponent) {{ if (exponent < 0) sk_numeric_panic(\"negative integer exponent\"); {c_type} result = 1; while (exponent > 0) {{ if (exponent & 1) result = sk_num_mul_{suffix}(result, base); exponent = ({c_type})(exponent / 2); if (exponent > 0) base = sk_num_mul_{suffix}(base, base); }} return result; }}\n"
        ));
    }

    for (suffix, c_type, max) in [
        ("u8", "uint8_t", "UINT8_MAX"),
        ("u16", "uint16_t", "UINT16_MAX"),
        ("u32", "uint32_t", "UINT32_MAX"),
        ("u64", "uint64_t", "UINT64_MAX"),
    ] {
        out.push_str(&format!(
            "static {c_type} sk_num_abs_{suffix}({c_type} value) {{ return value; }}\n"
        ));
        out.push_str(&format!(
            "static {c_type} sk_num_add_{suffix}({c_type} a, {c_type} b) {{ if (a > {max} - b) sk_numeric_panic(\"integer addition overflow\"); return ({c_type})(a + b); }}\n"
        ));
        out.push_str(&format!(
            "static {c_type} sk_num_sub_{suffix}({c_type} a, {c_type} b) {{ if (a < b) sk_numeric_panic(\"integer subtraction overflow\"); return ({c_type})(a - b); }}\n"
        ));
        out.push_str(&format!(
            "static {c_type} sk_num_mul_{suffix}({c_type} a, {c_type} b) {{ if (b != 0 && a > {max} / b) sk_numeric_panic(\"integer multiplication overflow\"); return ({c_type})(a * b); }}\n"
        ));
        out.push_str(&format!(
            "static {c_type} sk_num_div_{suffix}({c_type} a, {c_type} b) {{ if (b == 0) sk_numeric_panic(\"integer division by zero\"); return ({c_type})(a / b); }}\n"
        ));
        out.push_str(&format!(
            "static {c_type} sk_num_mod_{suffix}({c_type} a, {c_type} b) {{ if (b == 0) sk_numeric_panic(\"integer remainder by zero\"); return ({c_type})(a % b); }}\n"
        ));
        out.push_str(&format!(
            "static {c_type} sk_num_pow_{suffix}({c_type} base, {c_type} exponent) {{ {c_type} result = 1; while (exponent > 0) {{ if (exponent & 1) result = sk_num_mul_{suffix}(result, base); exponent = ({c_type})(exponent / 2); if (exponent > 0) base = sk_num_mul_{suffix}(base, base); }} return result; }}\n"
        ));
    }
    out.push('\n');
}

pub(super) fn emit_wrapping_runtime(out: &mut String) {
    for (suffix, signed_type, unsigned_type, signed_min, signed_max) in [
        ("i8", "int8_t", "uint8_t", "INT8_MIN", "INT8_MAX"),
        ("i16", "int16_t", "uint16_t", "INT16_MIN", "INT16_MAX"),
        ("i32", "int32_t", "uint32_t", "INT32_MIN", "INT32_MAX"),
        ("i64", "int64_t", "uint64_t", "INT64_MIN", "INT64_MAX"),
    ] {
        out.push_str(&format!(
            "static {signed_type} sk_wrap_bits_{suffix}({unsigned_type} bits) {{ if (bits <= ({unsigned_type}){signed_max}) return ({signed_type})bits; {unsigned_type} magnitude = ({unsigned_type})(~bits + ({unsigned_type})1); if (magnitude == ({unsigned_type}){signed_max} + ({unsigned_type})1) return {signed_min}; return ({signed_type})(-({signed_type})magnitude); }}\n"
        ));
        for (operation, operator) in [("add", "+"), ("sub", "-"), ("mul", "*")] {
            out.push_str(&format!(
                "static {signed_type} sk_wrap_{operation}_{suffix}({signed_type} a, {signed_type} b) {{ {unsigned_type} bits = ({unsigned_type})((uint64_t)({unsigned_type})a {operator} (uint64_t)({unsigned_type})b); return sk_wrap_bits_{suffix}(bits); }}\n"
            ));
        }
        out.push_str(&format!(
            "static {signed_type} sk_wrap_neg_{suffix}({signed_type} value) {{ {unsigned_type} bits = ({unsigned_type})(0ULL - (uint64_t)({unsigned_type})value); return sk_wrap_bits_{suffix}(bits); }}\n"
        ));
    }
    for (suffix, unsigned_type) in [
        ("u8", "uint8_t"),
        ("u16", "uint16_t"),
        ("u32", "uint32_t"),
        ("u64", "uint64_t"),
    ] {
        for (operation, operator) in [("add", "+"), ("sub", "-"), ("mul", "*")] {
            out.push_str(&format!(
                "static {unsigned_type} sk_wrap_{operation}_{suffix}({unsigned_type} a, {unsigned_type} b) {{ return ({unsigned_type})((uint64_t)a {operator} (uint64_t)b); }}\n"
            ));
        }
        out.push_str(&format!(
            "static {unsigned_type} sk_wrap_neg_{suffix}({unsigned_type} value) {{ return ({unsigned_type})(0ULL - (uint64_t)value); }}\n"
        ));
    }
    out.push('\n');
}

fn emit_bit_helpers_for(
    out: &mut String,
    suffix: &str,
    c_type: &str,
    unsigned_type: &str,
    bits: u32,
) {
    for (name, operator) in [("and", "&"), ("or", "|"), ("xor", "^")] {
        out.push_str(&format!(
            "static {c_type} sk_bit_{name}_{suffix}({c_type} a, {c_type} b) {{ return ({c_type})(({unsigned_type})a {operator} ({unsigned_type})b); }}\n"
        ));
    }
    out.push_str(&format!(
        "static {c_type} sk_bit_not_{suffix}({c_type} value) {{ return ({c_type})(~({unsigned_type})value); }}\n"
    ));
    out.push_str(&format!(
        "static {c_type} sk_bit_shift_left_{suffix}({c_type} value, int64_t index) {{ if (index < 0 || index >= {bits}) sk_bit_panic(\"bit_shift_left\", index, {bits}); return ({c_type})(({unsigned_type})value << index); }}\n"
    ));
    out.push_str(&format!(
        "static {c_type} sk_bit_shift_right_{suffix}({c_type} value, int64_t index) {{ if (index < 0 || index >= {bits}) sk_bit_panic(\"bit_shift_right\", index, {bits}); return ({c_type})(({unsigned_type})value >> index); }}\n"
    ));
    out.push_str(&format!(
        "static bool sk_bit_is_set_{suffix}({c_type} value, int64_t index) {{ if (index < 0 || index >= {bits}) sk_bit_panic(\"bit_is_set\", index, {bits}); return ((({unsigned_type})value >> index) & 1u) != 0; }}\n"
    ));
    for (name, operator) in [("set", "|"), ("clear", "&"), ("toggle", "^")] {
        let mask = if name == "clear" {
            format!("~(({unsigned_type})1u << index)")
        } else {
            format!("(({unsigned_type})1u << index)")
        };
        out.push_str(&format!(
            "static {c_type} sk_bit_{name}_{suffix}({c_type} value, int64_t index) {{ if (index < 0 || index >= {bits}) sk_bit_panic(\"bit_{name}\", index, {bits}); return ({c_type})(({unsigned_type})value {operator} {mask}); }}\n"
        ));
    }
    out.push_str(&format!(
        "static {c_type} sk_bit_write_{suffix}({c_type} value, int64_t index, bool enabled) {{ return enabled ? sk_bit_set_{suffix}(value, index) : sk_bit_clear_{suffix}(value, index); }}\n"
    ));
}
