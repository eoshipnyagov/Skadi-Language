//! Staged Text expression/ABI lowering. The CLI still uses the established backend.
use std::collections::HashMap;

use super::{CTarget, CodegenOptions};
use crate::ast_nodes::{BorrowMode, Expression, FunctionParam, MemoryKind, Program, Statement};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Type {
    Text,
    Int,
    Bool,
    Memory,
    Unit,
}

impl Type {
    fn parameter(name: Option<&str>) -> Result<Self, String> {
        Self::parse(Some(name.unwrap_or("Int")))
    }
    fn parse(name: Option<&str>) -> Result<Self, String> {
        match name {
            Some("Text") => Ok(Self::Text),
            Some("Int") => Ok(Self::Int),
            Some("Bool" | "bool") => Ok(Self::Bool),
            Some("Memory") => Ok(Self::Memory),
            None => Ok(Self::Unit),
            Some(name) => Err(format!("type '{name}'")),
        }
    }
    fn c(self) -> &'static str {
        match self {
            Self::Text => "SkUnicodeTextBinding",
            Self::Int => "SkInt",
            Self::Bool => "bool",
            Self::Memory => "SkMemoryRegion *",
            Self::Unit => "void",
        }
    }
}

#[derive(Clone)]
struct Variable {
    ty: Type,
    code: String,
    external: bool,
}
#[derive(Clone)]
struct Function {
    code: String,
    params: Vec<FunctionParam>,
    result: Type,
}
struct Value {
    ty: Type,
    code: String,
    owned: bool,
    literal: bool,
}

struct Lowerer {
    output: String,
    literals: String,
    next: usize,
    functions: HashMap<String, Function>,
    scopes: Vec<HashMap<String, Variable>>,
    cleanup: Vec<Vec<String>>,
    temps: Vec<String>,
    frame: Option<String>,
    result: Type,
    main: bool,
    line: u32,
    col: u32,
    text_limit: usize,
}

