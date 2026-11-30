use crate::ast_nodes::{
    BlockStatement, BorrowMode, Expression, ForLoopStyle, FunctionParam, Program, Statement,
    StructMethod,
};
use crate::common_types::TokenKind;
use crate::lexer::lex;
use crate::parser::parse_program;
use std::cell::Cell;

const INDENT: &str = "    ";
/// Literals longer than this many columns are written one item per line.
const MAX_LITERAL_WIDTH: usize = 120;

pub fn format_source(source: &str) -> Result<String, String> {
    let tokens = lex(source).map_err(|err| err.to_string())?;
    let mut parts = Vec::new();
    let mut start = 0;
    let mut cursor = 0;
    let mut depth = 0;
    while cursor < tokens.len() {
        let token = &tokens[cursor];
        let line_start = cursor == 0 || tokens[cursor - 1].kind() == TokenKind::NewLine;
        if depth == 0
            && line_start
            && token.lexeme == "import"
            && tokens
                .get(cursor + 1)
                .is_some_and(|token| token.kind() == TokenKind::TypeString)
        {
            let end = tokens[cursor..]
                .iter()
                .position(|token| token.kind() == TokenKind::NewLine)
                .map_or(tokens.len(), |offset| cursor + offset);
            let directive = &tokens[cursor..end];
            let valid = directive.len() == 2
                || directive.len() == 4
                    && directive[2].lexeme == "as"
                    && directive[3].kind() == TokenKind::Identifier;
            if !valid || directive[1].lexeme.contains('\n') {
                return Err(format!(
                    "Parse error at line {}, col {}: [SC-PARSE-003] expected import \"path\" with optional 'as alias'.",
                    token.line, token.col
                ));
            }
            if start < cursor {
                let formatted = format_program(&parse_program(&tokens[start..cursor])?)?;
                if !formatted.trim().is_empty() {
                    parts.push(formatted.trim_end().to_string());
                }
            }
            let mut import = format!("import {}", directive[1].lexeme);
            if directive.len() == 4 {
                import.push_str(&format!(" as {}", directive[3].lexeme));
            }
            parts.push(import);
            cursor = end;
            start = end;
            continue;
        }
        if token.kind() == TokenKind::OpPunctuation {
            if token.lexeme == "{" {
                depth += 1;
            } else if token.lexeme == "}" {
                depth -= 1;
            }
        }
        cursor += 1;
    }
    let formatted = format_program(&parse_program(&tokens[start..])?)?;
    if !formatted.trim().is_empty() {
        parts.push(formatted.trim_end().to_string());
    }
    Ok(format!("{}\n", parts.join("\n\n")))
}

pub fn format_program(program: &Program) -> Result<String, String> {
    let mut formatter = Formatter::new();
    formatter.render_program(program)?;
    Ok(format!("{}\n", formatter.out.trim_end()))
}

struct Formatter {
    out: String,
    /// Indentation of the statement currently being rendered, used by literals.
    indent: Cell<usize>,
}

impl Formatter {
    fn new() -> Self {
        Self {
            out: String::new(),
            indent: Cell::new(0),
        }
    }

    fn render_program(&mut self, program: &Program) -> Result<(), String> {
        self.render_statements(&program.statements, 0, true)
    }

    fn render_statements(
        &mut self,
        statements: &[Statement],
        indent: usize,
        top_level: bool,
    ) -> Result<(), String> {
        for (index, statement) in statements.iter().enumerate() {
            self.render_statement(statement, indent)?;
            if index + 1 < statements.len() {
                if top_level {
                    self.out.push_str("\n\n");
                } else {
                    self.out.push('\n');
                }
            }
        }
        Ok(())
    }

