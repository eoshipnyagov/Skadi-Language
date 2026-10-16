use super::*;

impl Lowerer {
    pub(super) fn range_statement(&mut self, statement: &Statement) -> Result<bool, String> {
        let Statement::ForLoop {
            initialization: Some(item),
            condition: Some(collection),
            body,
            style: ForLoopStyle::IterateAs | ForLoopStyle::ForIn,
            ..
        } = statement
        else {
            return Ok(false);
        };
        let Expression::Call { name, args } = collection.as_ref() else {
            return Ok(false);
        };
        if name != "range" {
            return Ok(false);
        }
        let Expression::VariableReference(item) = item.as_ref() else {
            return Err(self.error("non-binding range iterator"));
        };
        self.needs_range = true;
        self.write("{");
        self.scopes.push(HashMap::new());
        self.cleanup.push(Vec::new());
        self.begin(statement);
        // Snapshot effectful operands in source order. Pure integer literals can wait
        // until the evaluated operand types establish their contextual width.
        let mut prepared = Vec::new();
        for arg in args {
            if super::super::numeric_support::signed_integer_literal(arg).is_some() {
                prepared.push(None);
            } else {
                let value = self.expression(arg)?;
                prepared.push(Some(self.scalar(value.ty, value.code)));
            }
        }
        let ty = prepared
            .iter()
            .flatten()
            .next()
            .map(|value| value.ty)
            .unwrap_or(Type::Int);
        let mut values = Vec::new();
        for (arg, value) in args.iter().zip(prepared) {
            let value = if let Some(value) = value {
                value
            } else {
                self.expression_as(arg, Some(ty))?
            };
            values.push(self.scalar(ty, value.code).code);
        }
        self.end();
        let (start, stop, step) = match values.as_slice() {
            [stop] => ("0", stop.as_str(), "1"),
            [start, stop] => (start.as_str(), stop.as_str(), "1"),
            [start, stop, step] => (start.as_str(), stop.as_str(), step.as_str()),
            _ => return Err(self.error("range arity")),
        };
        let cursor = self.id();
        let local = self.id();
        self.write(format!("for (SkRange {cursor} = sk_range_create({start}, {stop}, {step}); {cursor}.active; sk_range_advance(&{cursor})) {{"));
        self.loop_depths.push(self.cleanup.len());
        self.scopes.push(HashMap::new());
        self.cleanup.push(Vec::new());
        self.write(format!(
            "{} {local} = ({}){cursor}.current;",
            ty.c(),
            ty.c()
        ));
        self.bind(
            item,
            Variable {
                ty,
                code: local,
                external: false,
            },
        );
        self.block(&body.statements)?;
        for action in self.cleanup.pop().unwrap().into_iter().rev() {
            self.write(action);
        }
        self.scopes.pop();
        self.loop_depths.pop();
        self.write("}");
        for action in self.cleanup.pop().unwrap().into_iter().rev() {
            self.write(action);
        }
        self.scopes.pop();
        self.write("}");
        Ok(true)
    }
}
