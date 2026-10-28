use super::*;

impl Lowerer {
    fn when_equal(
        &mut self,
        left: &Value,
        right: &Value,
        subject: Option<&str>,
    ) -> Result<Value, String> {
        if left.ty != right.ty {
            if let Some(value) = self.numeric_binary("==", left, right)? {
                return Ok(value);
            }
            return Err(self.error("incompatible when case"));
        }
        if matches!(left.ty, Type::Text | Type::Path) {
            let right = self.argument(right);
            return Ok(self.scalar(
                Type::Bool,
                format!(
                    "{}({},{right}) == 0",
                    if left.ty == Type::Text {
                        "sk_unicode_compare"
                    } else {
                        "sk_unicode_path_compare"
                    },
                    subject.unwrap()
                ),
            ));
        }
        if let Some(value) = self.numeric_binary("==", left, right)? {
            return Ok(value);
        }
        if let Some(value) = self.unit_binary("==", left, right)? {
            return Ok(value);
        }
        if let Some(value) = self.vector_binary("==", left, right)? {
            return Ok(value);
        }
        if matches!(left.ty, Type::Color | Type::Rect) {
            let fields = if left.ty == Type::Color {
                ["r", "g", "b", "a"]
            } else {
                ["x", "y", "width", "height"]
            };
            return Ok(self.scalar(
                Type::Bool,
                fields
                    .iter()
                    .map(|field| format!("({}).{field} == ({}).{field}", left.code, right.code))
                    .collect::<Vec<_>>()
                    .join(" && "),
            ));
        }
        if matches!(
            left.ty,
            Type::Bool
                | Type::Char
                | Type::Symbol
                | Type::FileMode
                | Type::Nominal(_)
                | Type::ErrorReason
                | Type::Key
                | Type::MouseButton
        ) {
            return Ok(self.scalar(Type::Bool, format!("{} == {}", left.code, right.code)));
        }
        Err(self.error("when subject type"))
    }

    pub(super) fn when_statement(&mut self, statement: &Statement) -> Result<bool, String> {
        let Statement::WhenBlock {
            when_expression,
            cases,
            else_block,
            ..
        } = statement
        else {
            return Ok(false);
        };
        self.write("{");
        self.scopes.push(HashMap::new());
        self.cleanup.push(Vec::new());
        self.begin_nodes(expression_nodes(when_expression));
        let value = self.expression(when_expression)?;
        let subject = matches!(value.ty, Type::Text | Type::Path).then(|| self.argument(&value));
        if let Some(frame) = self.frame.take() {
            self.cleanup
                .last_mut()
                .unwrap()
                .push(format!("sk_temp_end(&{frame});"));
        }
        self.cleanup.last_mut().unwrap().append(&mut self.temps);
        let matched = self.id();
        self.write(format!("bool {matched} = false;"));
        for (expressions, body) in cases {
            self.write(format!("if (!{matched}) {{"));
            let selected = self.id();
            self.write(format!("bool {selected} = false;"));
            for expression in expressions {
                self.write(format!("if (!{selected}) {{"));
                self.begin_nodes(expression_nodes(expression));
                let right = if let (Type::Nominal(id), Expression::VariableReference(variant)) =
                    (value.ty, expression)
                {
                    let code = self.nominals[id]
                        .variants
                        .iter()
                        .find(|(name, _)| name == variant)
                        .map(|(_, value)| super::super::unicode_nominals::literal(*value))
                        .ok_or_else(|| self.error("unknown nominal when variant"))?;
                    self.scalar(value.ty, code)
                } else if let (Type::ErrorReason, Expression::VariableReference(variant)) = (value.ty, expression) {
                    let code = crate::error_reasons::index(variant).ok_or_else(|| self.error("unknown ErrorReason variant"))?;
                    self.scalar(Type::ErrorReason, code.to_string())
                } else {
                    self.expression_as(expression, Some(value.ty))?
                };
                let equal = self.when_equal(&value, &right, subject.as_deref())?;
                self.write(format!("{selected} = {};", equal.code));
                self.end();
                self.write("}");
            }
            self.write(format!("if ({selected}) {{ {matched} = true;"));
            self.block(&body.statements)?;
            self.write("}\n}");
        }
        if let Some(body) = else_block {
            self.write(format!("if (!{matched}) {{"));
            self.block(&body.statements)?;
            self.write("}");
        }
        for action in self.cleanup.pop().unwrap().into_iter().rev() {
            self.write(action);
        }
        self.scopes.pop();
        self.write("}");
        Ok(true)
    }
}
