//! Explicit owned Text conversion and stack-only human-readable output.
use super::*;

impl Lowerer {
    fn display_value(&mut self, value: &Value) -> Result<String, String> {
        self.needs_display = true;
        let display = self.id();
        self.write(format!(
            "SkValueDisplay {display} = {{.length=0, .valid=true}};"
        ));
        let code = &value.code;
        let operation = match value.ty {
            Type::Int => format!("sk_display_signed(&{display}, (int64_t){code});"),
            Type::Fixed(kind) if kind.unsigned() => {
                format!("sk_display_unsigned(&{display}, (uint64_t){code});")
            }
            Type::Fixed(_) => format!("sk_display_signed(&{display}, (int64_t){code});"),
            Type::Float | Type::F64 => format!("sk_display_number(&{display}, (double){code});"),
            Type::Bool => format!("sk_display_word(&{display}, {code} ? \"true\" : \"false\");"),
            Type::Angle => format!("sk_display_angle(&{display}, {code});"),
            Type::Duration | Type::ByteSize => format!(
                "sk_display_unit(&{display}, {code}, {});",
                if value.ty == Type::Duration {
                    "true"
                } else {
                    "false"
                }
            ),
            Type::Vec2 | Type::Vec3 | Type::Vec4 => {
                let fields = match value.ty {
                    Type::Vec2 => &["x", "y"][..],
                    Type::Vec3 => &["x", "y", "z"][..],
                    _ => &["x", "y", "z", "w"][..],
                };
                let components = fields
                    .iter()
                    .map(|field| format!("({code}).{field}"))
                    .collect::<Vec<_>>()
                    .join(",");
                format!(
                    "sk_display_vector(&{display}, (const float[]){{{components}}}, {});",
                    fields.len()
                )
            }
            Type::Symbol => format!(
                "if (!sk_utf8_encode({code}, (unsigned char*){display}.bytes, &{display}.length, NULL)) {display}.valid = false;"
            ),
            _ => return Err(self.error("unsupported display operand")),
        };
        self.write(operation);
        Ok(display)
    }

    pub(super) fn output_display(&mut self, value: &Value, status: &str) -> Result<(), String> {
        let display = self.display_value(value)?;
        self.write(format!("if (!{display}.valid || fwrite({display}.bytes,1,{display}.length,stdout) != {display}.length) {status} = 1;"));
        Ok(())
    }

    pub(super) fn display_call(
        &mut self,
        name: &str,
        args: &[Expression],
    ) -> Result<Option<Value>, String> {
        if name != "to_text" {
            return Ok(None);
        }
        let value = self.expression(&args[0])?;
        let result = self.temporary();
        if value.ty == Type::Text {
            self.require(format!(
                "sk_unicode_binding_copy(&{result}, ({}).value, NULL)",
                value.code
            ));
        } else {
            let display = self.display_value(&value)?;
            self.require(format!("{display}.valid && sk_unicode_binding_assign_utf8(&{result}, (const unsigned char*){display}.bytes, {display}.length, SIZE_MAX, NULL)"));
        }
        Ok(Some(Value {
            ty: Type::Text,
            code: result,
            owned: true,
            literal: false,
        }))
    }
}
