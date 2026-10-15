use super::*;

impl Lowerer {
    pub(super) fn applied_call(
        &mut self,
        name: &str,
        args: &[Expression],
    ) -> Result<Option<Value>, String> {
        if name == "as_degrees" {
            let value = self.expression(&args[0])?;
            self.needs_math = true;
            return Ok(Some(self.scalar(
                Type::Float,
                format!("({} * 180.0f / (float)M_PI)", value.code),
            )));
        }
        if name == "lerp" && !self.numeric_hint(&args[0]).is_some_and(Type::vector) {
            return Ok(None);
        }
        if !matches!(
            name,
            "duration_from_seconds" | "rotate" | "angle_delta" | "lerp_angle" | "lerp"
        ) {
            return Ok(None);
        }
        self.needs_math = true;
        self.needs_applied = true;
        let mut values = Vec::new();
        for arg in args {
            if name == "duration_from_seconds" {
                if let Some(value) = crate::codegen::numeric_support::signed_integer_literal(arg) {
                    let kind = if value > i128::from(i64::MAX) {
                        Integer::U64
                    } else {
                        Integer::I64
                    };
                    values.push(self.scalar(
                        Type::Fixed(kind),
                        crate::codegen::numeric_support::emit_integer_literal(value),
                    ));
                    continue;
                }
            }
            let expected = if name == "duration_from_seconds" && numbers::floating_literal(arg) {
                Some(Type::F64)
            } else {
                None
            };
            let value = self.expression_as(arg, expected)?;
            values.push(self.scalar(value.ty, value.code));
        }
        if name == "duration_from_seconds" {
            let value = &values[0];
            let result = self.scalar(Type::Duration, "0".into());
            let valid = if value.ty.integer() {
                let bound = if value.ty.numeric_unsigned() {
                    format!("{} <= UINT64_C(9223372036)", value.code)
                } else {
                    format!(
                        "{} >= -INT64_C(9223372036) && {} <= INT64_C(9223372036)",
                        value.code, value.code
                    )
                };
                self.write(format!(
                    "if ({bound}) {} = (int64_t){} * INT64_C(1000000000);",
                    result.code, value.code
                ));
                bound
            } else {
                format!(
                    "sk_applied_duration_seconds((double){}, &{})",
                    value.code, result.code
                )
            };
            self.write(format!("if (!({valid})) {{ sk_unicode_failure = (SkUnicodeFailure){{SK_UNICODE_FAILURE_USER,1}};"));
            self.propagate_failure();
            self.write("}");
            return Ok(Some(result));
        }
        let code = values
            .iter()
            .map(|value| value.code.as_str())
            .collect::<Vec<_>>()
            .join(",");
        let (ty, function) = match name {
            "rotate" => (Type::Vec2, "sk_applied_rotate".to_string()),
            "angle_delta" => (Type::Angle, "sk_applied_angle_delta".to_string()),
            "lerp_angle" => (Type::Angle, "sk_applied_lerp_angle".to_string()),
            "lerp" => (
                values[0].ty,
                format!(
                    "sk_applied_{}_lerp",
                    match values[0].ty {
                        Type::Vec2 => "vec2",
                        Type::Vec3 => "vec3",
                        Type::Vec4 => "vec4",
                        _ => return Err(self.error("non-vector lerp")),
                    }
                ),
            ),
            _ => unreachable!(),
        };
        Ok(Some(self.scalar(ty, format!("{function}({code})"))))
    }
}