    fn render_statement(&mut self, statement: &Statement, indent: usize) -> Result<(), String> {
        self.indent.set(indent);
        match statement {
            Statement::VarDecl {
                name,
                value,
                is_constant,
                declared_type,
                on_error,
                ..
            } => {
                self.write_indent(indent);
                let owning_resource = declared_type.as_deref().is_some_and(|declared_type| {
                    declared_type == "Task"
                        || declared_type.starts_with("Task(")
                        || declared_type.starts_with("Channel(")
                        || matches!(declared_type, "Canvas" | "Window" | "Interrupt")
                });
                if *is_constant {
                    self.out.push_str("constant ");
                } else if !owning_resource {
                    self.out.push_str("new ");
                }
                if let Some(declared_type) = declared_type {
                    self.out.push_str(declared_type);
                    self.out.push(' ');
                }
                self.out.push_str(name);
                self.out.push_str(" = ");
                self.out.push_str(&self.render_expression(value, 0));
                if let Some(on_error) = on_error {
                    self.out.push_str(" on error ");
                    self.render_block(on_error, indent)?;
                }
            }
            Statement::MemoryDecl {
                name,
                size,
                kind,
                allow_grow,
                on_error,
                ..
            } => {
                self.write_indent(indent);
                self.out.push_str("Memory ");
                self.out.push_str(name);
                self.out.push_str(" = ");
                self.out.push_str(match kind {
                    crate::ast_nodes::MemoryKind::Dynamic => "memory(",
                    crate::ast_nodes::MemoryKind::Child => "memory.child(",
                    crate::ast_nodes::MemoryKind::Static => "memory.static(",
                });
                self.out.push_str(&self.render_expression(size, 0));
                if *allow_grow {
                    self.out.push_str(", allow grow");
                }
                self.out.push(')');
                if let Some(on_error) = on_error {
                    self.out.push_str(" on error ");
                    self.render_block(on_error, indent)?;
                }
            }
            Statement::Assignment { target, value, .. } => {
                self.write_indent(indent);
                self.out.push_str(target);
                self.out.push_str(" = ");
                self.out.push_str(&self.render_expression(value, 0));
            }
            Statement::IndexAssignment {
                target,
                prefix_indices,
                index,
                value,
                ..
            } => {
                self.write_indent(indent);
                self.out.push_str(target);
                for prefix in prefix_indices {
                    self.out.push('[');
                    self.out.push_str(&self.render_expression(prefix, 0));
                    self.out.push(']');
                }
                self.out.push('[');
                self.out.push_str(&self.render_expression(index, 0));
                self.out.push_str("] = ");
                self.out.push_str(&self.render_expression(value, 0));
            }
            Statement::IncDec {
                target,
                is_increment,
                ..
            } => {
                self.write_indent(indent);
                self.out.push_str(target);
                self.out.push_str(if *is_increment { "++" } else { "--" });
            }
            Statement::FieldAssignment {
                object,
                field,
                value,
                ..
            } => {
                self.write_indent(indent);
                self.out.push_str(object);
                self.out.push('.');
                self.out.push_str(field);
                self.out.push_str(" = ");
                self.out.push_str(&self.render_expression(value, 0));
            }
            Statement::FunctionDef {
                name,
                params,
                body,
                returns,
                is_danger,
                is_external,
                ..
            } => {
                self.write_indent(indent);
                if *is_external {
                    self.out.push_str("external ");
                }
                if *is_danger {
                    self.out.push_str("danger ");
                }
                self.out.push_str("fn ");
                self.out.push_str(name);
                self.out.push('(');
                self.out.push_str(&self.render_params(params));
                self.out.push(')');
                if let Some(returns) = returns {
                    self.out.push_str(" returns ");
                    self.out.push_str(returns);
                }
                if *is_external {
                    return Ok(());
                }
                self.out.push(' ');
                self.render_block(body, indent)?;
            }
            Statement::IfStatement {
                condition,
                then_block,
                else_block,
                ..
            } => {
                self.write_indent(indent);
                self.out.push_str("if ");
                self.out.push_str(&self.render_expression(condition, 0));
                self.out.push(' ');
                self.render_block(then_block, indent)?;
                if let Some(else_block) = else_block {
                    if else_block.statements.len() == 1
                        && matches!(else_block.statements[0], Statement::IfStatement { .. })
                    {
                        self.out.push_str(" else ");
                        if let Statement::IfStatement { .. } = &else_block.statements[0] {
                            self.render_statement(&else_block.statements[0], 0)?;
                        }
                    } else {
                        self.out.push_str(" else ");
                        self.render_block(else_block, indent)?;
                    }
                }
            }
            Statement::ForLoop {
                initialization,
                condition,
                legacy_parts,
                style,
                body,
                ..
            } => {
                self.write_indent(indent);
                match style {
                    ForLoopStyle::ForIn => {
                        let Some(loop_var) = initialization else {
                            return Err("format expected for-in loop variable.".to_string());
                        };
                        let Some(collection) = condition else {
                            return Err("format expected for-in collection.".to_string());
                        };
                        self.out.push_str("for ");
                        self.out.push_str(&self.render_expression(loop_var, 0));
                        self.out.push_str(" in ");
                        self.out.push_str(&self.render_expression(collection, 0));
                    }
                    ForLoopStyle::IterateAs => {
                        let Some(loop_var) = initialization else {
                            return Err("format expected iterate variable.".to_string());
                        };
                        let Some(collection) = condition else {
                            return Err("format expected iterate collection.".to_string());
                        };
                        self.out.push_str("iterate ");
                        self.out.push_str(&self.render_expression(collection, 0));
                        self.out.push_str(" as ");
                        self.out.push_str(&self.render_expression(loop_var, 0));
                    }
                    ForLoopStyle::LegacyCStyle => {
                        let Some(parts) = legacy_parts else {
                            return Err("format expected legacy for-loop clauses.".to_string());
                        };
                        self.out.push_str("for (");
                        self.out.push_str(parts.initialization.trim());
                        self.out.push_str("; ");
                        self.out.push_str(parts.condition.trim());
                        self.out.push_str("; ");
                        self.out.push_str(parts.update.trim());
                        self.out.push(')');
                    }
                }
                self.out.push(' ');
                self.render_block(body, indent)?;
            }
            Statement::WhenBlock {
                when_expression,
                cases,
                else_block,
                ..
            } => {
                self.write_indent(indent);
                self.out.push_str("when ");
                self.out
                    .push_str(&self.render_expression(when_expression, 0));
                self.out.push_str(" {\n");
                for (case_index, (expressions, block)) in cases.iter().enumerate() {
                    self.write_indent(indent + 1);
                    self.out.push_str("is ");
                    let rendered = expressions
                        .iter()
                        .map(|expr| self.render_expression(expr, 0))
                        .collect::<Vec<_>>()
                        .join(", ");
                    self.out.push_str(&rendered);
                    self.out.push(' ');
                    self.render_block(block, indent + 1)?;
                    self.out.push('\n');
                    if case_index + 1 < cases.len() || else_block.is_some() {
                        self.out.push('\n');
                    }
                }
                if let Some(else_block) = else_block {
                    self.write_indent(indent + 1);
                    self.out.push_str("else ");
                    self.render_block(else_block, indent + 1)?;
                    self.out.push('\n');
                }
                self.write_indent(indent);
                self.out.push('}');
            }
            Statement::WhileLoop {
                condition, body, ..
            } => {
                self.write_indent(indent);
                self.out.push_str("while ");
                self.out.push_str(&self.render_expression(condition, 0));
                self.out.push(' ');
                self.render_block(body, indent)?;
            }
            Statement::LoopStatement { body, .. } => {
                self.write_indent(indent);
                self.out.push_str("loop ");
                self.render_block(body, indent)?;
            }
            Statement::BreakStatement { .. } => {
                self.write_indent(indent);
                self.out.push_str("break");
            }
            Statement::ContinueStatement { .. } => {
                self.write_indent(indent);
                self.out.push_str("continue");
            }
            Statement::PassStatement { .. } => {
                self.write_indent(indent);
                self.out.push_str("pass");
            }
            Statement::LabelDecl { name, variants, .. } => {
                self.write_indent(indent);
                self.out.push_str("label ");
                self.out.push_str(name);
                self.out.push_str(" {\n");
                for (index, variant) in variants.iter().enumerate() {
                    self.write_indent(indent + 1);
                    self.out.push_str(&variant.name);
                    self.out.push_str(" = ");
                    self.out.push_str(&variant.discriminant.to_string());
                    if index + 1 < variants.len() {
                        self.out.push('\n');
                    }
                }
                self.out.push('\n');
                self.write_indent(indent);
                self.out.push('}');
            }
            Statement::TagDecl { name, variants, .. } => {
                self.write_indent(indent);
                self.out.push_str("tag ");
                self.out.push_str(name);
                self.out.push_str(" {\n");
                for (index, variant) in variants.iter().enumerate() {
                    self.write_indent(indent + 1);
                    self.out.push_str(variant);
                    if index + 1 < variants.len() {
                        self.out.push('\n');
                    }
                }
                self.out.push('\n');
                self.write_indent(indent);
                self.out.push('}');
            }
            Statement::StructDecl {
                name,
                fields,
                methods,
                is_external,
                is_resource,
                ..
            } => {
                self.write_indent(indent);
                if *is_external {
                    self.out.push_str("external ");
                }
                if *is_resource {
                    self.out.push_str("resource ");
                    self.out.push_str(name);
                    return Ok(());
                }
                self.out.push_str("struct ");
                self.out.push_str(name);
                self.out.push_str(" {\n");
                for field in fields {
                    self.write_indent(indent + 1);
                    self.out.push_str(&field.field_type);
                    self.out.push(' ');
                    self.out.push_str(&field.name);
                    self.out.push('\n');
                }
                if !fields.is_empty() && !methods.is_empty() {
                    self.out.push('\n');
                }
                for (index, method) in methods.iter().enumerate() {
                    self.render_struct_method(method, indent + 1)?;
                    if index + 1 < methods.len() {
                        self.out.push_str("\n\n");
                    } else {
                        self.out.push('\n');
                    }
                }
                self.write_indent(indent);
                self.out.push('}');
            }
            Statement::OnBlock {
                trigger,
                target,
                body,
                ..
            } => {
                self.write_indent(indent);
                self.out.push_str("on ");
                self.out.push_str(trigger);
                if let Some(target) = target
                    && !target.trim().is_empty()
                {
                    self.out.push(' ');
                    self.out.push_str(target.trim());
                }
                self.out.push(' ');
                self.render_block(body, indent)?;
            }
            Statement::DangerAssignOnError {
                target,
                call_name,
                args,
                on_error,
                ..
            } => {
                self.write_indent(indent);
                self.out.push_str(target);
                self.out.push_str(" = ");
                if call_name == "__task_wait_for"
                    && let [Expression::VariableReference(task_name), timeout] = args.as_slice()
                {
                    self.out.push_str("wait ");
                    self.out.push_str(task_name);
                    self.out.push_str(" for ");
                    self.out.push_str(&self.render_expression(timeout, 0));
                } else {
                    self.out.push_str(call_name);
                    self.out.push('(');
                    self.out.push_str(&self.render_arg_list(args));
                    self.out.push(')');
                }
                self.out.push_str(" on error ");
                self.render_block(on_error, indent)?;
            }
            Statement::DangerCallOnError {
                call_name,
                args,
                on_error,
                ..
            } => {
                self.write_indent(indent);
                if call_name == "__task_wait_for"
                    && let [Expression::VariableReference(task_name), timeout] = args.as_slice()
                {
                    self.out.push_str("wait ");
                    self.out.push_str(task_name);
                    self.out.push_str(" for ");
                    self.out.push_str(&self.render_expression(timeout, 0));
                } else {
                    self.out.push_str(call_name);
                    self.out.push('(');
                    self.out.push_str(&self.render_arg_list(args));
                    self.out.push(')');
                }
                self.out.push_str(" on error ");
                self.render_block(on_error, indent)?;
            }
            Statement::ListPush {
                list_name, value, ..
            } => {
                self.write_indent(indent);
                self.out.push_str(list_name);
                self.out.push_str(".push(");
                self.out.push_str(&self.render_expression(value, 0));
                self.out.push(')');
            }
            Statement::ListPopOnError {
                target,
                list_name,
                on_error,
                ..
            } => {
                self.write_indent(indent);
                self.out.push_str(target);
                self.out.push_str(" = ");
                self.out.push_str(list_name);
                self.out.push_str(".pop() on error ");
                self.render_block(on_error, indent)?;
            }
            Statement::PlaceIn {
                memory_name,
                on_error,
                body,
                ..
            } => {
                self.write_indent(indent);
                self.out.push_str("place in ");
                self.out.push_str(memory_name);
                self.out.push(' ');
                self.render_block(body, indent)?;
                if let Some(on_error) = on_error {
                    self.out.push_str(" on error ");
                    self.render_block(on_error, indent)?;
                }
            }
            Statement::MemoryClear { memory_name, .. } => {
                self.write_indent(indent);
                self.out.push_str(memory_name);
                self.out.push_str(".reset()");
            }
            Statement::StopTask { task_name, .. } => {
                self.write_indent(indent);
                self.out.push_str("stop ");
                self.out.push_str(task_name);
            }
            Statement::ReturnError { code, .. } => {
                self.write_indent(indent);
                self.out.push_str("return error ");
                self.out.push_str(code);
            }
            Statement::ReturnStatement { value, .. } => {
                self.write_indent(indent);
                self.out.push_str("return");
                if let Some(value) = value {
                    self.out.push(' ');
                    self.out.push_str(&self.render_expression(value, 0));
                }
            }
            Statement::ExpressionStatement { expr, .. } => {
                self.write_indent(indent);
                self.out.push_str(&self.render_expression(expr, 0));
            }
            Statement::BlockStatement { statements, .. } => {
                self.write_indent(indent);
                self.out.push_str("{\n");
                self.render_statements(statements, indent + 1, false)?;
                self.out.push('\n');
                self.write_indent(indent);
                self.out.push('}');
            }
            Statement::OnErrorBlock { statements, .. } => {
                self.write_indent(indent);
                self.out.push_str("on error {\n");
                self.render_statements(statements, indent + 1, false)?;
                self.out.push('\n');
                self.write_indent(indent);
                self.out.push('}');
            }
        }
        Ok(())
    }

