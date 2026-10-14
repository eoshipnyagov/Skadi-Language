use std::collections::HashSet;

use crate::ast_nodes::{BlockStatement, BorrowMode, Expression, FunctionParam, Statement};

pub(super) fn candidates<'a>(
    parameters: &'a [FunctionParam],
    body: &BlockStatement,
) -> Vec<&'a FunctionParam> {
    parameters
        .iter()
        .filter(|parameter| {
            if parameter.borrow != BorrowMode::Value
                || !parameter
                    .param_type
                    .as_deref()
                    .is_some_and(|ty| ty.ends_with(" List"))
            {
                return false;
            }
            let mut used = false;
            statements(
                &body.statements,
                &parameter.name,
                &mut HashSet::new(),
                &mut used,
            ) && used
        })
        .collect()
}

// Unknown calls can mutate a global that aliases the caller's original List,
// even when the candidate parameter is not passed to that call.
fn expression(value: &Expression, parameter: &str, used: &mut bool) -> bool {
    match value {
        Expression::VariableReference(name) => {
            *used |= name == parameter;
            true
        }
        Expression::MemberAccess { base, .. } => {
            *used |= base == parameter;
            true
        }
        Expression::LiteralInt(_)
        | Expression::LiteralFloat(_)
        | Expression::LiteralBool(_)
        | Expression::LiteralChar(_)
        | Expression::LiteralString(_)
        | Expression::LiteralDuration { .. }
        | Expression::LiteralByteSize { .. }
        | Expression::LiteralAngle { .. } => true,
        Expression::Index { base, index } => {
            expression(base, parameter, used) && expression(index, parameter, used)
        }
        Expression::BinaryOp { left, right, .. } => {
            expression(left, parameter, used)
                && right
                    .as_deref()
                    .is_none_or(|value| expression(value, parameter, used))
        }
        Expression::Call { name, args } if matches!(name.as_str(), "len" | "byte_len") => {
            args.iter().all(|value| expression(value, parameter, used))
        }
        Expression::ListLiteral(values) => values
            .iter()
            .all(|value| expression(value, parameter, used)),
        Expression::StructConstruction { fields } => fields
            .values()
            .all(|value| expression(value, parameter, used)),
        _ => false,
    }
}

fn statements(
    body: &[Statement],
    parameter: &str,
    locals: &mut HashSet<String>,
    used: &mut bool,
) -> bool {
    body.iter().all(|statement| match statement {
        Statement::VarDecl {
            name,
            value,
            on_error,
            ..
        } => {
            if name == parameter || on_error.is_some() || !expression(value, parameter, used) {
                return false;
            }
            locals.insert(name.clone());
            true
        }
        Statement::Assignment { target, value, .. } => {
            target != parameter && locals.contains(target) && expression(value, parameter, used)
        }
        Statement::IncDec { target, .. } => target != parameter && locals.contains(target),
        Statement::ReturnStatement { value, .. } => value.as_deref().is_none_or(|value| {
            !matches!(value, Expression::VariableReference(name) if name == parameter)
                && expression(value, parameter, used)
        }),
        Statement::ExpressionStatement { expr: value, .. } => {
            if let Expression::Call { name, args } = value.as_ref() {
                name == "output" && args.iter().all(|value| expression(value, parameter, used))
            } else {
                expression(value, parameter, used)
            }
        }
        Statement::IfStatement {
            condition,
            then_block,
            else_block,
            ..
        } => {
            expression(condition, parameter, used)
                && statements(&then_block.statements, parameter, &mut locals.clone(), used)
                && else_block.as_ref().is_none_or(|block| {
                    statements(&block.statements, parameter, &mut locals.clone(), used)
                })
        }
        Statement::WhileLoop {
            condition, body, ..
        } => {
            expression(condition, parameter, used)
                && statements(&body.statements, parameter, &mut locals.clone(), used)
        }
        Statement::ForLoop {
            initialization: Some(initialization),
            condition: Some(collection),
            body,
            style,
            ..
        } if *style == crate::ast_nodes::ForLoopStyle::IterateAs => {
            let Expression::VariableReference(iterator) = initialization.as_ref() else {
                return false;
            };
            if iterator == parameter || !expression(collection, parameter, used) {
                return false;
            }
            let mut nested = locals.clone();
            nested.insert(iterator.clone());
            statements(&body.statements, parameter, &mut nested, used)
        }
        Statement::BreakStatement { .. }
        | Statement::ContinueStatement { .. }
        | Statement::PassStatement { .. } => true,
        _ => false,
    })
}
