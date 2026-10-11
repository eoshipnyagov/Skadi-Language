//! Shared vector declarations and operations.

pub(super) fn emit_vector_declarations(out: &mut String) {
    out.push_str("typedef struct { float x; float y; } Vec2;\n");
    out.push_str("typedef struct { float x; float y; float z; } Vec3;\n");
    out.push_str("typedef struct { float x; float y; float z; float w; } Vec4;\n\n");
}

pub(super) fn emit_vector_runtime(out: &mut String, include_length_helpers: bool) {
    for (name, suffix, fields) in [
        ("Vec2", "vec2", &["x", "y"][..]),
        ("Vec3", "vec3", &["x", "y", "z"][..]),
        ("Vec4", "vec4", &["x", "y", "z", "w"][..]),
    ] {
        for (operation, symbol) in [("add", "+"), ("sub", "-")] {
            out.push_str(&format!(
                "static {name} sk_{suffix}_{operation}({name} a, {name} b) {{ return ({name}){{"
            ));
            for (index, field) in fields.iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                out.push_str(&format!(".{field} = a.{field} {symbol} b.{field}"));
            }
            out.push_str("}; }\n");
        }
        for (operation, symbol) in [("scale", "*"), ("div", "/")] {
            out.push_str(&format!("static {name} sk_{suffix}_{operation}({name} value, float scalar) {{ return ({name}){{"));
            for (index, field) in fields.iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                out.push_str(&format!(".{field} = value.{field} {symbol} scalar"));
            }
            out.push_str("}; }\n");
        }
        out.push_str(&format!(
            "static {name} sk_{suffix}_neg({name} value) {{ return ({name}){{"
        ));
        for (index, field) in fields.iter().enumerate() {
            if index > 0 {
                out.push_str(", ");
            }
            out.push_str(&format!(".{field} = -value.{field}"));
        }
        out.push_str("}; }\n");
        out.push_str(&format!(
            "static float sk_{suffix}_dot({name} a, {name} b) {{ return "
        ));
        for (index, field) in fields.iter().enumerate() {
            if index > 0 {
                out.push_str(" + ");
            }
            out.push_str(&format!("a.{field} * b.{field}"));
        }
        out.push_str("; }\n");
        out.push_str(&format!("static float sk_{suffix}_length_sq({name} value) {{ return sk_{suffix}_dot(value, value); }}\n"));
        out.push_str(&format!("static float sk_{suffix}_distance_sq({name} a, {name} b) {{ return sk_{suffix}_length_sq(sk_{suffix}_sub(a, b)); }}\n"));
        if include_length_helpers {
            let length = fields
                .iter()
                .skip(1)
                .fold("value.x".to_string(), |norm, field| {
                    format!("hypotf({norm}, value.{field})")
                });
            let scale = fields
                .iter()
                .skip(1)
                .fold("fabsf(value.x)".to_string(), |scale, field| {
                    format!("fmaxf({scale}, fabsf(value.{field}))")
                });
            out.push_str(&format!(
                "static float sk_{suffix}_length({name} value) {{ return {length}; }}\n"
            ));
            out.push_str(&format!("static {name} sk_{suffix}_normalize({name} value) {{ float scale = {scale}; if (scale > 0.0f && isfinite(scale)) {{ {name} scaled = sk_{suffix}_div(value, scale); float magnitude = sk_{suffix}_length(scaled); return magnitude > 0.0f ? sk_{suffix}_div(scaled, magnitude) : ({name}){{0}}; }} float magnitude = sk_{suffix}_length(value); return magnitude > 0.0f ? sk_{suffix}_div(value, magnitude) : ({name}){{0}}; }}\n"));
            out.push_str(&format!("static float sk_{suffix}_distance({name} a, {name} b) {{ return sk_{suffix}_length(sk_{suffix}_sub(a, b)); }}\n"));
        }
        out.push('\n');
    }
    out.push_str("static Vec3 sk_vec3_cross(Vec3 a, Vec3 b) { return (Vec3){.x = a.y * b.z - a.z * b.y, .y = a.z * b.x - a.x * b.z, .z = a.x * b.y - a.y * b.x}; }\n\n");
}
