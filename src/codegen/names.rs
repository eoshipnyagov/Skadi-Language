//! Escape backend-only collisions without changing the frontend or source text.
use crate::ast_nodes::{BlockStatement, Expression, Program, Statement};

fn identifier(name: &str) -> String {
    let reserved = matches!(
        name,
        "auto"
            | "break"
            | "case"
            | "char"
            | "const"
            | "continue"
            | "default"
            | "do"
            | "double"
            | "else"
            | "enum"
            | "extern"
            | "float"
            | "for"
            | "goto"
            | "if"
            | "inline"
            | "int"
            | "long"
            | "register"
            | "restrict"
            | "return"
            | "short"
            | "signed"
            | "sizeof"
            | "static"
            | "struct"
            | "switch"
            | "typedef"
            | "union"
            | "unsigned"
            | "void"
            | "volatile"
            | "while"
            | "alignas"
            | "alignof"
            | "bool"
            | "false"
            | "true"
            | "nullptr"
            | "static_assert"
            | "thread_local"
            | "typeof"
            | "typeof_unqual"
            | "NULL"
            | "EOF"
            | "NAN"
            | "INFINITY"
            | "errno"
            | "stdin"
            | "stdout"
            | "stderr"
            | "FILE"
            | "size_t"
            | "ptrdiff_t"
            | "intptr_t"
            | "uintptr_t"
            | "int8_t"
            | "int16_t"
            | "int32_t"
            | "int64_t"
            | "uint8_t"
            | "uint16_t"
            | "uint32_t"
            | "uint64_t"
            | "HANDLE"
            | "DWORD"
            | "BOOL"
            | "TRUE"
            | "FALSE"
            | "WINAPI"
            | "argc"
            | "argv"
            | "out"
            | "skadi_user_main"
            | "app_main"
    ) || name.starts_with('_')
        || name.starts_with("sk_")
        || name.starts_with("Sk")
        || name.starts_with("INT")
        || name.starts_with("UINT")
        || name.starts_with("SIG")
        || name.starts_with("pthread_");
    if !reserved {
        return name.to_string();
    }
    let mut result = "sk_user_id_".to_string();
    for byte in name.bytes() {
        use std::fmt::Write;
        write!(result, "{byte:02x}").unwrap();
    }
    result
}

fn path(value: &mut String) {
    *value = value
        .split('.')
        .map(identifier)
        .collect::<Vec<_>>()
        .join(".");
}

fn ty(value: &mut Option<String>) {
    if let Some(value) = value {
        type_name(value);
    }
}

fn type_name(value: &mut String) {
    // Type wrappers and builtin names are syntax, not user identifiers.
    *value = value
        .split_inclusive([' ', '(', ')', ','])
        .map(|part| {
            let name = part.trim_end_matches([' ', '(', ')', ',']);
            let suffix = &part[name.len()..];
            let builtin = matches!(
                name,
                "Int"
                    | "Float"
                    | "Bool"
                    | "Char"
                    | "Text"
                    | "Path"
                    | "bool"
                    | "char"
                    | "i8"
                    | "i16"
                    | "i32"
                    | "i64"
                    | "u8"
                    | "u16"
                    | "u32"
                    | "u64"
                    | "f32"
                    | "f64"
                    | "List"
                    | "Buffer"
                    | "Task"
                    | "Channel"
                    | "Memory"
                    | "File"
                    | "Image"
                    | "ImageFilter"
                    | "Canvas"
                    | "Window"
                    | "Color"
                    | "Rect"
                    | "Input"
                    | "MouseInput"
                    | "Key"
                    | "KeyState"
                    | "MouseButton"
                    | "Interrupt"
                    | "Time"
                    | "Duration"
                    | "ByteSize"
                    | "Angle"
                    | "Vec2"
                    | "Vec3"
                    | "Vec4"
            );
            format!(
                "{}{suffix}",
                if builtin {
                    name.to_string()
                } else {
                    name.split('.')
                        .map(identifier)
                        .collect::<Vec<_>>()
                        .join(".")
                }
            )
        })
        .collect();
}

fn call(name: &mut String, args: &mut [Expression]) {
    // Bare callees have their own function namespace, including external ABI names.
    if name.contains('.') {
        path(name);
    }
    for arg in args {
        expression(arg);
    }
}

fn expression(expr: &mut Expression) {
    match expr {
        Expression::VariableReference(name)
        | Expression::EditBorrow(name)
        | Expression::ViewBorrow(name)
        | Expression::Move(name) => path(name),
        Expression::MemberAccess { base, field } => {
            path(base);
            path(field);
        }
        Expression::Call { name, args }
        | Expression::RunTask {
            call_name: name,
            args,
        } => call(name, args),
        Expression::WaitTask { task_name, timeout } => {
            *task_name = identifier(task_name);
            if let Some(timeout) = timeout {
                expression(timeout);
            }
        }
        Expression::ListLiteral(items) => {
            for item in items {
                expression(item);
            }
        }
        Expression::Index { base, index } => {
            expression(base);
            expression(index);
        }
        Expression::BinaryOp { left, right, .. } => {
            expression(left);
            if let Some(right) = right {
                expression(right);
            }
        }
        Expression::StructConstruction { fields } => {
            *fields = std::mem::take(fields)
                .into_iter()
                .map(|(name, mut value)| {
                    expression(&mut value);
                    (identifier(&name), value)
                })
                .collect();
        }
        Expression::LiteralInt(_)
        | Expression::LiteralFloat(_)
        | Expression::LiteralBool(_)
        | Expression::LiteralChar(_)
        | Expression::LiteralString(_)
        | Expression::LiteralDuration { .. }
        | Expression::LiteralByteSize { .. }
        | Expression::LiteralAngle { .. }
        | Expression::Stopping
        | Expression::TimedOut => {}
        Expression::FieldAccess { base, .. } => expression(base),
    }
}