impl Lowerer {
    fn id(&mut self) -> String {
        let n = self.next;
        self.next += 1;
        format!("__sku_{n}")
    }
    fn write(&mut self, code: impl AsRef<str>) {
        self.output.push_str(code.as_ref());
        self.output.push('\n');
    }
    fn error(&self, form: impl AsRef<str>) -> String {
        format!(
            "Codegen error at line {}, col {}: [SC-CG-301] Unicode carrier slice does not support {}.",
            self.line,
            self.col,
            form.as_ref()
        )
    }
    fn variable(&self, name: &str) -> Result<Variable, String> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name))
            .cloned()
            .ok_or_else(|| self.error(format!("binding '{name}' outside its local scope")))
    }
    fn bind(&mut self, name: &str, variable: Variable) {
        self.scopes
            .last_mut()
            .unwrap()
            .insert(name.to_string(), variable);
    }
    fn cleanup_all(&mut self) {
        for action in self.temps.iter().rev().cloned().collect::<Vec<_>>() {
            self.write(action);
        }
        if let Some(frame) = self.frame.clone() {
            self.write(format!("sk_temp_end(&{frame});"));
        }
        for action in self
            .cleanup
            .iter()
            .rev()
            .flat_map(|scope| scope.iter().rev())
            .cloned()
            .collect::<Vec<_>>()
        {
            self.write(action);
        }
    }
    fn require(&mut self, operation: String) {
        self.write(format!("if (!({operation})) {{"));
        self.cleanup_all();
        self.write(if self.main {
            "sk_mem_panic(\"Unicode carrier operation failed\");\n}"
        } else {
            "return false;\n}"
        });
    }
    fn temporary(&mut self) -> String {
        let name = self.id();
        self.write(format!(
            "SkUnicodeTextBinding {name} = sk_unicode_binding_empty(sk_mem_current());"
        ));
        self.temps
            .push(format!("sk_unicode_binding_drop(&{name});"));
        name
    }
    fn argument(&mut self, value: &Value) -> String {
        let name = self.id();
        self.write(format!("SkUnicodeTextArgument {name} = sk_unicode_argument_guard(sk_unicode_argument(({}).value));", value.code));
        name
    }
    fn scalar(&mut self, ty: Type, code: String) -> Value {
        let name = self.id();
        self.write(format!("{} {name} = {code};", ty.c()));
        Value {
            ty,
            code: name,
            owned: false,
            literal: false,
        }
    }
    fn literal(&mut self, raw: &str) -> Result<Value, String> {
        let bytes = crate::unicode::text_literal(raw)
            .map_err(|error| self.error(format!("invalid UTF-8 Text literal ({error:?})")))?;
        if bytes.len() > self.text_limit {
            return Err(self.error("Text literal length outside the configured Int profile"));
        }
        let info = crate::unicode::ValidatedText::new(&bytes, usize::MAX)
            .map_err(|error| self.error(format!("Text literal metadata ({error:?})")))?;
        let name = self.id();
        let local = self.id();
        if bytes.is_empty() {
            self.write(format!(
                "SkUnicodeTextBinding {local} = sk_unicode_binding_empty(sk_mem_current());"
            ));
        } else {
            let indexes = info.checkpoints();
            let storage = if indexes.is_empty() {
                String::new()
            } else {
                format!("size_t offsets[{}];", indexes.len())
            };
            let offsets = if indexes.is_empty() {
                String::new()
            } else {
                format!(
                    "{{{}}},",
                    indexes
                        .iter()
                        .map(usize::to_string)
                        .collect::<Vec<_>>()
                        .join(",")
                )
            };
            let data = bytes
                .iter()
                .map(u8::to_string)
                .chain(std::iter::once("0".into()))
                .collect::<Vec<_>>()
                .join(",");
            self.literals.push_str(&format!("static const struct {{ SkUnicodeTextBlock block; {storage} unsigned char data[{}]; }} {name} = {{{{{{{},{},{},{}}},{{NULL,NULL,NULL}}}},{offsets}{{{data}}}}};\n", bytes.len()+1, bytes.len(), info.len(), indexes.len(), info.is_ascii()));
            self.write(format!(
                "SkUnicodeTextBinding {local} = {{{{&{name}.block}},sk_mem_current(),true}};"
            ));
        }
        self.temps
            .push(format!("sk_unicode_binding_drop(&{local});"));
        Ok(Value {
            ty: Type::Text,
            code: local,
            owned: true,
            literal: true,
        })
    }
    fn expression(&mut self, expression: &Expression) -> Result<Value, String> {
        match expression {
            Expression::LiteralString(raw) => self.literal(raw),
            Expression::LiteralInt(value) => {
                Ok(self.scalar(Type::Int, format!("((SkInt){value})")))
            }
            Expression::LiteralBool(value) => Ok(self.scalar(Type::Bool, value.to_string())),
            Expression::VariableReference(name) => {
                let variable = self.variable(name)?;
                if variable.ty == Type::Text {
                    Ok(Value {
                        ty: variable.ty,
                        code: variable.code,
                        owned: false,
                        literal: false,
                    })
                } else {
                    Ok(self.scalar(variable.ty, variable.code))
                }
            }
            Expression::Call { name, args } if name == "concat" && args.len() == 2 => {
                let left = self.expression(&args[0])?;
                if left.ty != Type::Text {
                    return Err(self.error("non-Text concat operand"));
                }
                let left = self.argument(&left);
                let right = self.expression(&args[1])?;
                if right.ty != Type::Text {
                    return Err(self.error("non-Text concat operand"));
                }
                let right = self.argument(&right);
                let result = self.temporary();
                self.require(format!(
                    "sk_unicode_binding_concat(&{result}, {left}, {right}, SIZE_MAX, NULL)"
                ));
                Ok(Value {
                    ty: Type::Text,
                    code: result,
                    owned: true,
                    literal: false,
                })
            }
            Expression::Call { name, args } if name == "len" && args.len() == 1 => {
                let value = self.expression(&args[0])?;
                if value.ty != Type::Text {
                    return Err(self.error("non-Text len operand"));
                }
                let argument = self.argument(&value);
                // This is physical ABI migration, not the public scalar-index rollout.
                Ok(self.scalar(Type::Int, format!("(SkInt){argument}.view.info.bytes")))
            }
            Expression::Call { name, args } if name == "output" => {
                let status = self.id();
                self.write(format!("SkInt {status} = 0;"));
                for arg in args {
                    let value = self.expression(arg)?;
                    match value.ty {
                        Type::Text => {
                            let argument = self.argument(&value);
                            self.write(format!(
                                "if (!sk_unicode_write(stdout, {argument}, NULL)) {status} = 1;"
                            ));
                        }
                        Type::Int => self.write(format!(
                            "if (printf(\"%lld\", (long long){}) < 0) {status} = 1;",
                            value.code
                        )),
                        Type::Bool => self.write(format!(
                            "if (fputs({} ? \"true\" : \"false\", stdout) == EOF) {status} = 1;",
                            value.code
                        )),
                        _ => return Err(self.error("output operand type")),
                    }
                }
                self.write(format!("if (putchar('\\n') == EOF) {status} = 1;"));
                Ok(Value {
                    ty: Type::Int,
                    code: status,
                    owned: false,
                    literal: false,
                })
            }
            Expression::Call { name, args } => {
                let function = self
                    .functions
                    .get(name)
                    .cloned()
                    .ok_or_else(|| self.error(format!("call '{name}'")))?;
                if args.len() != function.params.len() {
                    return Err(self.error("call arity mismatch"));
                }
                let mut lowered = Vec::new();
                for (param, arg) in function.params.iter().zip(args) {
                    let ty = Type::parameter(param.param_type.as_deref())
                        .map_err(|form| self.error(form))?;
                    if matches!(param.borrow, BorrowMode::View | BorrowMode::EditMutable) {
                        let name = match arg {
                            Expression::ViewBorrow(name) | Expression::EditBorrow(name) => name,
                            _ => return Err(self.error("non-binding borrowed argument")),
                        };
                        let variable = self.variable(name)?;
                        if variable.ty != ty {
                            return Err(self.error("borrowed argument type"));
                        }
                        lowered.push(format!("&({})", variable.code));
                    } else if param.borrow == BorrowMode::Value {
                        let value = self.expression(arg)?;
                        if value.ty != ty {
                            return Err(self.error("value argument type"));
                        }
                        lowered.push(if ty == Type::Text {
                            self.argument(&value)
                        } else {
                            value.code
                        });
                    } else {
                        return Err(self.error("move parameter"));
                    }
                }
                let call = format!("{}({})", function.code, lowered.join(","));
                if function.result == Type::Text {
                    let result = self.temporary();
                    let comma = if lowered.is_empty() { "" } else { "," };
                    self.require(format!(
                        "{}({}{comma}&{result})",
                        function.code,
                        lowered.join(",")
                    ));
                    Ok(Value {
                        ty: Type::Text,
                        code: result,
                        owned: true,
                        literal: false,
                    })
                } else if function.result == Type::Unit {
                    self.require(call);
                    Ok(Value {
                        ty: Type::Unit,
                        code: String::new(),
                        owned: false,
                        literal: false,
                    })
                } else {
                    let result = self.id();
                    self.write(format!("{} {result} = 0;", function.result.c()));
                    let comma = if lowered.is_empty() { "" } else { "," };
                    self.require(format!(
                        "{}({}{comma}&{result})",
                        function.code,
                        lowered.join(",")
                    ));
                    Ok(Value {
                        ty: function.result,
                        code: result,
                        owned: false,
                        literal: false,
                    })
                }
            }
            Expression::BinaryOp { op, left, right } => {
                let left = self.expression(left)?;
                let text_left = if left.ty == Type::Text {
                    Some(self.argument(&left))
                } else {
                    None
                };
                if let Some(right) = right {
                    let right = self.expression(right)?;
                    if left.ty != right.ty {
                        return Err(self.error("mixed binary operand types"));
                    }
                    if let Some(left) = text_left {
                        if !matches!(op.as_str(), "==" | "!=" | "<" | ">" | "<=" | ">=") {
                            return Err(self.error(format!("Text operator '{op}'")));
                        }
                        let right = self.argument(&right);
                        return Ok(self.scalar(
                            Type::Bool,
                            format!("sk_unicode_compare({left},{right}) {op} 0"),
                        ));
                    }
                    let code = match op.as_str() {
                        "+" | "-" | "*" | "/" | "%" if left.ty == Type::Int => {
                            let operation = match op.as_str() {
                                "+" => "add",
                                "-" => "sub",
                                "*" => "mul",
                                "/" => "div",
                                _ => "mod",
                            };
                            return Ok(self.scalar(
                                Type::Int,
                                format!("sk_num_{operation}_int({},{})", left.code, right.code),
                            ));
                        }
                        "==" | "!=" | "<" | ">" | "<=" | ">=" => {
                            format!("{} {op} {}", left.code, right.code)
                        }
                        _ => return Err(self.error(format!("operator '{op}'"))),
                    };
                    Ok(self.scalar(Type::Bool, code))
                } else {
                    match op.as_str() {
                        "neg" if left.ty == Type::Int => {
                            Ok(self.scalar(Type::Int, format!("sk_num_neg_int({})", left.code)))
                        }
                        "not" if left.ty == Type::Bool => {
                            Ok(self.scalar(Type::Bool, format!("!{}", left.code)))
                        }
                        _ => Err(self.error(format!("unary operator '{op}'"))),
                    }
                }
            }
            _ => Err(self.error("this expression form")),
        }
    }
    fn begin(&mut self, statement: &Statement) {
        self.line = statement.location().line;
        self.col = statement.location().column;
        let frame = self.id();
        let entries = self.id();
        self.write(format!("SkTempFrame {frame}; SkTempEntry {entries}[{}]; sk_temp_begin(&{frame}, {entries}, {});", statement_nodes(statement)*2+4, statement_nodes(statement)*2+4));
        self.frame = Some(frame);
        self.temps.clear();
    }
    fn end(&mut self) {
        for action in self.temps.iter().rev().cloned().collect::<Vec<_>>() {
            self.write(action);
        }
        if let Some(frame) = self.frame.take() {
            self.write(format!("sk_temp_end(&{frame});"));
        }
        self.temps.clear();
    }
    fn block(&mut self, statements: &[Statement]) -> Result<(), String> {
        self.scopes.push(HashMap::new());
        self.cleanup.push(Vec::new());
        for statement in statements {
            self.statement(statement)?;
        }
        for action in self.cleanup.pop().unwrap().into_iter().rev() {
            self.write(action);
        }
        self.scopes.pop();
        Ok(())
    }
    fn statement(&mut self, statement: &Statement) -> Result<(), String> {
        self.line = statement.location().line;
        self.col = statement.location().column;
        match statement {
            Statement::FunctionDef { .. } => return Err(self.error("nested function")),
            Statement::IfStatement {
                condition,
                then_block,
                else_block,
                ..
            } => {
                self.begin(statement);
                let value = self.expression(condition)?;
                if value.ty != Type::Bool {
                    return Err(self.error("non-Bool condition"));
                }
                self.end();
                self.write(format!("if ({}) {{", value.code));
                self.block(&then_block.statements)?;
                self.write("}");
                if let Some(block) = else_block {
                    self.write("else {");
                    self.block(&block.statements)?;
                    self.write("}");
                }
                return Ok(());
            }
            Statement::WhileLoop {
                condition, body, ..
            } => {
                self.write("while (true) {");
                self.begin(statement);
                let value = self.expression(condition)?;
                if value.ty != Type::Bool {
                    return Err(self.error("non-Bool while condition"));
                }
                self.end();
                self.write(format!("if (!{}) break;", value.code));
                self.block(&body.statements)?;
                self.write("}");
                return Ok(());
            }
            Statement::BlockStatement { statements, .. } => {
                self.write("{");
                self.block(statements)?;
                self.write("}");
                return Ok(());
            }
            Statement::PlaceIn {
                memory_name,
                body,
                on_error: None,
                ..
            } => {
                let memory = self.variable(memory_name)?;
                if memory.ty != Type::Memory {
                    return Err(self.error("non-Memory placement"));
                }
                let restore = self.id();
                self.write(format!(
                    "{{ SkMemoryRegion *{restore} = sk_mem_set_active({});",
                    memory.code
                ));
                self.cleanup
                    .push(vec![format!("sk_mem_set_active({restore});")]);
                self.scopes.push(HashMap::new());
                self.block(&body.statements)?;
                self.scopes.pop();
                self.cleanup.pop();
                self.write(format!("sk_mem_set_active({restore}); }}"));
                return Ok(());
            }
            _ => {}
        }
        self.begin(statement);
        match statement {
            Statement::VarDecl {
                name,
                value,
                declared_type,
                on_error: None,
                ..
            } => {
                let value = self.expression(value)?;
                let ty = if let Some(name) = declared_type {
                    Type::parse(Some(name)).map_err(|form| self.error(form))?
                } else {
                    value.ty
                };
                if ty != value.ty || ty == Type::Unit {
                    return Err(self.error("declaration type"));
                }
                let local = self.id();
                if ty == Type::Text {
                    let region = if value.owned {
                        format!("({}).region", value.code)
                    } else {
                        "sk_mem_current()".into()
                    };
                    self.write(format!(
                        "SkUnicodeTextBinding {local} = sk_unicode_binding_empty({region});"
                    ));
                    self.cleanup
                        .last_mut()
                        .unwrap()
                        .push(format!("sk_unicode_binding_drop(&{local});"));
                    if value.literal {
                        self.write(format!(
                            "{local} = {}; ({}).value.block = NULL; ({}).borrowed = false;",
                            value.code, value.code, value.code
                        ));
                    } else if value.owned {
                        self.require(format!(
                            "sk_unicode_binding_take(&{local}, &({}), NULL)",
                            value.code
                        ));
                    } else {
                        self.require(format!(
                            "sk_unicode_binding_copy(&{local}, ({}).value, NULL)",
                            value.code
                        ));
                    }
                } else {
                    self.write(format!("{} {local} = {};", ty.c(), value.code));
                }
                self.bind(
                    name,
                    Variable {
                        ty,
                        code: local,
                        external: false,
                    },
                );
            }
            Statement::Assignment { target, value, .. } => {
                let target = self.variable(target)?;
                let value = self.expression(value)?;
                if target.ty != value.ty {
                    return Err(self.error("assignment type"));
                }
                if target.ty == Type::Text {
                    let operation = if value.owned {
                        format!(
                            "sk_unicode_binding_take(&({}), &({}), NULL)",
                            target.code, value.code
                        )
                    } else {
                        format!(
                            "sk_unicode_binding_copy(&({}), ({}).value, NULL)",
                            target.code, value.code
                        )
                    };
                    self.require(operation);
                } else {
                    self.write(format!("{} = {};", target.code, value.code));
                }
            }
            Statement::ReturnStatement { value, .. } => {
                if let Some(expr) = value {
                    let value = self.expression(expr)?;
                    if value.ty != self.result {
                        return Err(self.error("return type"));
                    }
                    let result = self.id();
                    if self.result == Type::Text {
                        let movable = value.owned
                            || matches!(expr.as_ref(), Expression::VariableReference(name) if self.variable(name).is_ok_and(|variable| !variable.external));
                        self.write(format!("SkUnicodeTextBinding {result} = sk_unicode_binding_empty(({}).region);",value.code));
                        if movable {
                            self.require(format!(
                                "sk_unicode_binding_take(&{result}, &({}), NULL)",
                                value.code
                            ));
                        } else {
                            self.require(format!(
                                "sk_unicode_binding_copy(&{result}, ({}).value, NULL)",
                                value.code
                            ));
                        }
                    } else {
                        self.write(format!("{} {result} = {};", self.result.c(), value.code));
                    }
                    self.cleanup_all();
                    self.write(if self.main {
                        format!("return (int){result};")
                    } else {
                        format!("*__sku_out = {result}; return true;")
                    });
                } else {
                    if self.result != Type::Unit {
                        return Err(self.error("empty non-void return"));
                    }
                    self.cleanup_all();
                    self.write("return true;");
                }
            }
            Statement::ExpressionStatement { expr, .. } => {
                self.expression(expr)?;
            }
            Statement::PassStatement { .. } => {}
            Statement::MemoryDecl {
                name,
                size,
                kind: MemoryKind::Dynamic,
                allow_grow,
                allow_drop,
                on_error: None,
                ..
            } => {
                let size = match size.as_ref() {
                    Expression::LiteralByteSize { bytes, .. } => bytes.to_string(),
                    Expression::LiteralInt(value) => value.to_string(),
                    _ => return Err(self.error("nonliteral Memory capacity")),
                };
                let local = self.id();
                let storage = self.id();
                self.write(format!(
                    "SkMemoryRegion {storage} = {{0}}; SkMemoryRegion *{local} = &{storage};"
                ));
                self.cleanup
                    .last_mut()
                    .unwrap()
                    .push(format!("sk_mem_region_destroy({local});"));
                self.require(format!(
                    "sk_mem_region_init({local}, (size_t){size}, {allow_grow}, {allow_drop})"
                ));
                self.bind(
                    name,
                    Variable {
                        ty: Type::Memory,
                        code: local,
                        external: false,
                    },
                );
            }
            Statement::MemoryClear { memory_name, .. } => {
                let variable = self.variable(memory_name)?;
                self.write(format!("sk_mem_region_clear({});", variable.code));
            }
            _ => return Err(self.error("this statement form")),
        }
        self.end();
        Ok(())
    }
    fn signature(&self, function: &Function, names: &[String]) -> Result<String, String> {
        let mut params = Vec::new();
        for (param, name) in function.params.iter().zip(names) {
            let ty =
                Type::parameter(param.param_type.as_deref()).map_err(|form| self.error(form))?;
            let value = match (ty, param.borrow) {
                (Type::Text, BorrowMode::Value) => format!("SkUnicodeTextArgument {name}"),
                (_, BorrowMode::Value) => format!("{} {name}", ty.c()),
                (_, BorrowMode::View) => format!("const {} *{name}", ty.c()),
                (_, BorrowMode::EditMutable) => format!("{} *{name}", ty.c()),
                _ => return Err(self.error("move parameter")),
            };
            params.push(value);
        }
        if function.result != Type::Unit {
            params.push(format!("{} *__sku_out", function.result.c()));
        }
        Ok(format!(
            "bool {}({})",
            function.code,
            if params.is_empty() {
                "void".into()
            } else {
                params.join(",")
            }
        ))
    }
}

