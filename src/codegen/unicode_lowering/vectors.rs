//! Vector AST adapters; arithmetic stays in the shared vector runtime.
use super::*;

impl Type {
    pub(super) fn vector(self) -> bool {
        matches!(self, Self::Vec2 | Self::Vec3 | Self::Vec4)
    }
    fn vector_suffix(self) -> &'static str {
        match self {
            Self::Vec2 => "vec2",
            Self::Vec3 => "vec3",
            Self::Vec4 => "vec4",
            _ => unreachable!(),
        }
    }
}
impl Lowerer {
    pub(super) fn vector_call(
        &mut self,
        name: &str,
        args: &[Expression],
    ) -> Result<Option<Value>, String> {
        if !matches!(
            name,
            "dot" | "length" | "length_sq" | "normalize" | "distance" | "distance_sq" | "cross"
        ) {
            return Ok(None);
        }
        let mut values = Vec::new();
        for arg in args {
            values.push(self.expression(arg)?);
        }
        let ty = values[0].ty;
        if !ty.vector() {
            return Err(self.error("non-vector builtin operand"));
        }
        self.needs_vectors = true;
        self.needs_vector_lengths |= matches!(name, "length" | "normalize" | "distance");
        let codes = values
            .iter()
            .map(|value| value.code.as_str())
            .collect::<Vec<_>>()
            .join(",");
        Ok(Some(self.scalar(
            if matches!(name, "normalize" | "cross") {
                ty
            } else {
                Type::Float
            },
            format!("sk_{}_{name}({codes})", ty.vector_suffix()),
        )))
    }
    pub(super) fn vector_unary(&mut self, op: &str, value: &Value) -> Option<Value> {
        if op != "neg" || !value.ty.vector() {
            return None;
        }
        self.needs_vectors = true;
        Some(self.scalar(
            value.ty,
            format!("sk_{}_neg({})", value.ty.vector_suffix(), value.code),
        ))
    }
    pub(super) fn vector_binary(
        &mut self,
        op: &str,
        left: &Value,
        right: &Value,
    ) -> Result<Option<Value>, String> {
        if !left.ty.vector() && !right.ty.vector() {
            return Ok(None);
        }
        self.needs_vectors = true;
        let ty = if left.ty.vector() { left.ty } else { right.ty };
        let code = match (op, left.ty.vector(), right.ty.vector()) {
            ("+" | "-", true, true) => format!(
                "sk_{}_{}({}, {})",
                ty.vector_suffix(),
                if op == "+" { "add" } else { "sub" },
                left.code,
                right.code
            ),
            ("*" | "/", true, false) => format!(
                "sk_{}_{}({}, {})",
                ty.vector_suffix(),
                if op == "*" { "scale" } else { "div" },
                left.code,
                right.code
            ),
            ("*", false, true) => format!(
                "sk_{}_scale({}, {})",
                ty.vector_suffix(),
                right.code,
                left.code
            ),
            _ => return Err(self.error("vector operator")),
        };
        Ok(Some(self.scalar(ty, code)))
    }
}