fn block(body: &mut BlockStatement) {
    statements(&mut body.statements);
}
fn optional_block(body: &mut Option<Box<BlockStatement>>) {
    if let Some(body) = body {
        block(body);
    }
}

fn statements(stmts: &mut [Statement]) {
    for stmt in stmts {
        match stmt {
            Statement::VarDecl {
                name,
                value,
                declared_type,
                on_error,
                ..
            } => {
                *name = identifier(name);
                expression(value);
                ty(declared_type);
                optional_block(on_error);
            }
            Statement::MemoryDecl {
                name,
                size,
                on_error,
                ..
            } => {
                *name = identifier(name);
                expression(size);
                optional_block(on_error);
            }
            Statement::Assignment { target, value, .. } => {
                *target = identifier(target);
                expression(value);
            }
            Statement::IndexAssignment {
                target,
                prefix_indices,
                index,
                value,
                ..
            } => {
                path(target);
                for prefix in prefix_indices {
                    expression(prefix);
                }
                expression(index);
                expression(value);
            }
            Statement::IncDec { target, .. }
            | Statement::StopTask {
                task_name: target, ..
            }
            | Statement::MemoryClear {
                memory_name: target,
                ..
            } => path(target),
            Statement::FieldAssignment {
                object,
                field,
                value,
                ..
            } => {
                path(object);
                path(field);
                expression(value);
            }
            Statement::FunctionDef {
                params,
                body,
                returns,
                ..
            } => {
                for param in params {
                    param.name = identifier(&param.name);
                    ty(&mut param.param_type);
                }
                ty(returns);
                block(body);
            }
            Statement::IfStatement {
                condition,
                then_block,
                else_block,
                ..
            } => {
                expression(condition);
                block(then_block);
                optional_block(else_block);
            }
            Statement::WhileLoop {
                condition, body, ..
            } => {
                expression(condition);
                block(body);
            }
            Statement::LoopStatement { body, .. } => block(body),
            Statement::ForLoop {
                initialization,
                condition,
                update,
                body,
                ..
            } => {
                for expr in [initialization, condition, update].into_iter().flatten() {
                    expression(expr);
                }
                block(body);
            }
            Statement::WhenBlock {
                when_expression,
                cases,
                else_block,
                ..
            } => {
                expression(when_expression);
                for (values, body) in cases {
                    for value in values {
                        expression(value);
                    }
                    block(body);
                }
                optional_block(else_block);
            }
            Statement::StructDecl {
                name,
                fields,
                methods,
                ..
            } => {
                *name = identifier(name);
                for field in fields {
                    field.name = identifier(&field.name);
                    type_name(&mut field.field_type);
                }
                for method in methods {
                    method.name = identifier(&method.name);
                    ty(&mut method.returns);
                    for param in &mut method.params {
                        param.name = identifier(&param.name);
                        ty(&mut param.param_type);
                    }
                    block(&mut method.body);
                }
            }
            Statement::LabelDecl { name, variants, .. } => {
                *name = identifier(name);
                for variant in variants {
                    variant.name = identifier(&variant.name);
                }
            }
            Statement::TagDecl { name, variants, .. } => {
                *name = identifier(name);
                for variant in variants {
                    *variant = identifier(variant);
                }
            }
            Statement::OnBlock { target, body, .. } => {
                if let Some(target) = target {
                    path(target);
                }
                block(body);
            }
            Statement::DangerAssignOnError {
                target,
                call_name,
                args,
                on_error,
                ..
            } => {
                path(target);
                call(call_name, args);
                block(on_error);
            }
            Statement::DangerCallOnError {
                call_name,
                args,
                on_error,
                ..
            } => {
                call(call_name, args);
                block(on_error);
            }
            Statement::ListPush {
                list_name, value, ..
            } => {
                path(list_name);
                expression(value);
            }
            Statement::ListPopOnError {
                target,
                list_name,
                on_error,
                ..
            } => {
                path(target);
                path(list_name);
                block(on_error);
            }
            Statement::PlaceIn {
                memory_name,
                body,
                on_error,
                ..
            } => {
                *memory_name = identifier(memory_name);
                block(body);
                optional_block(on_error);
            }
            Statement::ReturnError { code, .. } => path(code),
            Statement::ReturnStatement { value, .. } => {
                if let Some(value) = value {
                    expression(value);
                }
            }
            Statement::ExpressionStatement { expr, .. } => expression(expr),
            Statement::BlockStatement {
                statements: body, ..
            }
            | Statement::OnErrorBlock {
                statements: body, ..
            } => statements(body),
            Statement::BreakStatement { .. }
            | Statement::ContinueStatement { .. }
            | Statement::PassStatement { .. } => {}
        }
    }
}

pub(super) fn lower(program: &Program) -> Program {
    let mut program = program.clone();
    statements(&mut program.statements);
    program
}

pub(super) fn display_name(name: &str) -> String {
    let Some(hex) = name.strip_prefix("sk_user_id_") else {
        return name.to_string();
    };
    let bytes: Option<Vec<_>> = hex
        .as_bytes()
        .chunks(2)
        .map(|chunk| {
            std::str::from_utf8(chunk)
                .ok()
                .and_then(|part| u8::from_str_radix(part, 16).ok())
        })
        .collect();
    bytes
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .unwrap_or_else(|| name.to_string())
}