    fn render_struct_method(&mut self, method: &StructMethod, indent: usize) -> Result<(), String> {
        self.write_indent(indent);
        if method.is_danger {
            self.out.push_str("danger ");
        }
        self.out.push_str("fn ");
        self.out.push_str(&method.name);
        self.out.push('(');
        self.out.push_str(&self.render_params(&method.params));
        self.out.push(')');
        if let Some(returns) = &method.returns {
            self.out.push(' ');
            self.out.push_str(returns);
        }
        self.out.push(' ');
        self.render_block(&method.body, indent)?;
        Ok(())
    }

    fn render_block(&mut self, block: &BlockStatement, indent: usize) -> Result<(), String> {
        let saved_indent = self.indent.get();
        if let Some(name) = &block.error_binding {
            self.out.push_str(name);
            self.out.push(' ');
        }
        self.out.push_str("{\n");
        self.render_statements(&block.statements, indent + 1, false)?;
        self.out.push('\n');
        self.write_indent(indent);
        self.out.push('}');
        self.indent.set(saved_indent);
        Ok(())
    }

    fn render_params(&self, params: &[FunctionParam]) -> String {
        params
            .iter()
            .map(|param| {
                let prefix = match param.borrow {
                    BorrowMode::Value => "",
                    BorrowMode::EditMutable => "edit ",
                    BorrowMode::View => "view ",
                    BorrowMode::Move => "move ",
                };
                if let Some(param_type) = &param.param_type {
                    format!("{prefix}{param_type} {}", param.name)
                } else {
                    param.name.clone()
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn render_arg_list(&self, args: &[Expression]) -> String {
        args.iter()
            .map(|arg| self.render_expression(arg, 0))
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn render_expression(&self, expr: &Expression, parent_precedence: u8) -> String {
        match expr {
            Expression::LiteralInt(value) => value.to_string(),
            Expression::LiteralFloat(value) => self.render_float(*value),
            Expression::LiteralBool(value) => value.to_string(),
            Expression::LiteralChar(value) => match value {
                '\n' => "'\\n'".to_string(),
                '\r' => "'\\r'".to_string(),
                '\t' => "'\\t'".to_string(),
                '\0' => "'\\0'".to_string(),
                '\\' => "'\\\\'".to_string(),
                '\'' => "'\\''".to_string(),
                value => format!("'{value}'"),
            },
            Expression::LiteralString(value) => value.clone(),
            Expression::LiteralDuration {
                magnitude, unit, ..
            } => format!("{magnitude}{unit}"),
            Expression::LiteralByteSize {
                magnitude, unit, ..
            } => format!("{magnitude}{unit}"),
            Expression::LiteralAngle {
                magnitude, unit, ..
            } => format!("{magnitude}{unit}"),
            Expression::ListLiteral(items) => {
                if items.is_empty() {
                    return "[]".to_string();
                }
                let single = format!(
                    "[{}]",
                    items
                        .iter()
                        .map(|item| self.render_expression(item, 0))
                        .collect::<Vec<_>>()
                        .join(", ")
                );
                if self.indent.get() * INDENT.len() + single.chars().count()
                    <= MAX_LITERAL_WIDTH
                {
                    return single;
                }
                let outer = self.indent.get();
                self.indent.set(outer + 1);
                let rendered = items
                    .iter()
                    .map(|item| self.render_expression(item, 0))
                    .collect::<Vec<_>>();
                self.indent.set(outer);
                let item_pad = INDENT.repeat(outer + 1);
                let close_pad = INDENT.repeat(outer);
                let mut body = String::new();
                for (index, item) in rendered.iter().enumerate() {
                    if index > 0 {
                        body.push('\n');
                    }
                    body.push_str(&item_pad);
                    body.push_str(item);
                    if index + 1 < rendered.len() {
                        body.push(',');
                    }
                }
                format!("[\n{body}\n{close_pad}]")
            }
            Expression::Index { base, index } => {
                let base_text = self.render_expression(base, 10);
                format!("{}[{}]", base_text, self.render_expression(index, 0))
            }
            Expression::VariableReference(name) => name.clone(),
            Expression::EditBorrow(name) => format!("edit {name}"),
            Expression::ViewBorrow(name) => format!("view {name}"),
            Expression::Move(name) => format!("move {name}"),
            Expression::MemberAccess { base, field } => format!("{base}.{field}"),
            Expression::FieldAccess { base, field } => {
                format!("{}.{field}", self.render_expression(base, 10))
            }
            Expression::Call { name, args } => {
                format!("{name}({})", self.render_arg_list(args))
            }
            Expression::RunTask { call_name, args } => {
                format!("run {call_name}({})", self.render_arg_list(args))
            }
            Expression::WaitTask { task_name, timeout } => timeout.as_deref().map_or_else(
                || format!("wait {task_name}"),
                |timeout| {
                    format!(
                        "wait {task_name} for {}",
                        self.render_expression(timeout, 0)
                    )
                },
            ),
            Expression::Stopping => "stopping".to_string(),
            Expression::TimedOut => "timed_out".to_string(),
            Expression::BinaryOp { op, left, right, .. } if op == "neg" => {
                let value = right
                    .as_ref()
                    .map(|expr| self.render_expression(expr, 9))
                    .unwrap_or_else(|| self.render_expression(left, 9));
                self.wrap_if_needed(format!("-{value}"), 9, parent_precedence)
            }
            Expression::BinaryOp { op, left, right, .. } if op == "not" => {
                let value = right
                    .as_ref()
                    .map(|expr| self.render_expression(expr, 9))
                    .unwrap_or_else(|| self.render_expression(left, 9));
                self.wrap_if_needed(format!("not {value}"), 9, parent_precedence)
            }
            Expression::BinaryOp { op, left, right, .. } => {
                let precedence = self.infix_precedence(op);
                let left_text = self.render_expression(left, precedence);
                let right_text = right
                    .as_ref()
                    .map(|expr| self.render_expression(expr, precedence + 1))
                    .unwrap_or_default();
                self.wrap_if_needed(
                    format!("{left_text} {op} {right_text}"),
                    precedence,
                    parent_precedence,
                )
            }
            Expression::StructConstruction { fields } => {
                let mut entries = fields.iter().collect::<Vec<_>>();
                entries.sort_by(|a, b| a.0.cmp(b.0));
                let single = format!(
                    "{{{}}}",
                    entries
                        .iter()
                        .map(|(name, value)| {
                            format!("{name} = {}", self.render_expression(value, 0))
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                );
                if self.indent.get() * INDENT.len() + single.chars().count()
                    <= MAX_LITERAL_WIDTH
                {
                    return single;
                }
                let outer = self.indent.get();
                self.indent.set(outer + 1);
                let rendered = entries
                    .iter()
                    .map(|(name, value)| {
                        format!("{name} = {}", self.render_expression(value, 0))
                    })
                    .collect::<Vec<_>>();
                self.indent.set(outer);
                let item_pad = INDENT.repeat(outer + 1);
                let close_pad = INDENT.repeat(outer);
                let mut body = String::new();
                for (index, entry) in rendered.iter().enumerate() {
                    if index > 0 {
                        body.push('\n');
                    }
                    body.push_str(&item_pad);
                    body.push_str(entry);
                    if index + 1 < rendered.len() {
                        body.push(',');
                    }
                }
                format!("{{\n{body}\n{close_pad}}}")
            }
        }
    }

    fn render_float(&self, value: f64) -> String {
        let mut text = value.to_string();
        if !text.contains('.') && !text.contains('e') && !text.contains('E') {
            text.push_str(".0");
        }
        text
    }

    fn infix_precedence(&self, op: &str) -> u8 {
        match op {
            "or" | "xor" | "||" => 1,
            "and" | "&&" => 2,
            "==" | "!=" | "<" | ">" | "<=" | ">=" => 3,
            "+" | "-" => 4,
            "*" | "/" | "%" | "div" | "mod" => 6,
            "^" => 8,
            _ => 0,
        }
    }

    fn wrap_if_needed(&self, rendered: String, precedence: u8, parent_precedence: u8) -> String {
        if precedence < parent_precedence {
            format!("({rendered})")
        } else {
            rendered
        }
    }

    fn write_indent(&mut self, indent: usize) {
        for _ in 0..indent {
            self.out.push_str(INDENT);
        }
    }
}
