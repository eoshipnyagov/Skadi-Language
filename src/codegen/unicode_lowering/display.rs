//! Explicit owned Text conversion and stack-only human-readable output.
use super::*;

impl Lowerer {
    pub(super) fn output_may_edit(&self, expression: &Expression) -> bool {
        match expression {
            Expression::EditBorrow(_) => true,
            Expression::Call { name, args } => {
                name.rsplit_once('.')
                    .is_some_and(|(_, method)| matches!(method, "push" | "pop" | "reset" | "clear"))
                    || self.callable(name).is_ok_and(|(_, receiver)| {
                        matches!(receiver, Some(Expression::EditBorrow(_)))
                    })
                    || args.iter().any(|arg| self.output_may_edit(arg))
            }
            Expression::BinaryOp { left, right, .. } => {
                self.output_may_edit(left)
                    || right
                        .as_deref()
                        .is_some_and(|value| self.output_may_edit(value))
            }
            Expression::Index { base, index } => {
                self.output_may_edit(base) || self.output_may_edit(index)
            }
            Expression::ListLiteral(items) | Expression::RunTask { args: items, .. } => {
                items.iter().any(|item| self.output_may_edit(item))
            }
            Expression::StructConstruction { fields } => {
                fields.values().any(|value| self.output_may_edit(value))
            }
            _ => false,
        }
    }

    pub(super) fn output_list(&mut self, value: &Value, status: &str) -> Result<(), String> {
        self.needs_list_output = true;
        let element = self
            .element(value.ty)
            .ok_or_else(|| self.error("non-List display operand"))?;
        let list = self.id();
        let index = self.id();
        self.write(format!(
            "const {} *{list} = &({});",
            value.ty.c(),
            value.code
        ));
        self.write(format!("if (fputc('[',stdout) == EOF) {status} = 1;"));
        self.write(format!(
            "for (size_t {index} = 0; {index} < {list}->length; ++{index}) {{"
        ));
        self.write(format!(
            "if ({index} && fputs(\", \",stdout) == EOF) {status} = 1;"
        ));
        let code = format!("{list}->data[{index}]");
        match element {
            Type::Text => self.write(format!("{{ SkUtf8View view = sk_unicode_text_view({code}); if (!sk_list_output_quoted(view.data,view.info.bytes,'\"',false)) {status} = 1; }}")),
            Type::Path => self.write(format!("if (!sk_list_output_quoted((const unsigned char*){code}.data,{code}.bytes,'\"',false)) {status} = 1;")),
            Type::Symbol => self.write(format!("{{ unsigned char bytes[4]; size_t length; if (!sk_utf8_encode({code},bytes,&length,NULL) || !sk_list_output_quoted(bytes,length,39,false)) {status} = 1; }}")),
            Type::Char => self.write(format!("{{ unsigned char byte = (unsigned char){code}; if (!sk_list_output_quoted(&byte,1,39,true)) {status} = 1; }}")),
            _ => {
                let child = Value { ty: element, code, owned: false, literal: false };
                if self.element(element).is_some() { self.output_list(&child, status)?; }
                else { self.output_display(&child, status)?; }
            }
        }
        self.write("}");
        self.write(format!("if (fputc(']',stdout) == EOF) {status} = 1;"));
        Ok(())
    }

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
