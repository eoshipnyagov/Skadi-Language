//! Text composition and explicit Unicode scalar conversions.
use super::*;

impl Lowerer {
    // Editable references may alias a borrowed List through another parameter.
    fn text_edit_effect(&self, expression: &Expression) -> bool {
        match expression {
            Expression::EditBorrow(_) => true,
            Expression::Call { name, args } => {
                self.callable(name)
                    .is_ok_and(|(_, receiver)| matches!(receiver, Some(Expression::EditBorrow(_))))
                    || args.iter().any(|arg| self.text_edit_effect(arg))
            }
            Expression::RunTask { args, .. } | Expression::ListLiteral(args) => {
                args.iter().any(|arg| self.text_edit_effect(arg))
            }
            Expression::BinaryOp { left, right, .. } => {
                self.text_edit_effect(left)
                    || right
                        .as_deref()
                        .is_some_and(|right| self.text_edit_effect(right))
            }
            Expression::Index { base, index } => {
                self.text_edit_effect(base) || self.text_edit_effect(index)
            }
            Expression::StructConstruction { fields } => {
                fields.values().any(|value| self.text_edit_effect(value))
            }
            Expression::WaitTask { timeout, .. } => timeout
                .as_deref()
                .is_some_and(|timeout| self.text_edit_effect(timeout)),
            _ => false,
        }
    }

    pub(super) fn text_call(
        &mut self,
        name: &str,
        args: &[Expression],
    ) -> Result<Option<Value>, String> {
        let value = match (name, args) {
            ("replace", [text, needle, replacement]) => {
                let text = self.expression(text)?;
                if text.ty != Type::Text {
                    return Err(self.error("non-Text replace source"));
                }
                let text = self.argument(&text);
                let needle = self.expression(needle)?;
                if needle.ty != Type::Text {
                    return Err(self.error("non-Text replace needle"));
                }
                let needle = self.argument(&needle);
                let replacement = self.expression(replacement)?;
                if replacement.ty != Type::Text {
                    return Err(self.error("non-Text replace replacement"));
                }
                let replacement = self.argument(&replacement);
                let result = self.temporary();
                self.require(format!(
                    "sk_unicode_replace(&{result},{text},{needle},{replacement},NULL)"
                ));
                Value {
                    ty: Type::Text,
                    code: result,
                    owned: true,
                    literal: false,
                }
            }
            ("text_bytes", [text]) => {
                let text = self.expression(text)?;
                if text.ty != Type::Text {
                    return Err(self.error("non-Text text_bytes source"));
                }
                let text = self.argument(&text);
                let ty = self.parse_type(Some("u8 List"))?;
                let result = self.temporary_type(ty, "sk_mem_current()");
                self.require(format!("sk_unicode_text_bytes(&{result},{text},NULL)"));
                Value {
                    ty,
                    code: result,
                    owned: true,
                    literal: false,
                }
            }
            ("text_from_utf8", [bytes]) => {
                let ty = self.parse_type(Some("u8 List"))?;
                let bytes = self.expression_as(bytes, Some(ty))?;
                if bytes.ty != ty {
                    return Err(self.error("non-u8 List text_from_utf8 source"));
                }
                // No later argument can mutate this array before the synchronous read.
                if let Type::PodList(element) = ty
                    && !self.pod_lists.contains(&element)
                {
                    self.pod_lists.push(element);
                }
                let result = self.temporary();
                let error = self.id();
                self.write(format!("SkUnicodeTextError {error} = {{0}};"));
                self.require_source(
                    format!(
                        "sk_unicode_text_from_utf8(&{result},({}).data,({}).length,&{error})",
                        bytes.code, bytes.code
                    ),
                    &error,
                );
                Value {
                    ty: Type::Text,
                    code: result,
                    owned: true,
                    literal: false,
                }
            }
            ("join", [parts, separator]) => {
                let mut parts = self.expression_as(parts, Some(Type::TextList))?;
                if parts.ty != Type::TextList {
                    return Err(self.error("non-Text List join operand"));
                }
                if !parts.owned && self.text_edit_effect(separator) {
                    let snapshot =
                        self.temporary_type(Type::TextList, &format!("({}).region", parts.code));
                    self.assign_managed(&snapshot, &parts, false);
                    parts = Value {
                        ty: Type::TextList,
                        code: snapshot,
                        owned: true,
                        literal: false,
                    };
                }
                let separator = self.expression(separator)?;
                if separator.ty != Type::Text {
                    return Err(self.error("non-Text join separator"));
                }
                let separator = self.argument(&separator);
                let result = self.temporary();
                self.require(format!(
                    "sk_unicode_join(&{result}, &({}), {separator}, NULL)",
                    parts.code
                ));
                Value {
                    ty: Type::Text,
                    code: result,
                    owned: true,
                    literal: false,
                }
            }
            ("symbol_text", [symbol]) => {
                let symbol = self.expression_as(symbol, Some(Type::Symbol))?;
                if symbol.ty != Type::Symbol {
                    return Err(self.error("non-Symbol symbol_text operand"));
                }
                let result = self.temporary();
                self.require(format!(
                    "sk_unicode_binding_symbol(&{result}, {}, SIZE_MAX, NULL)",
                    symbol.code
                ));
                Value {
                    ty: Type::Text,
                    code: result,
                    owned: true,
                    literal: false,
                }
            }
            ("symbol_code", [symbol]) => {
                let symbol = self.expression_as(symbol, Some(Type::Symbol))?;
                if symbol.ty != Type::Symbol {
                    return Err(self.error("non-Symbol symbol_code operand"));
                }
                self.scalar(Type::Fixed(Integer::U32), symbol.code)
            }
            ("symbol_from_text" | "symbol_from_code", [argument]) => {
                let argument = if name == "symbol_from_code"
                    && let Some(value) =
                        super::super::numeric_support::signed_integer_literal(argument)
                {
                    // Explicit checked conversion must see the literal before
                    // any platform Int narrowing, just like numeric casts.
                    let kind = if value < 0 {
                        Integer::I64
                    } else if value <= i128::from(u32::MAX) {
                        Integer::U32
                    } else {
                        Integer::U64
                    };
                    self.scalar(
                        Type::Fixed(kind),
                        super::super::numeric_support::emit_integer_literal(value),
                    )
                } else {
                    self.expression(argument)?
                };
                let result = self.scalar(Type::Symbol, "0".into());
                let error = self.id();
                self.write(format!("SkUnicodeTextError {error} = {{0}};"));
                let call = if name == "symbol_from_text" {
                    if argument.ty != Type::Text {
                        return Err(self.error("non-Text symbol_from_text operand"));
                    }
                    let argument = self.argument(&argument);
                    format!(
                        "sk_unicode_symbol_from_text({argument}, &{}, &{error})",
                        result.code
                    )
                } else {
                    if !argument.ty.integer() {
                        return Err(self.error("non-integer symbol_from_code operand"));
                    }
                    format!(
                        "sk_unicode_symbol_from_code((uint64_t){}, &{}, &{error})",
                        argument.code, result.code
                    )
                };
                self.require_source(call, &error);
                result
            }
            _ => return Ok(None),
        };
        Ok(Some(value))
    }
}