fn expression_nodes(expression: &Expression) -> usize {
    1 + match expression {
        Expression::Call { args, .. } | Expression::ListLiteral(args) => {
            args.iter().map(expression_nodes).sum()
        }
        Expression::BinaryOp { left, right, .. } => {
            expression_nodes(left) + right.as_deref().map(expression_nodes).unwrap_or(0)
        }
        _ => 0,
    }
}
fn statement_nodes(statement: &Statement) -> usize {
    match statement {
        Statement::VarDecl { value, .. } | Statement::Assignment { value, .. } => {
            expression_nodes(value)
        }
        Statement::ExpressionStatement { expr, .. } => expression_nodes(expr),
        Statement::ReturnStatement { value, .. } => {
            value.as_deref().map(expression_nodes).unwrap_or(0)
        }
        Statement::IfStatement { condition, .. } | Statement::WhileLoop { condition, .. } => {
            expression_nodes(condition)
        }
        _ => 0,
    }
}

/// Development seam for Text carrier ABI tests. Not used by CLI or production lowering.
pub fn transpile_unicode_carrier_slice(
    program: &Program,
    options: CodegenOptions,
) -> Result<String, String> {
    crate::semantic_analysis::semantic_analyze(program)?;
    super::c::ensure_codegen_supported_with_options(program, options)?;
    if options.target != CTarget::Desktop || options.debug_probes {
        return Err(
            "[SC-CG-303] Unicode carrier source slice supports desktop without debug probes only."
                .into(),
        );
    }
    let program = super::names::lower(program);
    let mut lower = Lowerer {
        output: String::new(),
        literals: String::new(),
        next: 0,
        functions: HashMap::new(),
        scopes: Vec::new(),
        cleanup: Vec::new(),
        temps: Vec::new(),
        frame: None,
        result: Type::Unit,
        main: false,
        line: 1,
        col: 1,
        text_limit: match options.int_width {
            super::IntWidth::I8 => 127,
            super::IntWidth::I16 => 32767,
            super::IntWidth::I32 => usize::try_from(i32::MAX).unwrap_or(usize::MAX),
            super::IntWidth::I64 => usize::try_from(i64::MAX).unwrap_or(usize::MAX),
        },
    };
    for statement in &program.statements {
        if let Statement::FunctionDef {
            name,
            params,
            returns,
            is_danger,
            is_external,
            is_local,
            ..
        } = statement
        {
            lower.line = statement.location().line;
            lower.col = statement.location().column;
            if *is_danger || *is_external || *is_local {
                return Err(lower.error("danger/external/local function"));
            }
            let result = Type::parse(returns.as_deref()).map_err(|form| lower.error(form))?;
            if result == Type::Memory {
                return Err(lower.error("Memory return"));
            }
            let code = lower.id();
            lower.functions.insert(
                name.clone(),
                Function {
                    code,
                    params: params.clone(),
                    result,
                },
            );
        }
    }
    for statement in &program.statements {
        if let Statement::FunctionDef { name, params, .. } = statement {
            let function = lower.functions[name].clone();
            let names = params.iter().map(|_| lower.id()).collect::<Vec<_>>();
            lower.write(format!("{};", lower.signature(&function, &names)?));
        }
    }
    for statement in &program.statements {
        if let Statement::FunctionDef {
            name, params, body, ..
        } = statement
        {
            let function = lower.functions[name].clone();
            let names = params.iter().map(|_| lower.id()).collect::<Vec<_>>();
            lower.result = function.result;
            lower.scopes.push(HashMap::new());
            lower.cleanup.push(Vec::new());
            lower.write(format!("{} {{", lower.signature(&function, &names)?));
            for (param, code) in params.iter().zip(names) {
                let ty = Type::parameter(param.param_type.as_deref())
                    .map_err(|form| lower.error(form))?;
                let external = param.borrow != BorrowMode::Value;
                let code = if ty == Type::Text && !external {
                    let local = lower.id();
                    lower.write(format!("SkUnicodeTextBinding {local} = sk_unicode_binding_parameter({code},sk_mem_current());"));
                    lower
                        .cleanup
                        .last_mut()
                        .unwrap()
                        .push(format!("sk_unicode_binding_drop(&{local});"));
                    local
                } else if external {
                    format!("(*{code})")
                } else {
                    code
                };
                lower.bind(&param.name, Variable { ty, code, external });
            }
            lower.block(&body.statements)?;
            for action in lower.cleanup.pop().unwrap().into_iter().rev() {
                lower.write(action);
            }
            lower.scopes.pop();
            lower.write(match function.result {
                Type::Text => {
                    "*__sku_out = sk_unicode_binding_empty(sk_mem_current()); return true;"
                }
                Type::Unit => "return true;",
                _ => "*__sku_out = 0; return true;",
            });
            lower.write("}");
        }
    }
    lower.main = true;
    lower.result = Type::Int;
    lower.write("int main(void) {");
    lower.scopes.push(HashMap::new());
    lower.cleanup.push(Vec::new());
    for statement in &program.statements {
        if !matches!(statement, Statement::FunctionDef { .. }) {
            lower.statement(statement)?;
        }
    }
    if let Some(function) = lower.functions.get("main").cloned() {
        if !function.params.is_empty() || !matches!(function.result, Type::Int | Type::Unit) {
            return Err(lower.error("main signature"));
        }
        let status = lower.id();
        lower.write(format!("SkInt {status} = 0;"));
        lower.require(if function.result == Type::Unit {
            format!("{}()", function.code)
        } else {
            format!("{}(&{status})", function.code)
        });
        lower.cleanup_all();
        lower.write(format!("return (int){status};"));
    } else {
        lower.cleanup_all();
        lower.write("return 0;");
    }
    lower.write("}");
    let mut prelude = format!(
        "#include <stdio.h>\n#include <stdlib.h>\n#include <stddef.h>\n#include <stdint.h>\n#include <stdbool.h>\n#include <string.h>\n#include <limits.h>\ntypedef {} SkInt;\n",
        options.int_width.c_type()
    );
    super::c::emit_thread_local_support(&mut prelude);
    super::c::emit_numeric_runtime(&mut prelude, options.int_width);
    super::unicode_texts::emit_codec(&mut prelude);
    prelude.push_str(super::temporaries::RUNTIME);
    super::c::emit_memory_runtime(&mut prelude);
    super::unicode_texts::emit_memory_bridge(&mut prelude, false);
    Ok(format!("{prelude}\n{}\n{}", lower.literals, lower.output))
}
