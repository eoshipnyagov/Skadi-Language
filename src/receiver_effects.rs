//! Shared, conservative receiver effects for const method lowering and view calls.
use std::collections::{HashMap, HashSet};

use crate::ast_nodes::{Expression, Program, Statement};

#[derive(Default)]
struct Effects {
    writes: bool,
    calls: HashSet<String>,
}

impl Effects {
    fn call(&mut self, name: &str, args: &[Expression]) {
        if let Some(method) = name.strip_prefix("my.") {
            self.calls.insert(method.to_string());
        }
        for arg in args {
            self.expression(arg);
        }
    }

    fn expression(&mut self, expression: &Expression) {
        match expression {
            Expression::EditBorrow(name) | Expression::Move(name) => self.writes |= name == "my",
            Expression::Call { name, args } => self.call(name, args),
            Expression::RunTask { call_name, args } => self.call(call_name, args),
            Expression::ListLiteral(items) => {
                for item in items {
                    self.expression(item);
                }
            }
            Expression::StructConstruction { fields } => {
                for value in fields.values() {
                    self.expression(value);
                }
            }
            Expression::Index { base, index } => {
                self.expression(base);
                self.expression(index);
            }
            Expression::BinaryOp { left, right, .. } => {
                self.expression(left);
                if let Some(right) = right {
                    self.expression(right);
                }
            }
            Expression::WaitTask { timeout, .. } => {
                if let Some(timeout) = timeout {
                    self.expression(timeout);
                }
            }
            Expression::LiteralInt(_)
            | Expression::LiteralFloat(_)
            | Expression::LiteralBool(_)
            | Expression::LiteralChar(_)
            | Expression::LiteralString(_)
            | Expression::LiteralDuration { .. }
            | Expression::LiteralByteSize { .. }
            | Expression::LiteralAngle { .. }
            | Expression::VariableReference(_)
            | Expression::ViewBorrow(_)
            | Expression::MemberAccess { .. }
            | Expression::Stopping
            | Expression::TimedOut => {}
        }
    }

    fn statements(&mut self, statements: &[Statement]) {
        for statement in statements {
            match statement {
                Statement::VarDecl {
                    value, on_error, ..
                } => {
                    self.expression(value);
                    if let Some(handler) = on_error {
                        self.statements(&handler.statements);
                    }
                }
                Statement::MemoryDecl { size, on_error, .. } => {
                    self.expression(size);
                    if let Some(handler) = on_error {
                        self.statements(&handler.statements);
                    }
                }
                Statement::Assignment { target, value, .. } => {
                    self.writes |= target == "my";
                    self.expression(value);
                }
                Statement::FieldAssignment { object, value, .. } => {
                    self.writes |= object == "my";
                    self.expression(value);
                }
                Statement::IndexAssignment {
                    target,
                    index,
                    value,
                    ..
                } => {
                    self.writes |= target == "my";
                    self.expression(index);
                    self.expression(value);
                }
                Statement::IncDec { target, .. } => self.writes |= target == "my",
                Statement::ListPush {
                    list_name, value, ..
                } => {
                    self.writes |= list_name == "my";
                    self.expression(value);
                }
                Statement::ListPopOnError {
                    target,
                    list_name,
                    on_error,
                    ..
                } => {
                    self.writes |= target == "my" || list_name == "my";
                    self.statements(&on_error.statements);
                }
                Statement::DangerAssignOnError {
                    target,
                    call_name,
                    args,
                    on_error,
                    ..
                } => {
                    self.writes |= target == "my";
                    self.call(call_name, args);
                    self.statements(&on_error.statements);
                }
                Statement::DangerCallOnError {
                    call_name,
                    args,
                    on_error,
                    ..
                } => {
                    self.call(call_name, args);
                    self.statements(&on_error.statements);
                }
                Statement::IfStatement {
                    condition,
                    then_block,
                    else_block,
                    ..
                } => {
                    self.expression(condition);
                    self.statements(&then_block.statements);
                    if let Some(block) = else_block {
                        self.statements(&block.statements);
                    }
                }
                Statement::WhileLoop {
                    condition, body, ..
                } => {
                    self.expression(condition);
                    self.statements(&body.statements);
                }
                Statement::ForLoop {
                    initialization,
                    condition,
                    update,
                    legacy_parts,
                    body,
                    ..
                } => {
                    self.writes |= legacy_parts.is_some();
                    for expression in [initialization, condition, update].into_iter().flatten() {
                        self.expression(expression);
                    }
                    self.statements(&body.statements);
                }
                Statement::WhenBlock {
                    when_expression,
                    cases,
                    else_block,
                    ..
                } => {
                    self.expression(when_expression);
                    for (values, block) in cases {
                        for value in values {
                            self.expression(value);
                        }
                        self.statements(&block.statements);
                    }
                    if let Some(block) = else_block {
                        self.statements(&block.statements);
                    }
                }
                Statement::LoopStatement { body, .. } | Statement::OnBlock { body, .. } => {
                    self.statements(&body.statements)
                }
                Statement::PlaceIn { body, on_error, .. } => {
                    self.statements(&body.statements);
                    if let Some(handler) = on_error {
                        self.statements(&handler.statements);
                    }
                }
                Statement::ExpressionStatement { expr, .. } => self.expression(expr),
                Statement::ReturnStatement { value, .. } => {
                    if let Some(value) = value {
                        self.expression(value);
                    }
                }
                Statement::BlockStatement { statements, .. }
                | Statement::OnErrorBlock { statements, .. } => self.statements(statements),
                Statement::MemoryClear { memory_name, .. } => self.writes |= memory_name == "my",
                Statement::StopTask { task_name, .. } => self.writes |= task_name == "my",
                Statement::FunctionDef { .. }
                | Statement::StructDecl { .. }
                | Statement::LabelDecl { .. }
                | Statement::TagDecl { .. }
                | Statement::BreakStatement { .. }
                | Statement::ContinueStatement { .. }
                | Statement::PassStatement { .. }
                | Statement::ReturnError { .. } => {}
            }
        }
    }
}

pub(crate) fn read_only_methods(program: &Program) -> HashSet<String> {
    let mut effects = HashMap::new();
    for statement in &program.statements {
        if let Statement::StructDecl { name, methods, .. } = statement {
            for method in methods {
                let mut summary = Effects::default();
                summary.statements(&method.body.statements);
                summary.calls = summary
                    .calls
                    .into_iter()
                    .map(|call| format!("{name}.{call}"))
                    .collect();
                effects.insert(format!("{name}.{}", method.name), summary);
            }
        }
    }
    let mut mutable: HashSet<_> = effects
        .iter()
        .filter(|(_, e)| e.writes)
        .map(|(name, _)| name.clone())
        .collect();
    loop {
        let next: Vec<_> = effects
            .iter()
            .filter(|(name, e)| {
                !mutable.contains(*name)
                    && e.calls
                        .iter()
                        .any(|call| !effects.contains_key(call) || mutable.contains(call))
            })
            .map(|(name, _)| name.clone())
            .collect();
        if next.is_empty() {
            break;
        }
        mutable.extend(next);
    }
    effects
        .into_keys()
        .filter(|name| !mutable.contains(name))
        .collect()
}
