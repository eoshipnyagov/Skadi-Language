//! Checked Unicode Text expression/ABI lowering, including the software Canvas.
use std::collections::HashMap;
mod applied;
mod canvas_batch;
mod channels;
mod control;
mod debug;
mod display;
mod error_details;
mod ffi;
mod guards;
mod input;
mod interrupts;
mod memory;
pub(super) mod numbers;
mod ranges;
mod record_abi;
mod record_construction;
mod record_storage;
mod text;
mod units;
mod vectors;
use numbers::Integer;

use super::{CTarget, CodegenOptions};
use crate::ast_nodes::{
    BlockStatement, BorrowMode, Expression, ForLoopStyle, FunctionParam, MemoryKind, Program,
    Statement,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Type {
    ErrorInfo,
    ErrorReason,
    Text,
    Path,
    TextList,
    PathList,
    PodList(usize),
    AggregateList(usize),
    Nominal(usize),
    NominalList(usize),
    File,
    FileMode,
    ChannelText,
    Channel(TaskValue),
    Duration,
    Time,
    ByteSize,
    Float,
    F64,
    Angle,
    Fixed(Integer),
    Color,
    Rect,
    Input,
    MouseInput,
    ButtonState,
    Key,
    MouseButton,
    Vec2,
    Vec3,
    Vec4,
    Canvas,
    Image,
    ImageFilter,
    Window,
    Interrupt,
    Task(TaskValue),
    Record(usize),
    ExternalRecord(usize),
    ExternalRecordList(usize),
    ExternalResource(usize),
    Buffer(usize),
    Int,
    Symbol,
    Char,
    Bool,
    Memory,
    Unit,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TaskValue {
    Unit,
    Text,
    Path,
    TextList,
    PathList,
    PodList(usize),
    AggregateList(usize),
    Nominal(usize),
    NominalList(usize),
    Symbol,
    Char,
    FileMode,
    Int,
    Bool,
    Float,
    F64,
    Angle,
    Fixed(Integer),
    Duration,
    Time,
    ByteSize,
    Vec2,
    Vec3,
    Vec4,
    Color,
    Rect,
    Input,
    MouseInput,
    ButtonState,
    Key,
    MouseButton,
    ImageFilter,
    Record(usize),
    ExternalRecord(usize),
    ExternalRecordList(usize),
}
impl TaskValue {
    pub(super) fn from_type(ty: Type) -> Option<Self> {
        Some(match ty {
            Type::Unit => Self::Unit,
            Type::Text => Self::Text,
            Type::Path => Self::Path,
            Type::TextList => Self::TextList,
            Type::PathList => Self::PathList,
            Type::PodList(element) => Self::PodList(element),
            Type::AggregateList(element) => Self::AggregateList(element),
            Type::Nominal(id) => Self::Nominal(id),
            Type::NominalList(id) => Self::NominalList(id),
            Type::Symbol => Self::Symbol,
            Type::Char => Self::Char,
            Type::FileMode => Self::FileMode,
            Type::Int => Self::Int,
            Type::Bool => Self::Bool,
            Type::Float => Self::Float,
            Type::F64 => Self::F64,
            Type::Angle => Self::Angle,
            Type::Fixed(kind) => Self::Fixed(kind),
            Type::Duration => Self::Duration,
            Type::Time => Self::Time,
            Type::ByteSize => Self::ByteSize,
            Type::Vec2 => Self::Vec2,
            Type::Vec3 => Self::Vec3,
            Type::Vec4 => Self::Vec4,
            Type::Color => Self::Color,
            Type::Rect => Self::Rect,
            Type::Input => Self::Input,
            Type::MouseInput => Self::MouseInput,
            Type::ButtonState => Self::ButtonState,
            Type::Key => Self::Key,
            Type::MouseButton => Self::MouseButton,
            Type::ImageFilter => Self::ImageFilter,
            Type::Record(id) => Self::Record(id),
            Type::ExternalRecord(id) => Self::ExternalRecord(id),
            Type::ExternalRecordList(id) => Self::ExternalRecordList(id),
            _ => return None,
        })
    }
    pub(super) fn ty(self) -> Type {
        match self {
            Self::Unit => Type::Unit,
            Self::Text => Type::Text,
            Self::Path => Type::Path,
            Self::TextList => Type::TextList,
            Self::PathList => Type::PathList,
            Self::PodList(element) => Type::PodList(element),
            Self::AggregateList(element) => Type::AggregateList(element),
            Self::Nominal(id) => Type::Nominal(id),
            Self::NominalList(id) => Type::NominalList(id),
            Self::Symbol => Type::Symbol,
            Self::Char => Type::Char,
            Self::FileMode => Type::FileMode,
            Self::Int => Type::Int,
            Self::Bool => Type::Bool,
            Self::Float => Type::Float,
            Self::F64 => Type::F64,
            Self::Angle => Type::Angle,
            Self::Fixed(kind) => Type::Fixed(kind),
            Self::Duration => Type::Duration,
            Self::Time => Type::Time,
            Self::ByteSize => Type::ByteSize,
            Self::Vec2 => Type::Vec2,
            Self::Vec3 => Type::Vec3,
            Self::Vec4 => Type::Vec4,
            Self::Color => Type::Color,
            Self::Rect => Type::Rect,
            Self::Input => Type::Input,
            Self::MouseInput => Type::MouseInput,
            Self::ButtonState => Type::ButtonState,
            Self::Key => Type::Key,
            Self::MouseButton => Type::MouseButton,
            Self::ImageFilter => Type::ImageFilter,
            Self::Record(id) => Type::Record(id),
            Self::ExternalRecord(id) => Type::ExternalRecord(id),
            Self::ExternalRecordList(id) => Type::ExternalRecordList(id),
        }
    }
}

impl Type {
    pub(super) fn parse(name: Option<&str>) -> Result<Self, String> {
        match name {
            Some("ErrorInfo") => Ok(Self::ErrorInfo),
            Some("ErrorReason") => Ok(Self::ErrorReason),
            Some("Text") => Ok(Self::Text),
            Some("Path") => Ok(Self::Path),
            Some("Text List") => Ok(Self::TextList),
            Some("Path List") => Ok(Self::PathList),
            Some("File") => Ok(Self::File),
            Some("FileMode") => Ok(Self::FileMode),
            Some("Channel(Text)") => Ok(Self::ChannelText),
            Some("Duration") => Ok(Self::Duration),
            Some("Time") => Ok(Self::Time),
            Some("ByteSize") => Ok(Self::ByteSize),
            Some("Float" | "float" | "f32") => Ok(Self::Float),
            Some("f64") => Ok(Self::F64),
            Some("Angle") => Ok(Self::Angle),
            Some("Color") => Ok(Self::Color),
            Some("Rect") => Ok(Self::Rect),
            Some("Input") => Ok(Self::Input),
            Some("MouseInput") => Ok(Self::MouseInput),
            Some("ButtonState") => Ok(Self::ButtonState),
            Some("Key") => Ok(Self::Key),
            Some("MouseButton") => Ok(Self::MouseButton),
            Some("Vec2") => Ok(Self::Vec2),
            Some("Vec3") => Ok(Self::Vec3),
            Some("Vec4") => Ok(Self::Vec4),
            Some("Canvas") => Ok(Self::Canvas),
            Some("Image") => Ok(Self::Image),
            Some("ImageFilter") => Ok(Self::ImageFilter),
            Some("Window") => Ok(Self::Window),
            Some("Interrupt") => Ok(Self::Interrupt),
            Some("Task") => Ok(Self::Task(TaskValue::Unit)),
            Some("Int") => Ok(Self::Int),
            Some("Symbol") => Ok(Self::Symbol),
            Some("Char" | "char") => Ok(Self::Char),
            Some("Bool" | "bool") => Ok(Self::Bool),
            Some("Memory") => Ok(Self::Memory),
            None => Ok(Self::Unit),
            Some(name) if name.ends_with(" List") => {
                let element = Self::parse(name.strip_suffix(" List"))?;
                if !super::unicode_pod_lists::ELEMENTS.contains(&element) {
                    return Err(format!("List element type '{name}'"));
                }
                Ok(Self::PodList(
                    super::unicode_pod_lists::ELEMENTS
                        .iter()
                        .position(|ty| *ty == element)
                        .unwrap(),
                ))
            }
            Some(name) if name.starts_with("Channel(") && name.ends_with(')') => {
                let ty = Self::parse(Some(&name[8..name.len() - 1]))?;
                TaskValue::from_type(ty)
                    .map(Self::Channel)
                    .ok_or_else(|| format!("channel payload '{name}'"))
            }
            Some(name) => Integer::parse(name)
                .map(Self::Fixed)
                .ok_or_else(|| format!("type '{name}'")),
        }
    }
    pub(super) fn c(self) -> String {
        match self {
            Self::ErrorInfo => "SkUnicodeErrorInfo".into(),
            Self::ErrorReason => "int32_t".into(),
            Self::Text => "SkUnicodeTextBinding".into(),
            Self::Path => "SkUnicodePathBinding".into(),
            Self::TextList => "SkUnicodeTextList".into(),
            Self::PathList => "SkUnicodePathList".into(),
            Self::PodList(element) => format!(
                "SkUnicodePodList_{}",
                super::unicode_pod_lists::suffix_for(element)
            ),
            Self::File => "SkUnicodeFile".into(),
            Self::AggregateList(id) => format!("SkUnicodeAggregateList_{id}"),
            Self::Nominal(id) => format!("SkUnicodeNominal_{id}"),
            Self::NominalList(id) => format!("SkUnicodePodList_nominal_{id}"),
            Self::FileMode => "SkUnicodeFileMode".into(),
            Self::ChannelText | Self::Channel(_) => "SkChannel *".into(),
            Self::Time | Self::Duration | Self::ByteSize => "int64_t".into(),
            Self::Float => "float".into(),
            Self::F64 => "double".into(),
            Self::Angle => "float".into(),
            Self::Fixed(kind) => kind.c(),
            Self::Color => "SkColor".into(),
            Self::Rect => "SkRect".into(),
            Self::Input => "SkInput".into(),
            Self::MouseInput => "SkMouseInput".into(),
            Self::ButtonState => "SkButtonState".into(),
            Self::Key | Self::MouseButton => "int64_t".into(),
            Self::Vec2 => "Vec2".into(),
            Self::Vec3 => "Vec3".into(),
            Self::Vec4 => "Vec4".into(),
            Self::Canvas => "SkCanvas".into(),
            Self::Image => "SkImage".into(),
            Self::ImageFilter => "int64_t".into(),
            Self::Window => "SkWindow".into(),
            Self::Interrupt => "SkInterrupt *".into(),
            Self::Task(_) => "SkUnicodeTask *".into(),
            Self::Record(id) => format!("SkUnicodeRecord_{id}"),
            Self::ExternalRecord(id) => format!("SkUnicodeExternalRecord_{id}"),
            Self::ExternalRecordList(id) => format!("SkUnicodePodList_external_record_{id}"),
            Self::ExternalResource(id) => format!("SkUnicodeExternalResource_{id}"),
            Self::Buffer(_) => unreachable!("Buffer is only a native parameter descriptor"),
            Self::Int => "SkInt".into(),
            Self::Symbol => "uint32_t".into(),
            Self::Char => "uint8_t".into(),
            Self::Bool => "bool".into(),
            Self::Memory => "SkMemoryRegion *".into(),
            Self::Unit => "void".into(),
        }
    }
    pub(super) fn managed(self) -> bool {
        matches!(
            self,
            Self::Text
                | Self::Path
                | Self::TextList
                | Self::PathList
                | Self::PodList(_)
                | Self::AggregateList(_)
                | Self::NominalList(_)
                | Self::ExternalRecordList(_)
                | Self::Record(_)
        )
    }
    pub(super) fn helper(self, operation: &str) -> String {
        match self {
            Self::Text => format!("sk_unicode_binding_{operation}"),
            Self::Path => format!("sk_unicode_path_{operation}"),
            Self::TextList => format!("sk_unicode_list_{operation}"),
            Self::PathList => format!("sk_unicode_path_list_{operation}"),
            Self::PodList(element) => format!(
                "sk_unicode_pod_list_{}_{operation}",
                super::unicode_pod_lists::suffix_for(element)
            ),
            Self::File => format!("sk_unicode_file_{operation}"),
            Self::AggregateList(id) => format!("sk_unicode_aggregate_list_{id}_{operation}"),
            Self::NominalList(id) => format!("sk_unicode_pod_list_nominal_{id}_{operation}"),
            Self::ChannelText | Self::Channel(_) => format!("sk_unicode_channel_{operation}"),
            Self::Canvas => format!("sk_unicode_canvas_{operation}"),
            Self::Image => format!("sk_unicode_image_{operation}"),
            Self::Window => format!("sk_unicode_window_{operation}"),
            Self::Interrupt => format!("sk_unicode_interrupt_{operation}"),
            Self::Task(_) => format!("sk_unicode_task_{operation}"),
            Self::Record(id) => format!("sk_unicode_record_{id}_{operation}"),
            Self::ExternalResource(id) => format!("sk_unicode_external_resource_{id}_{operation}"),
            Self::ExternalRecordList(id) => {
                format!("sk_unicode_pod_list_external_record_{id}_{operation}")
            }
            _ => unreachable!("managed helper"),
        }
    }
    fn region(self, code: &str) -> String {
        if self.linear() || matches!(self, Self::Task(_)) {
            return "NULL".into();
        }
        format!(
            "({code}).{}",
            if matches!(self, Self::Record(_)) {
                "__sku_region"
            } else {
                "region"
            }
        )
    }
    fn element(self) -> Option<Self> {
        match self {
            Self::TextList => Some(Self::Text),
            Self::PathList => Some(Self::Path),
            Self::PodList(element) => Some(super::unicode_pod_lists::ELEMENTS[element]),
            Self::NominalList(id) => Some(Self::Nominal(id)),
            Self::ExternalRecordList(id) => Some(Self::ExternalRecord(id)),
            _ => None,
        }
    }
    fn owned(self) -> bool {
        self.managed() || self.linear() || matches!(self, Self::Task(_))
    }
    pub(super) fn linear(self) -> bool {
        matches!(
            self,
            Self::File
                | Self::ChannelText
                | Self::Channel(_)
                | Self::Canvas
                | Self::Image
                | Self::Window
                | Self::ExternalResource(_)
                | Self::Interrupt
        )
    }
    fn slot_source(self, code: &str) -> String {
        if self == Self::TextList {
            format!("({code}).value")
        } else {
            format!("&({code})")
        }
    }
}

pub(super) struct Record {
    pub name: String,
    pub fields: Vec<(String, Type)>,
    pub external: bool,
    pub resource: bool,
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
    danger: bool,
    external: bool,
}
#[derive(Clone)]
struct Recovery {
    depth: usize,
    label: String,
    memory_only: bool,
}
struct Value {
    ty: Type,
    code: String,
    owned: bool,
    literal: bool,
}

struct Lowerer {
    options: CodegenOptions,
    output: String,
    debug_probes: bool,
    statement_collisions: HashMap<(u32, u32), usize>,
    source_map: Vec<super::CodegenSourceMapEntry>,
    needs_interrupts: bool,
    interrupt_context: bool,
    interrupt_code: String,
    literals: String,
    next: usize,
    functions: HashMap<String, Function>,
    task_entries: HashMap<String, super::unicode_tasks::Entry>,
    needs_tasks: bool,
    needs_window_run: bool,
    error_codes: HashMap<String, i64>,
    recoveries: Vec<Recovery>,
    danger: bool,
    records: Vec<Record>,
    nominals: Vec<super::unicode_nominals::Nominal>,
    nominal_lists: Vec<usize>,
    external_record_lists: Vec<usize>,
    needs_args: bool,
    needs_channels: bool,
    needs_canvas_text: bool,
    needs_canvas_image: bool,
    needs_png_decoder: bool,
    needs_time: bool,
    needs_math: bool,
    needs_applied: bool,
    needs_display: bool,
    needs_error_details: bool,
    needs_list_output: bool,
    needs_range: bool,
    needs_bits: bool,
    needs_wrapping: bool,
    needs_unsigned_units: bool,
    needs_vectors: bool,
    needs_vector_lengths: bool,
    pod_lists: Vec<usize>,
    aggregate_lists: Vec<Type>,
    channel_payloads: Vec<Type>,
    scopes: Vec<HashMap<String, Variable>>,
    globals: HashMap<String, Variable>,
    cleanup: Vec<Vec<String>>,
    loop_depths: Vec<usize>,
    temps: Vec<String>,
    frame: Option<String>,
    guard_counts: HashMap<String, usize>,
    result: Type,
    main: bool,
    line: u32,
    col: u32,
    text_limit: usize,
}

impl Lowerer {
    fn parse_type(&mut self, name: Option<&str>) -> Result<Type, String> {
        if name == Some("Image") {
            self.needs_canvas_image = true;
        }
        if let Some(inner) = name
            .and_then(|name| name.strip_prefix("Buffer("))
            .and_then(|name| name.strip_suffix(')'))
        {
            let ty = Type::parse(Some(inner)).map_err(|form| self.error(form))?;
            let id = super::unicode_pod_lists::ELEMENTS
                .iter()
                .position(|element| *element == ty)
                .ok_or_else(|| self.error("unsupported native Buffer element"))?;
            return Ok(Type::Buffer(id));
        }
        if let Some(inner) = name
            .and_then(|name| name.strip_prefix("Channel("))
            .and_then(|name| name.strip_suffix(')'))
        {
            let ty = self.parse_type(Some(inner))?;
            return if ty == Type::Text {
                Ok(Type::ChannelText)
            } else {
                TaskValue::from_type(ty)
                    .map(Type::Channel)
                    .ok_or_else(|| self.error("Channel payload type"))
            };
        }
        if let Some(inner) = name
            .and_then(|name| name.strip_prefix("Task("))
            .and_then(|name| name.strip_suffix(')'))
        {
            let ty = self.parse_type(Some(inner))?;
            return TaskValue::from_type(ty)
                .map(Type::Task)
                .ok_or_else(|| self.error("Task result type"));
        }
        super::unicode_aggregate_lists::parse(
            name,
            &self.records,
            &self.nominals,
            &mut self.aggregate_lists,
        )
        .map_err(|form| self.error(form))
    }
    fn parameter_type(&mut self, name: Option<&str>) -> Result<Type, String> {
        self.parse_type(Some(name.unwrap_or("Int")))
    }
    fn element(&self, ty: Type) -> Option<Type> {
        match ty {
            Type::AggregateList(id) => Some(self.aggregate_lists[id]),
            ty => ty.element(),
        }
    }
    fn callable(&self, name: &str) -> Result<(Function, Option<Expression>), String> {
        if let Some((receiver, method)) = name.rsplit_once('.')
            && let Ok(variable) = self.place(receiver)
            && let Type::Record(id) = variable.ty
        {
            let qualified = format!("{}.{method}", self.records[id].name);
            let function = self
                .functions
                .get(&qualified)
                .cloned()
                .ok_or_else(|| self.error(format!("method '{qualified}'")))?;
            let receiver = if function.params[0].borrow == BorrowMode::View {
                Expression::ViewBorrow(receiver.into())
            } else {
                Expression::EditBorrow(receiver.into())
            };
            Ok((function, Some(receiver)))
        } else {
            self.functions
                .get(name)
                .or_else(|| {
                    let (module, short) = name.split_once('.')?;
                    (module != "my" && self.variable(module).is_err())
                        .then(|| self.functions.get(short))
                        .flatten()
                })
                .cloned()
                .map(|function| (function, None))
                .ok_or_else(|| self.error(format!("call '{name}'")))
        }
    }
    fn member(&self, base: &str, field: &str) -> Result<Variable, String> {
        self.member_value(self.variable(base)?, field)
    }
    fn member_value(&self, mut variable: Variable, field: &str) -> Result<Variable, String> {
        for part in field.split('.') {
            if variable.ty == Type::Window && part == "input" {
                variable.code = format!("sk_window_input(&({}))", variable.code);
                variable.ty = Type::Input;
                continue;
            }
            let input_field = match (variable.ty, part) {
                (Type::ErrorInfo, "reason") => Some(Type::ErrorReason),
                (Type::Input, "mouse") => Some(Type::MouseInput),
                (Type::MouseInput, "position" | "delta") => Some(Type::Vec2),
                (Type::MouseInput, "wheel") => Some(Type::Float),
                (Type::ButtonState, "down" | "pressed" | "released") => Some(Type::Bool),
                _ => None,
            };
            if let Some(ty) = input_field {
                variable.code = format!("({}).{part}", variable.code);
                variable.ty = ty;
                continue;
            }
            if matches!(
                (variable.ty, part),
                (Type::Vec2, "x" | "y")
                    | (Type::Vec3, "x" | "y" | "z")
                    | (Type::Vec4, "x" | "y" | "z" | "w")
                    | (Type::Rect, "x" | "y" | "width" | "height")
                    | (Type::Color, "r" | "g" | "b" | "a")
            ) {
                variable.code = if variable.ty == Type::Color {
                    format!("((SkInt)(({}).{part}))", variable.code)
                } else {
                    format!("({}).{part}", variable.code)
                };
                variable.ty = if variable.ty == Type::Color {
                    Type::Int
                } else {
                    Type::Float
                };
                continue;
            }
            let (Type::Record(id) | Type::ExternalRecord(id)) = variable.ty else {
                return Err(self.error("non-record member access"));
            };
            let ty = self.records[id]
                .fields
                .iter()
                .find(|(name, _)| name == part)
                .map(|(_, ty)| *ty)
                .ok_or_else(|| self.error(format!("field '{part}'")))?;
            variable.code = format!("({}).{part}", variable.code);
            variable.ty = ty;
        }
        Ok(variable)
    }
    fn place(&self, name: &str) -> Result<Variable, String> {
        if let Some((base, field)) = name.split_once('.') {
            self.member(base, field)
        } else {
            self.variable(name)
        }
    }
    fn temporary_type(&mut self, ty: Type, region: &str) -> String {
        if let Type::ExternalRecordList(id) = ty
            && !self.external_record_lists.contains(&id)
        {
            self.external_record_lists.push(id);
        }
        if let Type::NominalList(id) = ty
            && !self.nominal_lists.contains(&id)
        {
            self.nominal_lists.push(id);
        }
        if let Type::PodList(element) = ty
            && !self.pod_lists.contains(&element)
        {
            self.pod_lists.push(element);
        }
        let name = self.id();
        self.write(ty.declare_empty(&name, region));
        self.temps.push(format!("{}(&{name});", ty.helper("drop")));
        name
    }
    fn assign_managed(&mut self, target: &str, value: &Value, take: bool) {
        assert!(
            !value.ty.linear() || take,
            "linear resource cannot be copied"
        );
        let source = if take {
            format!("&({})", value.code)
        } else if value.ty == Type::Text {
            format!("({}).value", value.code)
        } else {
            format!("&({})", value.code)
        };
        let tail = if matches!(value.ty, Type::Record(_)) {
            ""
        } else {
            ", NULL"
        };
        self.require(format!(
            "{}(&({target}), {source}{tail})",
            value.ty.helper(if take { "take" } else { "copy" })
        ));
    }
    fn list_bounds(&mut self, list: &str, index: &str, unsigned: bool) {
        self.write(format!(
            "if ({index} < 0 || (uint64_t){index} >= ({list}).length) {{"
        ));
        let (format, cast) = if unsigned {
            ("%llu", "unsigned long long")
        } else {
            ("%lld", "long long")
        };
        self.write(format!("fprintf(stderr, \"Skadi list runtime error [SC-RT-351]: index {format} is outside list length %llu\\n\", ({cast}){index}, (unsigned long long)({list}).length);"));
        self.write("sk_unicode_failure = (SkUnicodeFailure){SK_UNICODE_FAILURE_BOUNDS, 0};");
        self.propagate_failure();
        self.write("}");
    }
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
            .or_else(|| self.globals.get(name).cloned())
            .ok_or_else(|| self.error(format!("binding '{name}' outside its local scope")))
    }

    fn constant_literal(&self, value: &Expression, ty: &Type) -> Option<String> {
        let rendered = match value {
            Expression::LiteralInt(value) => format!("(({}){value})", ty.c()),
            Expression::LiteralFloat(value) => format!("(({}){value:?})", ty.c()),
            Expression::LiteralBool(value) => value.to_string(),
            Expression::LiteralChar(value) => {
                format!("'{}'", value.escape_default())
            }
            Expression::BinaryOp {
                op,
                right: Some(inner),
                ..
            } if op == "neg" => {
                let inner = self.constant_literal(inner, ty)?;
                format!("-{inner}")
            }
            _ => return None,
        };
        Some(rendered)
    }

    fn emit_global_constants(&mut self, program: &Program) -> Result<(), String> {
        for statement in &program.statements {
            let Statement::VarDecl {
                name,
                value,
                declared_type: Some(declared_type),
                is_constant: true,
                on_error: None,
                ..
            } = statement
            else {
                continue;
            };
            let ty = self.parse_type(Some(declared_type))?;
            if !matches!(
                ty,
                Type::Int | Type::Fixed(_) | Type::Bool | Type::Char | Type::Float | Type::F64
            ) {
                continue;
            }
            let Some(literal) = self.constant_literal(value, &ty) else {
                continue;
            };
            let code = self.id();
            self.write(format!("static const {} {code} = {literal};", ty.c()));
            self.globals.insert(
                name.clone(),
                Variable {
                    ty,
                    code,
                    external: false,
                },
            );
        }
        Ok(())
    }
    fn bind(&mut self, name: &str, variable: Variable) {
        if self.debug_probes && !self.interrupt_context {
            self.debug_local(name, &variable);
            self.cleanup.last_mut().unwrap().push(format!(
                "sk_debug_remove_local(\"{}\");",
                super::names::display_name(name)
            ));
        }
        self.scopes
            .last_mut()
            .unwrap()
            .insert(name.to_string(), variable);
    }
    fn cleanup_all(&mut self) {
        self.cleanup_since(0);
    }
    fn cleanup_since(&mut self, depth: usize) {
        for action in self.temps.iter().rev().cloned().collect::<Vec<_>>() {
            self.write(action);
        }
        if let Some(frame) = self.frame.clone() {
            self.write(format!("sk_temp_end(&{frame});"));
        }
        for action in self.cleanup[depth..]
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
        self.write("if (sk_unicode_failure.kind == SK_UNICODE_FAILURE_NONE) sk_unicode_failure = (SkUnicodeFailure){SK_UNICODE_FAILURE_MEMORY, 1};");
        self.propagate_failure();
        self.write("}");
    }
    fn unwind_failure(&mut self, depth: usize) {
        let failure = self.id();
        self.write(format!("SkUnicodeFailure {failure} = sk_unicode_failure;"));
        self.cleanup_since(depth);
        self.write(format!("sk_unicode_failure = {failure};"));
    }
    fn propagate_failure(&mut self) {
        for recovery in self.recoveries.iter().rev().cloned().collect::<Vec<_>>() {
            self.write(if recovery.memory_only {
                "if (sk_unicode_failure.kind == SK_UNICODE_FAILURE_MEMORY) {"
            } else { "if (sk_unicode_failure.kind == SK_UNICODE_FAILURE_MEMORY || sk_unicode_failure.kind == SK_UNICODE_FAILURE_USER || sk_unicode_failure.kind == SK_UNICODE_FAILURE_SOURCE || sk_unicode_failure.kind == SK_UNICODE_FAILURE_CHANNEL || sk_unicode_failure.kind == SK_UNICODE_FAILURE_VISUAL || sk_unicode_failure.kind == SK_UNICODE_FAILURE_TASK_TIMEOUT || sk_unicode_failure.kind == SK_UNICODE_FAILURE_VALUE || sk_unicode_failure.kind == SK_UNICODE_FAILURE_EMPTY || sk_unicode_failure.kind == SK_UNICODE_FAILURE_FOREIGN) {" });
            self.unwind_failure(recovery.depth);
            self.write(format!("goto {}; }}", recovery.label));
        }
        if self.danger {
            self.write("if (sk_unicode_failure.kind == SK_UNICODE_FAILURE_MEMORY) sk_mem_clear_failure(sk_mem_current());");
        }
        self.unwind_failure(0);
        if self.main {
            self.write("if (sk_unicode_failure.kind == SK_UNICODE_FAILURE_TASK_WORKER) { fprintf(stderr, \"Runtime error: [SC-RT-307] task worker failed (code %lld); handle fallible operations in the task entry\\n\", (long long)sk_unicode_failure.code); return 1; }");
            self.write("if (sk_unicode_failure.kind == SK_UNICODE_FAILURE_TASK_FATAL) { fprintf(stderr, \"Runtime error: [SC-RT-301] task launch failed\\n\"); return 1; }");
            self.write("if (sk_unicode_failure.kind == SK_UNICODE_FAILURE_TASK_TIMEOUT) { fprintf(stderr, \"Runtime error: [SC-RT-306] task wait timed out\\n\"); return 1; }");
            self.write("if (sk_unicode_failure.kind == SK_UNICODE_FAILURE_VISUAL) { fprintf(stderr, \"Runtime error: [SC-RT-330] Window operation failed; use 'on error' for recovery\\n\"); return 1; }");
            self.write("if (sk_unicode_failure.kind == SK_UNICODE_FAILURE_CHANNEL_FATAL) { fprintf(stderr, \"Runtime error: [SC-RT-%lld] channel initialization failed\\n\", (long long)sk_unicode_failure.code); return 1; }");
            self.write("if (sk_unicode_failure.kind == SK_UNICODE_FAILURE_CHANNEL) { fprintf(stderr, \"Runtime error: [SC-RT-314] channel operation failed; use 'on error' for recovery\\n\"); return 1; }");
            self.write("if (sk_unicode_failure.kind == SK_UNICODE_FAILURE_BOUNDS) return 1;");
            self.write("if (sk_unicode_failure.kind == SK_UNICODE_FAILURE_PLACEMENT) sk_mem_panic(\"memory overflow in place in block\");");
            self.write("if (sk_unicode_failure.kind == SK_UNICODE_FAILURE_SOURCE) { fprintf(stderr, \"Skadi text source error [SC-RT-354]: invalid input or I/O boundary (kind %lld)\\n\", (long long)sk_unicode_failure.code); return 1; }");
            self.write("sk_mem_panic(\"Unicode carrier operation failed\");");
        } else {
            self.write("return false;");
        }
    }
    fn recovery_attempt(
        &mut self,
        statement: &Statement,
        handler: &BlockStatement,
        attempt: impl FnOnce(&mut Self) -> Result<(), String>,
    ) -> Result<(), String> {
        let previous = self.id();
        let previous_timeout = self.id();
        let failed = self.id();
        let done = self.id();
        self.write(format!("{{ SkUnicodeFailure {previous} = sk_unicode_failure; sk_unicode_failure = (SkUnicodeFailure){{0}};"));
        self.write(format!(
            "bool {previous_timeout} = sk_unicode_timed_out; sk_unicode_timed_out = false;"
        ));
        self.scopes.push(HashMap::new());
        self.cleanup.push(vec![format!(
            "sk_unicode_failure = {previous}; sk_unicode_timed_out = {previous_timeout};"
        )]);
        self.recoveries.push(Recovery {
            depth: self.cleanup.len(),
            label: failed.clone(),
            memory_only: false,
        });
        self.begin(statement);
        attempt(self)?;
        self.end();
        self.recoveries.pop();
        self.write(format!("goto {done};\n{failed}:;"));
        self.bind_error_snapshot(handler)?;
        self.write(
            "sk_mem_clear_failure(sk_mem_current()); sk_unicode_failure = (SkUnicodeFailure){0};",
        );
        self.block(&handler.statements)?;
        self.write(format!("{done}:; sk_unicode_failure = {previous}; sk_unicode_timed_out = {previous_timeout}; }}"));
        self.cleanup.pop();
        self.scopes.pop();
        Ok(())
    }
    fn temporary(&mut self) -> String {
        self.temporary_type(Type::Text, "sk_mem_current()")
    }
    fn argument(&mut self, value: &Value) -> String {
        let name = self.id();
        let guard = self.guard_read(value.ty, &value.code);
        let argument_type = if value.ty == Type::Path {
            "SkUnicodePathArgument"
        } else {
            "SkUnicodeTextArgument"
        };
        self.write(format!("{argument_type} {name} = {guard};"));
        name
    }
    fn os_path(&mut self, value: &Value) -> Result<String, String> {
        match value.ty {
            Type::Path => Ok(self.argument(value)),
            Type::Text => {
                let text = self.argument(value);
                let path = self.id();
                self.write(format!(
                    "SkUnicodePathArgument {path} = {{{text}.view.data,{text}.view.info.bytes}};"
                ));
                Ok(path)
            }
            _ => Err(self.error("non-Text/Path OS argument")),
        }
    }
    fn require_source(&mut self, operation: String, error: &str) {
        self.write(format!("if (!({operation})) {{"));
        self.write(format!("sk_unicode_failure = (SkUnicodeFailure){{{error}.kind == SK_UNICODE_TEXT_NO_MEMORY ? SK_UNICODE_FAILURE_MEMORY : SK_UNICODE_FAILURE_SOURCE, (int64_t){error}.kind}};"));
        self.propagate_failure();
        self.write("}");
    }
    fn require_channel(&mut self, operation: String) {
        let status = self.id();
        self.write(format!("int64_t {status} = {operation};"));
        self.write(format!("if ({status} != SK_CHANNEL_OK) {{ sk_unicode_timed_out = {status} == SK_CHANNEL_TIMED_OUT; sk_unicode_failure = (SkUnicodeFailure){{{status} == SK_CHANNEL_NO_MEMORY ? SK_UNICODE_FAILURE_MEMORY : SK_UNICODE_FAILURE_CHANNEL,{status}}};"));
        self.propagate_failure();
        self.write("}");
    }
    fn wait_task(&mut self, name: &str, timeout: Option<&Expression>) -> Result<Value, String> {
        let task = self.variable(name)?;
        let Type::Task(kind) = task.ty else {
            return Err(self.error("wait on non-Task binding"));
        };
        self.needs_tasks = true;
        let timeout = if let Some(timeout) = timeout {
            let value = self.expression(timeout)?;
            if value.ty != Type::Duration {
                return Err(self.error("non-Duration wait timeout"));
            }
            value.code
        } else {
            "-1".into()
        };
        self.write(format!("if (!sk_unicode_task_join({}, {timeout}, {})) {{ sk_unicode_timed_out = true; sk_unicode_failure = (SkUnicodeFailure){{SK_UNICODE_FAILURE_TASK_TIMEOUT, 0}};", task.code, if timeout == "-1" { "false" } else { "true" }));
        self.propagate_failure();
        self.write("}");
        self.write(format!("if (!({})->success) {{ sk_unicode_failure = (SkUnicodeFailure){{SK_UNICODE_FAILURE_TASK_WORKER,({})->failure.code}}; sk_unicode_task_drop(&({}));", task.code,task.code,task.code));
        self.propagate_failure();
        self.write("}");
        let ty = kind.ty();
        let code = if ty == Type::Unit {
            String::new()
        } else {
            let result = if ty.managed() {
                self.temporary_type(ty, "NULL")
            } else {
                self.id()
            };
            self.write(format!(
                "{}{} = *({}*)({})->result;",
                if ty.managed() {
                    String::new()
                } else {
                    format!("{} ", ty.c())
                },
                result,
                ty.c(),
                task.code
            ));
            if ty.managed() {
                self.write(
                    ty.reset_empty(&format!("*({}*)({})->result", ty.c(), task.code), "NULL"),
                );
            }
            result
        };
        self.write(format!("sk_unicode_task_drop(&({}));", task.code));
        Ok(Value {
            ty,
            code,
            owned: ty.managed(),
            literal: false,
        })
    }
    fn path_literal(&mut self, raw: &str) -> Result<Value, String> {
        let bytes = crate::unicode::byte_literal(raw)
            .map_err(|_| self.error("invalid Path literal escape"))?;
        if bytes.contains(&0) {
            return Err(self.error("embedded NUL in Path literal"));
        }
        if bytes.len() > self.text_limit {
            return Err(self.error("Path literal length outside the configured Int profile"));
        }
        let storage = self.id();
        let local = self.id();
        let data = bytes
            .iter()
            .map(u8::to_string)
            .chain(std::iter::once("0".into()))
            .collect::<Vec<_>>()
            .join(",");
        self.literals.push_str(&format!(
            "static const unsigned char {storage}[] = {{{data}}};\n"
        ));
        self.write(format!(
            "SkUnicodePathBinding {local} = {{{storage},{},sk_mem_current(),true}};",
            bytes.len()
        ));
        self.temps.push(format!("sk_unicode_path_drop(&{local});"));
        Ok(Value {
            ty: Type::Path,
            code: local,
            owned: true,
            literal: true,
        })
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
    fn empty_result(&mut self) {
        if self.result.owned() {
            self.write(self.result.reset_empty("*__sku_out", "sk_mem_current()"));
        } else if self.result != Type::Unit {
            self.write(format!("*__sku_out = ({}){{0}};", self.result.c()));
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
    fn visual_constructor(&mut self, name: &str, args: &[Expression]) -> Result<Value, String> {
        let mut rendered = Vec::new();
        for arg in args {
            let value = self.expression(arg)?;
            if value.ty == Type::Text {
                let argument = self.argument(&value);
                if name == "color_hex" {
                    self.write(format!("if ({argument}.view.info.bytes != 6 && {argument}.view.info.bytes != 7) sk_visual_panic(\"color_hex expects six hexadecimal digits\");"));
                }
                self.write(format!("if (memchr({argument}.view.data, 0, {argument}.view.info.bytes)) sk_visual_panic(\"visual constructor text cannot contain NUL\");"));
                rendered.push(format!("(const char*){argument}.view.data"));
            } else {
                rendered.push(value.code);
            }
        }
        let (ty, function) = match name {
            "canvas" => (Type::Canvas, "sk_canvas_create"),
            "windows.open" => (Type::Window, "sk_window_open"),
            "window.open" => (Type::Window, "sk_window_try_open"),
            "color" => (Type::Color, "sk_color"),
            "color_hex" => (Type::Color, "sk_color_hex"),
            "rect" => (Type::Rect, "sk_rect"),
            _ => return Err(self.error("visual constructor")),
        };
        let call = format!("{function}({})", rendered.join(","));
        if ty.linear() {
            let result = self.temporary_type(ty, "NULL");
            if name == "window.open" {
                let status = self.id();
                self.write(format!(
                    "int64_t {status} = {function}(&{result}, {});",
                    rendered.join(",")
                ));
                self.visual_failure(&status);
            } else {
                self.write(format!("{result} = {call};"));
            }
            Ok(Value {
                ty,
                code: result,
                owned: true,
                literal: false,
            })
        } else {
            Ok(self.scalar(ty, call))
        }
    }
    fn visual_failure(&mut self, status: &str) {
        self.write(format!("if ({status} != 0) {{ sk_unicode_failure = (SkUnicodeFailure){{SK_UNICODE_FAILURE_VISUAL, {status}}};"));
        self.propagate_failure();
        self.write("}");
    }
    fn window_run(&mut self, args: &[Expression]) -> Result<Value, String> {
        let Expression::VariableReference(name) = &args[3] else {
            return Err(self.error("window.run drawing function"));
        };
        let function = self
            .functions
            .get(name)
            .cloned()
            .ok_or_else(|| self.error("window.run drawing function"))?;
        self.needs_window_run = true;
        self.needs_tasks = true;
        let title = self.expression(&args[0])?;
        let title = self.argument(&title);
        self.write(format!("if (memchr({title}.view.data, 0, {title}.view.info.bytes)) sk_visual_panic(\"window title cannot contain NUL\");"));
        let width = self.expression(&args[1])?;
        let height = self.expression(&args[2])?;
        let result = self.id();
        let status = self.id();
        self.write(format!("SkInt {result} = 0; int64_t {status} = sk_window_run((const char*){title}.view.data, {}, {}, {}, &{result});",
            width.code, height.code, function.code));
        self.write(format!("if ({status}) {{"));
        self.propagate_failure();
        self.write("}");
        Ok(Value {
            ty: Type::Int,
            code: result,
            owned: false,
            literal: false,
        })
    }

    fn visual_method(&mut self, name: &str, args: &[Expression]) -> Result<Value, String> {
        let (base, method) = name.rsplit_once('.').unwrap();
        let receiver = self.place(base)?;
        let mut rendered = vec![format!("&({})", receiver.code)];
        let (result, function) = if receiver.ty == Type::Canvas {
            match method {
                "draw_image" => {
                    self.needs_canvas_image = true;
                    let [Expression::ViewBorrow(image), ..] = args else {
                        return Err(self.error("draw_image without view Image"));
                    };
                    let image = self.place(image)?;
                    let region = if args.len() == 6 {
                        let region = self.expression_as(&args[1], Some(Type::Rect))?;
                        // Materialize even if the caller supplied a field or a literal.
                        let region = self.scalar(Type::Rect, region.code);
                        format!("&{}", region.code)
                    } else {
                        "NULL".into()
                    };
                    let start = if args.len() == 6 { 2 } else { 1 };
                    let dest = self.expression_as(&args[start], Some(Type::Rect))?;
                    let (angle, pivot) = if args.len() >= 4 {
                        (
                            self.expression(&args[start + 1])?.code,
                            self.expression_as(&args[start + 2], Some(Type::Vec2))?.code,
                        )
                    } else {
                        ("0.0f".into(), "(Vec2){0.5f,0.5f}".into())
                    };
                    let filter = if matches!(args.len(), 3 | 5 | 6) {
                        self.expression(args.last().unwrap())?.code
                    } else {
                        "SK_IMAGE_NEAREST".into()
                    };
                    rendered.extend([
                        format!("&({})", image.code),
                        region,
                        dest.code,
                        angle,
                        pivot,
                        filter,
                    ]);
                    (Type::Int, "sk_unicode_canvas_draw_image")
                }
                "text" | "measure_text" => {
                    self.needs_canvas_text = true;
                    let index = usize::from(method == "text");
                    if index == 1 {
                        let position = self.expression_as(&args[0], Some(Type::Vec2))?;
                        rendered.push(position.code);
                    }
                    let text = self.expression(&args[index])?;
                    if text.ty != Type::Text {
                        return Err(self.error("non-Text Canvas text"));
                    }
                    let argument = self.argument(&text);
                    rendered.push(format!("sk_canvas_unicode_text_argument({argument})"));
                    if method == "text" {
                        let color = self.expression_as(&args[2], Some(Type::Color))?;
                        rendered.push(color.code);
                    }
                    let scale_index = if method == "text" { 3 } else { 1 };
                    rendered.push(if let Some(scale) = args.get(scale_index) {
                        self.expression(scale)?.code
                    } else {
                        "1".into()
                    });
                    if method == "text" {
                        (Type::Int, "sk_canvas_text")
                    } else {
                        (Type::Vec2, "sk_canvas_measure_text")
                    }
                }
                _ => {
                    for (index, arg) in args.iter().enumerate() {
                        let expected = match (method, index) {
                            ("pixel" | "line" | "circle" | "fill_circle", 0) | ("line", 1) => {
                                Some(Type::Vec2)
                            }
                            ("rect" | "fill_rect", 0) => Some(Type::Rect),
                            ("clear", 0)
                            | ("pixel" | "rect" | "fill_rect", 1)
                            | ("line" | "circle" | "fill_circle", 2) => Some(Type::Color),
                            _ => None,
                        };
                        rendered.push(self.expression_as(arg, expected)?.code);
                    }
                    (
                        Type::Int,
                        match method {
                            "clear" => "sk_canvas_clear",
                            "pixel" => "sk_canvas_pixel",
                            "line" => "sk_canvas_line",
                            "rect" => "sk_canvas_rect",
                            "fill_rect" => "sk_canvas_fill_rect",
                            "circle" => "sk_canvas_circle",
                            "fill_circle" => "sk_canvas_fill_circle",
                            "checksum" => "sk_canvas_checksum",
                            _ => return Err(self.error("Canvas method")),
                        },
                    )
                }
            }
        } else {
            match method {
                "get_framebuffer" => {
                    self.needs_window_run = true;
                    self.needs_tasks = true;
                    let frame = self.temporary_type(Type::Canvas, "NULL");
                    let status = self.id();
                    self.write(format!(
                        "int64_t {status} = sk_window_get_framebuffer(&({}), &{frame});",
                        receiver.code
                    ));
                    self.visual_failure(&status);
                    return Ok(Value {
                        ty: Type::Canvas,
                        code: frame,
                        owned: true,
                        literal: false,
                    });
                }
                "presented_frames" => {
                    self.needs_window_run = true;
                    self.needs_tasks = true;
                    (Type::Fixed(Integer::I64), "sk_window_presented_frames")
                }
                "publish" => {
                    self.needs_window_run = true;
                    self.needs_tasks = true;
                    let frame = self.expression(&args[0])?;
                    let status = self.scalar(
                        Type::Int,
                        format!("sk_window_publish(&({}), &({}))", receiver.code, frame.code),
                    );
                    self.visual_failure(&status.code);
                    return Ok(status);
                }
                "present" | "show" => {
                    let [Expression::EditBorrow(canvas)] = args else {
                        return Err(self.error("present without edit Canvas"));
                    };
                    rendered.push(format!("&({})", self.variable(canvas)?.code));
                    (Type::Int, "sk_window_present")
                }
                "is_open" => (Type::Bool, "sk_window_is_open"),
                "close" => (Type::Int, "sk_window_close"),
                _ => return Err(self.error("Window method")),
            }
        };
        let value = self.scalar(result, format!("{function}({})", rendered.join(",")));
        if receiver.ty == Type::Window && matches!(method, "present" | "show" | "close") {
            self.visual_failure(&value.code);
        }
        Ok(value)
    }
    fn expression(&mut self, expression: &Expression) -> Result<Value, String> {
        self.expression_as(expression, None)
    }
    fn expression_as(
        &mut self,
        expression: &Expression,
        expected: Option<Type>,
    ) -> Result<Value, String> {
        let value = self.expression_inner(expression, expected, false)?;
        Ok(self.numeric_coerce(value, expected))
    }
    // An immediate read may use the slot directly; an escaping value owns a snapshot.
    fn expression_read(&mut self, expression: &Expression) -> Result<Value, String> {
        self.expression_inner(expression, None, true)
    }
    fn expression_inner(
        &mut self,
        expression: &Expression,
        expected: Option<Type>,
        read_index: bool,
    ) -> Result<Value, String> {
        if self.interrupt_context
            && let Expression::Call { name, args } = expression
            && let Some(value) = self.interrupt_call(name, args)?
        {
            return Ok(value);
        }
        if let Some(Type::Fixed(kind)) = expected
            && let Some(value) = super::numeric_support::signed_integer_literal(expression)
        {
            return Ok(self.scalar(
                Type::Fixed(kind),
                format!(
                    "(({}){})",
                    kind.c(),
                    super::numeric_support::emit_integer_literal(value)
                ),
            ));
        }
        if matches!(expression, Expression::BinaryOp { op, .. } if op == "neg")
            && let Some(value) = super::numeric_support::signed_integer_literal(expression)
        {
            return Ok(self.scalar(
                Type::Int,
                format!(
                    "((SkInt){})",
                    super::numeric_support::emit_integer_literal(value)
                ),
            ));
        }
        match expression {
            Expression::RunTask { call_name, args } => {
                let entry = self
                    .task_entries
                    .get(call_name)
                    .cloned()
                    .ok_or_else(|| self.error("unsupported task entry"))?;
                self.needs_tasks = true;
                if expected.is_some_and(|ty| ty != entry.task_type) {
                    return Err(self.error("Task result mismatch"));
                }
                let task = self.temporary_type(entry.task_type, "NULL");
                if self.options.target == CTarget::EspIdf
                    && self.options.embedded.allocation == super::RuntimeAllocation::Static
                {
                    let storage = self.id();
                    let slot = self.id();
                    self.write(format!("static {} {storage}; static SkUnicodeStaticSlot {slot} = SK_UNICODE_STATIC_SLOT_INITIALIZER; {task} = sk_unicode_task_allocate_static(&{slot},&{storage},sizeof({storage}),{});",entry.context,entry.release));
                } else {
                    self.write(format!(
                        "{task} = sk_unicode_task_allocate(sizeof({}), {});",
                        entry.context, entry.release
                    ));
                }
                self.write(format!("if (!{task}) {{ sk_unicode_failure = (SkUnicodeFailure){{SK_UNICODE_FAILURE_TASK_FATAL,301}};"));
                self.propagate_failure();
                self.write("}");
                let context = self.id();
                self.write(format!(
                    "{} *{context} = ({}*){task};",
                    entry.context, entry.context
                ));
                for (index, (ty, arg)) in entry.params.iter().zip(args).enumerate() {
                    if ty.channel_payload().is_some()
                        && !matches!(arg, Expression::VariableReference(_))
                    {
                        return Err(self.error("task channel capture requires a named binding"));
                    }
                    let value = self.expression_as(arg, Some(*ty))?;
                    if value.ty != *ty {
                        return Err(self.error("task capture type"));
                    }
                    let target = format!("{context}->arg_{index}");
                    if ty.managed() {
                        // A task owns an independent heap capture, never a caller frame's borrow.
                        self.assign_fresh(&target, &value, value.owned);
                    } else if ty.channel_payload().is_some() {
                        self.require(format!("sk_channel_retain({})", value.code));
                        self.write(format!("{target} = {};", value.code));
                    } else {
                        self.write(format!("{target} = {};", value.code));
                    }
                }
                if entry.result != Type::Unit {
                    self.write(format!("{task}->result = &{context}->result;"));
                }
                self.write(format!("if (!sk_task_start(&{task}->native, {}, {context})) {{ sk_unicode_failure = (SkUnicodeFailure){{SK_UNICODE_FAILURE_TASK_FATAL,301}};",entry.worker));
                self.propagate_failure();
                self.write("}");
                Ok(Value {
                    ty: entry.task_type,
                    code: task,
                    owned: true,
                    literal: false,
                })
            }
            Expression::WaitTask { task_name, timeout } => {
                self.wait_task(task_name, timeout.as_deref())
            }
            Expression::Call { name, args } if name == "__task_wait_for" => {
                let [Expression::VariableReference(task), timeout] = args.as_slice() else {
                    return Err(self.error("timed wait arguments"));
                };
                self.wait_task(task, Some(timeout))
            }
            Expression::Stopping => {
                self.needs_tasks = true;
                Ok(self.scalar(Type::Bool, "sk_task_is_stopping()".into()))
            }
            Expression::LiteralString(raw) if expected == Some(Type::Path) => {
                self.path_literal(raw)
            }
            Expression::LiteralString(raw) if expected == Some(Type::Symbol) => {
                let scalar = crate::unicode::scalar_literal(raw)
                    .map_err(|error| self.error(format!("invalid Symbol literal ({error:?})")))?;
                Ok(self.scalar(Type::Symbol, format!("UINT32_C({})", scalar.code())))
            }
            Expression::LiteralChar(value) => {
                Ok(self.scalar(Type::Char, format!("UINT8_C({})", *value as u32)))
            }
            Expression::LiteralString(raw) => self.literal(raw),
            Expression::LiteralInt(value) => {
                Ok(self.scalar(Type::Int, format!("((SkInt){value})")))
            }
            Expression::LiteralFloat(value) => {
                if expected == Some(Type::F64) {
                    Ok(self.scalar(Type::F64, format!("{value:.17e}")))
                } else {
                    Ok(self.scalar(Type::Float, format!("{value:.9e}f")))
                }
            }
            Expression::LiteralAngle { radians, .. } => {
                Ok(self.scalar(Type::Angle, format!("{radians:.9e}f")))
            }
            Expression::LiteralBool(value) => Ok(self.scalar(Type::Bool, value.to_string())),
            Expression::LiteralDuration { nanoseconds, .. } => Ok(self.scalar(
                Type::Duration,
                if *nanoseconds == i64::MIN {
                    "INT64_MIN".into()
                } else {
                    format!("((int64_t){nanoseconds})")
                },
            )),
            Expression::LiteralByteSize { bytes, .. } => Ok(self.scalar(
                Type::ByteSize,
                super::numeric_support::emit_integer_literal(i128::from(*bytes)),
            )),
            Expression::TimedOut => Ok(self.scalar(Type::Bool, "sk_unicode_timed_out".into())),
            Expression::VariableReference(name) => {
                if let Some(value) = self.numeric_constant(name) {
                    return Ok(value);
                }
                let variable = self.place(name)?;
                if variable.ty.owned() {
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
            Expression::FieldAccess { base, field } => {
                let value = self.expression(base)?;
                let variable = Variable {
                    ty: value.ty,
                    code: value.code,
                    external: false,
                };
                let member = self.member_value(variable, field)?;
                if member.ty.managed() {
                    return Err(self.error("owning field on a temporary result"));
                }
                Ok(self.scalar(member.ty, member.code))
            }
            Expression::MemberAccess { base, field } => {
                if base == "ErrorReason" {
                    let code = crate::error_reasons::index(field)
                        .ok_or_else(|| self.error("unknown ErrorReason variant"))?;
                    return Ok(self.scalar(Type::ErrorReason, code.to_string()));
                }
                if let Some(value) = super::c::input_constant_value(base, field) {
                    return Ok(self.scalar(
                        if base == "Key" {
                            Type::Key
                        } else {
                            Type::MouseButton
                        },
                        format!("INT64_C({value})"),
                    ));
                }
                if let Some(id) = self
                    .nominals
                    .iter()
                    .position(|nominal| nominal.name == *base)
                    && let Some((_, value)) = self.nominals[id]
                        .variants
                        .iter()
                        .find(|(name, _)| name == field)
                {
                    return Ok(
                        self.scalar(Type::Nominal(id), super::unicode_nominals::literal(*value))
                    );
                }
                if base == "Color" {
                    return Ok(self.scalar(Type::Color, format!("Color_{field}")));
                }
                if base == "ImageFilter" && matches!(field.as_str(), "Nearest" | "Linear") {
                    return Ok(
                        self.scalar(Type::ImageFilter, i32::from(field == "Linear").to_string())
                    );
                }
                if base == "FileMode"
                    && matches!(field.as_str(), "Read" | "Write" | "Append" | "ReadWrite")
                {
                    return Ok(self.scalar(Type::FileMode, format!("FileMode_{field}")));
                }
                let variable = self.member(base, field)?;
                if variable.ty.managed() {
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
            Expression::ListLiteral(items) => {
                let mut first = if expected.is_none() {
                    items
                        .first()
                        .map(|item| self.expression(item))
                        .transpose()?
                } else {
                    None
                };
                let ty = if let Some(expected) = expected {
                    expected
                } else {
                    super::unicode_aggregate_lists::list_of(
                        first.as_ref().map_or(Type::Text, |value| value.ty),
                        &mut self.aggregate_lists,
                    )
                    .map_err(|error| self.error(error))?
                };
                let Some(element) = self.element(ty) else {
                    return Err(self.error("unsupported List literal type"));
                };
                let result = self.temporary_type(ty, "sk_mem_current()");
                self.require(format!(
                    "{}(&{result}, {}, NULL)",
                    ty.helper("reserve"),
                    items.len()
                ));
                for item in items {
                    let value = if let Some(first) = first.take() {
                        first
                    } else {
                        self.expression_as(item, Some(element))?
                    };
                    if value.ty != element {
                        return Err(self.error("List element type"));
                    }
                    self.require(format!(
                        "{}(&{result}, {}, NULL)",
                        ty.helper(if matches!(ty, Type::AggregateList(_)) && value.owned {
                            "push_take"
                        } else {
                            "push"
                        }),
                        ty.slot_source(&value.code)
                    ));
                }
                Ok(Value {
                    ty,
                    code: result,
                    owned: true,
                    literal: false,
                })
            }
            Expression::StructConstruction { fields }
                if matches!(
                    expected,
                    Some(Type::Vec2 | Type::Vec3 | Type::Vec4 | Type::Rect | Type::Color)
                ) =>
            {
                let ty = expected.unwrap();
                let mut names = fields.keys().collect::<Vec<_>>();
                names.sort();
                let mut components = Vec::new();
                for name in names {
                    let value = self.expression(&fields[name])?;
                    components.push(format!(".{name} = {}", value.code));
                }
                Ok(self.scalar(ty, format!("({}){{{}}}", ty.c(), components.join(","))))
            }
            Expression::StructConstruction { fields } => {
                let Some(ty @ (Type::Record(id) | Type::ExternalRecord(id))) = expected else {
                    return Err(self.error("record constructor without expected type"));
                };
                let result = if ty.managed() {
                    self.temporary_type(ty, "sk_mem_current()")
                } else {
                    let result = self.id();
                    self.write(format!("{} {result} = {{0}};", ty.c()));
                    result
                };
                self.construct_record_fields(&result, id, fields)?;
                Ok(Value {
                    ty,
                    code: result,
                    owned: ty.managed(),
                    literal: false,
                })
            }
            Expression::Index { base, index } => {
                let base = if expression_is_readonly(index) {
                    self.expression_read(base)?
                } else {
                    self.expression(base)?
                };
                if base.ty == Type::Text {
                    let argument = if matches!(
                        index.as_ref(),
                        Expression::LiteralInt(_) | Expression::VariableReference(_)
                    ) {
                        // These indices cannot rebind the owner before scalar extraction.
                        let argument = self.id();
                        self.write(format!(
                            "SkUnicodeTextArgument {argument} = sk_unicode_argument(({}).value);",
                            base.code
                        ));
                        argument
                    } else {
                        self.argument(&base)
                    };
                    let index = self.expression(index)?;
                    if !index.ty.integer() {
                        return Err(self.error("non-Int Text index"));
                    }
                    let result = self.scalar(Type::Symbol, "0".into());
                    self.write(format!(
                        "if (!{}(&{argument}.view, {}, &{}, NULL, NULL)) {{",
                        if index.ty.numeric_unsigned() {
                            "sk_utf8_at"
                        } else {
                            "sk_utf8_at_signed"
                        },
                        index.code,
                        result.code
                    ));
                    let (format, cast) = if index.ty.numeric_unsigned() {
                        ("%llu", "unsigned long long")
                    } else {
                        ("%lld", "long long")
                    };
                    self.write(format!("fprintf(stderr, \"Skadi Text runtime error [SC-RT-355]: index {format} is outside scalar length %llu\\n\", ({cast}){}, (unsigned long long){argument}.view.info.scalars);", index.code));
                    self.write(
                        "sk_unicode_failure = (SkUnicodeFailure){SK_UNICODE_FAILURE_BOUNDS, 0};",
                    );
                    self.propagate_failure();
                    self.write("}");
                    return Ok(result);
                }
                let element = self
                    .element(base.ty)
                    .ok_or_else(|| self.error("non-List index"))?;
                let index = self.expression(index)?;
                if !index.ty.integer() {
                    return Err(self.error("non-Int List index"));
                }
                self.list_bounds(&base.code, &index.code, index.ty.numeric_unsigned());
                if matches!(base.ty, Type::AggregateList(_)) {
                    if read_index {
                        return Ok(Value {
                            ty: element,
                            code: format!("({}).data[{}]", base.code, index.code),
                            owned: false,
                            literal: false,
                        });
                    }
                    let result = self.temporary_type(element, "sk_mem_current()");
                    let value = Value {
                        ty: element,
                        code: format!("({}).data[{}]", base.code, index.code),
                        owned: false,
                        literal: false,
                    };
                    self.assign_fresh(&result, &value, false);
                    return Ok(Value {
                        ty: element,
                        code: result,
                        owned: true,
                        literal: false,
                    });
                }
                if matches!(
                    base.ty,
                    Type::PodList(_) | Type::NominalList(_) | Type::ExternalRecordList(_)
                ) {
                    return Ok(
                        self.scalar(element, format!("({}).data[{}]", base.code, index.code))
                    );
                }
                let result = self.id();
                if element == Type::Text {
                    self.write(format!("SkUnicodeTextBinding {result} = {{{{({}).data[{}].block}},({}).region,true}};",base.code,index.code,base.code));
                } else {
                    self.write(format!("SkUnicodePathBinding {result} = {{({}).data[{}].data,({}).data[{}].bytes,({}).region,true}};",base.code,index.code,base.code,index.code,base.code));
                }
                self.temps
                    .push(format!("{}(&{result});", element.helper("drop")));
                let value = Value {
                    ty: element,
                    code: result,
                    owned: false,
                    literal: false,
                };
                self.argument(&value);
                Ok(value)
            }
            Expression::Call { name, args } if name == "split" && args.len() == 2 => {
                let text = self.expression(&args[0])?;
                if text.ty != Type::Text {
                    return Err(self.error("non-Text split operand"));
                }
                let text = self.argument(&text);
                let separator = self.expression(&args[1])?;
                if separator.ty != Type::Text {
                    return Err(self.error("non-Text split separator"));
                }
                let separator = self.argument(&separator);
                let result = self.temporary_type(Type::TextList, "sk_mem_current()");
                let error = self.id();
                self.write(format!("SkUnicodeTextError {error} = {{0}};"));
                self.require_source(
                    format!("sk_unicode_split(&{result}, {text}, {separator}, &{error})"),
                    &error,
                );
                Ok(Value {
                    ty: Type::TextList,
                    code: result,
                    owned: true,
                    literal: false,
                })
            }
            Expression::Call { name, args } if name == "args" && args.is_empty() => {
                self.needs_args = true;
                let result = self.temporary_type(Type::TextList, "sk_mem_current()");
                let error = self.id();
                self.write(format!("SkUnicodeTextError {error} = {{0}};"));
                self.require_source(format!("sk_unicode_arguments(&{result},&{error})"), &error);
                Ok(Value {
                    ty: Type::TextList,
                    code: result,
                    owned: true,
                    literal: false,
                })
            }
            Expression::Call { name, args }
                if matches!(
                    name.as_str(),
                    "fs.working_directory" | "fs.executable_directory"
                ) && args.is_empty() =>
            {
                let result = self.temporary_type(Type::Path, "sk_mem_current()");
                let error = self.id();
                self.write(format!("SkUnicodeTextError {error} = {{0}};"));
                let helper = if name == "fs.working_directory" {
                    "sk_unicode_fs_working_directory"
                } else {
                    "sk_unicode_fs_executable_directory"
                };
                self.require_source(format!("{helper}(&{result},&{error})"), &error);
                Ok(Value {
                    ty: Type::Path,
                    code: result,
                    owned: true,
                    literal: false,
                })
            }
            Expression::Call { name, args } if name == "fs.list" && args.len() == 1 => {
                let value = self.expression(&args[0])?;
                let directory = self.os_path(&value)?;
                let result = self.temporary_type(Type::PathList, "sk_mem_current()");
                let error = self.id();
                self.write(format!("SkUnicodeTextError {error} = {{0}};"));
                self.require_source(
                    format!("sk_unicode_fs_list({directory},&{result},&{error})"),
                    &error,
                );
                Ok(Value {
                    ty: Type::PathList,
                    code: result,
                    owned: true,
                    literal: false,
                })
            }
            Expression::Call { name, args } if name == "fs.is_dir" && args.len() == 1 => {
                let value = self.expression(&args[0])?;
                let path = self.os_path(&value)?;
                let error = self.id();
                self.write(format!("SkUnicodeTextError {error} = {{0}};"));
                let result =
                    self.scalar(Type::Bool, format!("sk_unicode_fs_is_dir({path},&{error})"));
                self.require_source(format!("{error}.kind == SK_UNICODE_TEXT_OK"), &error);
                Ok(result)
            }
            Expression::Call { name, args } if name == "fs.join" && args.len() == 2 => {
                let left = self.expression(&args[0])?;
                let left = self.os_path(&left)?;
                let right = self.expression(&args[1])?;
                let right = self.os_path(&right)?;
                let result = self.temporary_type(Type::Path, "sk_mem_current()");
                let error = self.id();
                self.write(format!("SkUnicodeTextError {error} = {{0}};"));
                self.require_source(
                    format!("sk_unicode_path_join(&{result},{left},{right},&{error})"),
                    &error,
                );
                Ok(Value {
                    ty: Type::Path,
                    code: result,
                    owned: true,
                    literal: false,
                })
            }
            Expression::Call { name, args }
                if matches!(name.as_str(), "read" | "input") && args.len() == 1 =>
            {
                let value = self.expression(&args[0])?;
                let argument = if name == "read" {
                    self.os_path(&value)?
                } else {
                    if value.ty != Type::Text {
                        return Err(self.error("non-Text input prompt"));
                    }
                    self.argument(&value)
                };
                let result = self.temporary();
                let error = self.id();
                self.write(format!("SkUnicodeTextError {error} = {{0}};"));
                self.require_source(
                    format!(
                        "{}({argument}, &{result}, &{error})",
                        if name == "read" {
                            "sk_unicode_read_path"
                        } else {
                            "sk_unicode_input"
                        }
                    ),
                    &error,
                );
                Ok(Value {
                    ty: Type::Text,
                    code: result,
                    owned: true,
                    literal: false,
                })
            }
            Expression::Call { name, args } if name == "write" && args.len() == 2 => {
                let path = self.expression(&args[0])?;
                let path = self.os_path(&path)?;
                let text = self.expression(&args[1])?;
                if text.ty != Type::Text {
                    return Err(self.error("non-Text file payload"));
                }
                let text = self.argument(&text);
                let error = self.id();
                self.write(format!("SkUnicodeTextError {error} = {{0}};"));
                self.require_source(
                    format!("sk_unicode_write_path({path},{text},&{error})"),
                    &error,
                );
                Ok(Value {
                    ty: Type::Unit,
                    code: "0".into(),
                    owned: false,
                    literal: false,
                })
            }
            Expression::Move(name) => {
                let variable = self.variable(name)?;
                if !variable.ty.linear() || variable.external {
                    return Err(self.error("move of a non-owning resource binding"));
                }
                let ty = variable.ty;
                let result = self.temporary_type(ty, "NULL");
                let value = Value {
                    ty,
                    code: variable.code,
                    owned: true,
                    literal: false,
                };
                self.assign_managed(&result, &value, true);
                Ok(Value {
                    ty,
                    code: result,
                    owned: true,
                    literal: false,
                })
            }
            Expression::Call { name, args } if name == "window.run" => self.window_run(args),
            Expression::Call { name, args }
                if matches!(
                    name.as_str(),
                    "canvas" | "windows.open" | "window.open" | "color" | "color_hex" | "rect"
                ) =>
            {
                self.visual_constructor(name, args)
            }
            Expression::Call { name, args }
                if name.rsplit_once('.').is_some_and(|(base, _)| {
                    self.place(base)
                        .is_ok_and(|v| matches!(v.ty, Type::Canvas | Type::Window))
                }) =>
            {
                self.visual_method(name, args)
            }
            Expression::Call { name, args } if name == "channel" && args.len() == 1 => {
                if expected != Some(Type::ChannelText) {
                    return self.typed_channel_create(expected, &args[0]);
                }
                if expected != Some(Type::ChannelText) {
                    return Err(self.error("channel payload type outside Text"));
                }
                self.needs_channels = true;
                let capacity = self.expression(&args[0])?;
                if !capacity.ty.integer() {
                    return Err(self.error("non-Int channel capacity"));
                }
                // Reject an oversized unsigned capacity before crossing the int64_t ABI.
                let capacity = if capacity.ty.numeric_unsigned() {
                    format!(
                        "({0} > INT64_MAX ? INT64_C(-1) : (int64_t){0})",
                        capacity.code
                    )
                } else {
                    capacity.code
                };
                let result = self.temporary_type(Type::ChannelText, "NULL");
                let code = self.id();
                self.write(format!(
                    "int {code} = 0; {result} = sk_unicode_channel_create({},&{code});",
                    capacity
                ));
                self.write(format!("if (!{result}) {{ sk_unicode_failure = (SkUnicodeFailure){{SK_UNICODE_FAILURE_CHANNEL_FATAL,{code}}};"));
                self.propagate_failure();
                self.write("}");
                Ok(Value {
                    ty: Type::ChannelText,
                    code: result,
                    owned: true,
                    literal: false,
                })
            }
            Expression::Call { name, args }
                if name.split_once('.').is_some_and(|(base, _)| {
                    self.variable(base)
                        .is_ok_and(|v| v.ty.channel_payload().is_some())
                }) =>
            {
                self.needs_channels = true;
                let (base, method) = name.split_once('.').unwrap();
                let channel = self.variable(base)?;
                if channel.ty != Type::ChannelText {
                    return self.typed_channel_method(channel, method, args);
                }
                match (method, args.as_slice()) {
                    ("close", []) => {
                        Ok(self.scalar(Type::Bool, format!("sk_channel_close({})", channel.code)))
                    }
                    ("send" | "try_send" | "send_for", [text, ..]) => {
                        let text = self.expression(text)?;
                        if text.ty != Type::Text {
                            return Err(self.error("non-Text channel payload"));
                        }
                        let text = self.argument(&text);
                        if method == "try_send" {
                            return Ok(self.scalar(
                                Type::Bool,
                                format!(
                                    "sk_channel_try_send_unicode_text({},(SkUnicodeText){{{text}.block}})",
                                    channel.code
                                ),
                            ));
                        }
                        let timeout = if method == "send_for" {
                            let timeout = self.expression(&args[1])?;
                            if timeout.ty != Type::Duration {
                                return Err(self.error("non-Duration channel timeout"));
                            }
                            format!("{} < 0 ? 0 : {}", timeout.code, timeout.code)
                        } else {
                            "-1".into()
                        };
                        self.require_channel(format!(
                            "sk_channel_send_for_unicode_text({},(SkUnicodeText){{{text}.block}},{timeout})",
                            channel.code
                        ));
                        Ok(Value {
                            ty: Type::Unit,
                            code: String::new(),
                            owned: false,
                            literal: false,
                        })
                    }
                    ("receive" | "receive_for", _) => {
                        let timeout = if method == "receive_for" {
                            let timeout = self.expression(&args[0])?;
                            if timeout.ty != Type::Duration {
                                return Err(self.error("non-Duration channel timeout"));
                            }
                            format!("{} < 0 ? 0 : {}", timeout.code, timeout.code)
                        } else {
                            "-1".into()
                        };
                        let result = self.temporary();
                        self.require_channel(format!(
                            "sk_channel_receive_unicode_text({},&{result},{timeout})",
                            channel.code
                        ));
                        Ok(Value {
                            ty: Type::Text,
                            code: result,
                            owned: true,
                            literal: false,
                        })
                    }
                    _ => Err(self.error("Channel(Text) method/arity")),
                }
            }
            Expression::Call { name, args } if name == "images.load_rgba8" && args.len() == 3 => {
                self.needs_canvas_image = true;
                let path = self.expression(&args[0])?;
                let path = self.os_path(&path)?;
                let width = self.expression(&args[1])?;
                let height = self.expression(&args[2])?;
                let result = self.temporary_type(Type::Image, "NULL");
                let error = self.id();
                self.write(format!("SkUnicodeTextError {error} = {{0}};"));
                self.require_source(
                    format!(
                        "sk_unicode_image_load_rgba8({path},{},{},&{result},&{error})",
                        width.code, height.code
                    ),
                    &error,
                );
                Ok(Value {
                    ty: Type::Image,
                    code: result,
                    owned: true,
                    literal: false,
                })
            }
            Expression::Call { name, args } if name == "images.load_png" && args.len() == 1 => {
                self.needs_canvas_image = true;
                self.needs_png_decoder = true;
                let path = self.expression(&args[0])?;
                let path = self.os_path(&path)?;
                let result = self.temporary_type(Type::Image, "NULL");
                let error = self.id();
                self.write(format!("SkUnicodeTextError {error} = {{0}};"));
                self.require_source(
                    format!("sk_unicode_image_load_png({path},&{result},&{error})"),
                    &error,
                );
                Ok(Value {
                    ty: Type::Image,
                    code: result,
                    owned: true,
                    literal: false,
                })
            }
            Expression::Call { name, args } if name == "fs.open" && args.len() == 2 => {
                let path = self.expression(&args[0])?;
                let path = self.os_path(&path)?;
                let mode = self.expression(&args[1])?;
                if mode.ty != Type::FileMode {
                    return Err(self.error("non-FileMode open mode"));
                }
                let result = self.temporary_type(Type::File, "NULL");
                let error = self.id();
                self.write(format!("SkUnicodeTextError {error} = {{0}};"));
                self.require_source(
                    format!(
                        "sk_unicode_file_open({path},{},&{result},&{error})",
                        mode.code
                    ),
                    &error,
                );
                Ok(Value {
                    ty: Type::File,
                    code: result,
                    owned: true,
                    literal: false,
                })
            }
            Expression::Call { name, args }
                if name.split_once('.').is_some_and(|(base, _)| {
                    self.variable(base).is_ok_and(|v| v.ty == Type::File)
                }) =>
            {
                let (base, method) = name.split_once('.').unwrap();
                let file = self.variable(base)?;
                let error = self.id();
                self.write(format!("SkUnicodeTextError {error} = {{0}};"));
                match (method, args.as_slice()) {
                    ("read_all", []) => {
                        let result = self.temporary();
                        self.require_source(
                            format!(
                                "sk_unicode_file_read_all(&({}),&{result},&{error})",
                                file.code
                            ),
                            &error,
                        );
                        Ok(Value {
                            ty: Type::Text,
                            code: result,
                            owned: true,
                            literal: false,
                        })
                    }
                    ("write", [text]) => {
                        let text = self.expression(text)?;
                        if text.ty != Type::Text {
                            return Err(self.error("non-Text File.write payload"));
                        }
                        let text = self.argument(&text);
                        self.require_source(
                            format!("sk_unicode_file_write(&({}),{text},&{error})", file.code),
                            &error,
                        );
                        Ok(Value {
                            ty: Type::Unit,
                            code: String::new(),
                            owned: false,
                            literal: false,
                        })
                    }
                    ("close", []) => {
                        self.require_source(
                            format!("sk_unicode_file_close(&({}),&{error})", file.code),
                            &error,
                        );
                        Ok(Value {
                            ty: Type::Unit,
                            code: String::new(),
                            owned: false,
                            literal: false,
                        })
                    }
                    _ => Err(self.error("File method/arity")),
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
            Expression::Call { name, args }
                if matches!(name.as_str(), "find" | "contains") && args.len() == 2 =>
            {
                let text = self.expression(&args[0])?;
                if text.ty != Type::Text {
                    return Err(self.error("non-Text search operand"));
                }
                let text = self.argument(&text);
                let needle = self.expression(&args[1])?;
                if needle.ty != Type::Text {
                    return Err(self.error("non-Text search needle"));
                }
                let needle = self.argument(&needle);
                Ok(self.scalar(
                    if name == "find" {
                        Type::Int
                    } else {
                        Type::Bool
                    },
                    format!("sk_unicode_{name}({text}, {needle})"),
                ))
            }
            Expression::Call { name, args } if name == "slice" && args.len() == 3 => {
                let text = self.expression(&args[0])?;
                if text.ty != Type::Text {
                    return Err(self.error("non-Text slice operand"));
                }
                let argument = self.argument(&text);
                let start = self.expression(&args[1])?;
                let end = self.expression(&args[2])?;
                if !start.ty.integer() || !end.ty.integer() {
                    return Err(self.error("non-Int slice bounds"));
                }
                let result = self.temporary();
                self.require(format!("sk_unicode_binding_slice(&{result}, {argument}, {}({}), {}({}), SIZE_MAX, NULL)", if start.ty.numeric_unsigned(){"sk_utf8_bound_unsigned"}else{"sk_utf8_bound_signed"},start.code, if end.ty.numeric_unsigned(){"sk_utf8_bound_unsigned"}else{"sk_utf8_bound_signed"},end.code));
                Ok(Value {
                    ty: Type::Text,
                    code: result,
                    owned: true,
                    literal: false,
                })
            }
            Expression::Call { name, args }
                if matches!(name.as_str(), "len" | "byte_len") && args.len() == 1 =>
            {
                let value = self.expression_read(&args[0])?;
                if value.ty == Type::Path {
                    return Ok(self.scalar(Type::Int, format!("(SkInt)({}).bytes", value.code)));
                }
                if self.element(value.ty).is_some() {
                    return Ok(self.scalar(Type::Int, format!("(SkInt)({}).length", value.code)));
                }
                if value.ty != Type::Text {
                    return Err(self.error("non-Text len operand"));
                }
                // Metadata is consumed immediately; no later operand can rebind it.
                let block = format!("({}).value.block", value.code);
                Ok(self.scalar(
                    Type::Int,
                    format!(
                        "(SkInt)({block} ? {block}->info.{} : 0)",
                        if name == "byte_len" {
                            "bytes"
                        } else {
                            "scalars"
                        }
                    ),
                ))
            }
            Expression::Call { name, args } if name == "output" => {
                let esp_output = self.options.target == CTarget::EspIdf;
                let prepared = if esp_output {
                    if args.iter().any(|arg| self.output_may_edit(arg)) {
                        return Err(self.error(
                            "mutating ESP-IDF output arguments; use separate output statements",
                        ));
                    }
                    // Never run a nested call while holding the output lock.
                    args.iter()
                        .map(|arg| self.expression_read(arg))
                        .collect::<Result<Vec<_>, _>>()?
                } else {
                    Vec::new()
                };
                let status = self.id();
                self.write(format!("SkInt {status} = 0;"));
                self.write("sk_unicode_output_lock();");
                let mut prepared = prepared.into_iter();
                for arg in args {
                    let value = if esp_output {
                        prepared.next().unwrap()
                    } else {
                        self.expression_read(arg)?
                    };
                    match value.ty {
                        Type::Path => {
                            let argument = self.argument(&value);
                            self.write(format!("if (fwrite({argument}.data,1,{argument}.bytes,stdout) != {argument}.bytes) {status} = 1;"));
                        }
                        Type::Text => {
                            let argument = self.argument(&value);
                            self.write(format!(
                                "if (!sk_unicode_write(stdout, {argument}, NULL)) {status} = 1;"
                            ));
                        }
                        Type::Symbol => {
                            let bytes = self.id();
                            self.write(format!("unsigned char {bytes}[4]; size_t {bytes}_length;"));
                            self.write(format!("if (!sk_utf8_encode({}, {bytes}, &{bytes}_length, NULL) || fwrite({bytes},1,{bytes}_length,stdout) != {bytes}_length) {status} = 1;", value.code));
                        }
                        Type::Char => self.write(format!(
                            "if (fputc((unsigned char){},stdout)==EOF) {status}=1;",
                            value.code
                        )),
                        Type::Int => self.write(format!(
                            "if (printf(\"%lld\", (long long){}) < 0) {status} = 1;",
                            value.code
                        )),
                        Type::Bool => self.write(format!(
                            "if (fputs({} ? \"true\" : \"false\", stdout) == EOF) {status} = 1;",
                            value.code
                        )),
                        Type::Float => self.write(format!(
                            "if (printf(\"%.6f\", (double){}) < 0) {status} = 1;",
                            value.code
                        )),
                        Type::F64 => self.write(format!(
                            "if (printf(\"%.6f\", (double){}) < 0) {status} = 1;",
                            value.code
                        )),
                        Type::Fixed(kind) => self.write(format!(
                            "if (printf(\"{}\", ({}){}) < 0) {status} = 1;",
                            if kind.unsigned() { "%llu" } else { "%lld" },
                            if kind.unsigned() {
                                "unsigned long long"
                            } else {
                                "long long"
                            },
                            value.code
                        )),
                        Type::ErrorInfo => {
                            self.needs_error_details = true;
                            self.write(format!(
                                "if (!sk_error_output({})) {status} = 1;",
                                value.code
                            ));
                        }
                        Type::Angle
                        | Type::Duration
                        | Type::ByteSize
                        | Type::Vec2
                        | Type::Vec3
                        | Type::Vec4 => self.output_display(&value, &status)?,
                        ty if self.element(ty).is_some() => self.output_list(&value, &status)?,
                        _ => return Err(self.error("output operand type")),
                    }
                }
                self.write(format!("if (putchar('\\n') == EOF) {status} = 1;"));
                if esp_output {
                    self.write(format!("if (fflush(stdout) == EOF) {status} = 1;"));
                }
                self.write("sk_unicode_output_unlock();");
                Ok(Value {
                    ty: Type::Int,
                    code: status,
                    owned: false,
                    literal: false,
                })
            }
            Expression::Call { name, args } => {
                if let Some(value) = self.error_method(name, args)? {
                    return Ok(value);
                }
                if let Some(value) = self.interrupt_call(name, args)? {
                    return Ok(value);
                }
                if let Some(value) = self.input_call(name, args)? {
                    return Ok(value);
                }
                if let Some(value) = self.text_call(name, args)? {
                    return Ok(value);
                }
                if let Some(value) = self.display_call(name, args)? {
                    return Ok(value);
                }
                if let Some(value) = self.applied_call(name, args)? {
                    return Ok(value);
                }
                if let Some(value) = self.vector_call(name, args)? {
                    return Ok(value);
                }
                if let Some(value) = self.unit_call(name, args)? {
                    return Ok(value);
                }
                if let Some(value) = self.numeric_call(name, args)? {
                    return Ok(value);
                }
                let mut args = args.clone();
                let (function, receiver) = self.callable(name)?;
                if let Some(receiver) = receiver {
                    args.insert(0, receiver);
                }
                if function.external {
                    return self.external_call(&function, &args);
                }
                if args.len() != function.params.len() {
                    return Err(self.error("call arity mismatch"));
                }
                let mut lowered = Vec::new();
                let mut transfers = Vec::new();
                for (param, arg) in function.params.iter().zip(&args) {
                    let ty = self.parameter_type(param.param_type.as_deref())?;
                    if matches!(param.borrow, BorrowMode::View | BorrowMode::EditMutable) {
                        let name = match arg {
                            Expression::ViewBorrow(name) | Expression::EditBorrow(name) => name,
                            _ => return Err(self.error("non-binding borrowed argument")),
                        };
                        let variable = self.place(name)?;
                        if variable.ty != ty {
                            return Err(self.error("borrowed argument type"));
                        }
                        lowered.push(format!("&({})", variable.code));
                    } else if param.borrow == BorrowMode::Value {
                        let value = self.expression_for_fresh_record_slot(arg, Some(ty))?;
                        if value.ty != ty {
                            return Err(self.error("value argument type"));
                        }
                        lowered.push(if matches!(ty, Type::Text | Type::Path) {
                            self.argument(&value)
                        } else if ty.managed() {
                            let snapshot = self.temporary_type(ty, "sk_mem_current()");
                            self.assign_fresh(&snapshot, &value, value.owned);
                            let argument = self.id();
                            transfers.push((ty, snapshot, argument.clone()));
                            argument
                        } else {
                            value.code
                        });
                    } else if param.borrow == BorrowMode::Move && ty.linear() {
                        let value = self.expression_as(arg, Some(ty))?;
                        if value.ty != ty || !value.owned {
                            return Err(self.error("non-owning move argument"));
                        }
                        let argument = self.id();
                        transfers.push((ty, value.code, argument.clone()));
                        lowered.push(argument);
                    } else {
                        return Err(self.error("move parameter"));
                    }
                }
                // Caller owns snapshots until every argument has been evaluated.
                for (ty, snapshot, argument) in transfers {
                    if matches!(ty, Type::Record(_)) {
                        self.handoff_record_slot(ty, &snapshot, &argument);
                    } else {
                        self.write(format!(
                            "{} {argument} = {snapshot}; {snapshot} = {}({});",
                            ty.c(),
                            ty.helper("empty"),
                            ty.region(&snapshot)
                        ));
                    }
                }
                self.write("sk_unicode_failure = (SkUnicodeFailure){0};");
                let call = format!("{}({})", function.code, lowered.join(","));
                if function.result.owned() {
                    let result = self.temporary_type(function.result, "sk_mem_current()");
                    let comma = if lowered.is_empty() { "" } else { "," };
                    self.require(format!(
                        "{}({}{comma}&{result})",
                        function.code,
                        lowered.join(",")
                    ));
                    Ok(Value {
                        ty: function.result,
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
                    self.write(format!("{} {result} = {{0}};", function.result.c()));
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
            Expression::BinaryOp {
                op, left, right, ..
            } => {
                if matches!(op.as_str(), "and" | "or" | "&&" | "||") {
                    let left = self.expression(left)?;
                    if left.ty != Type::Bool && !left.ty.integer() {
                        return Err(self.error("non-Bool logical operand"));
                    }
                    let right = right
                        .as_deref()
                        .ok_or_else(|| self.error("logical operator without right operand"))?;
                    let result = self.id();
                    self.write(format!("bool {result} = {};", left.code));
                    self.write(format!(
                        "if ({}{result}) {{",
                        if matches!(op.as_str(), "or" | "||") {
                            "!"
                        } else {
                            ""
                        }
                    ));
                    let parent_frame = self.frame.take();
                    let parent_temps = std::mem::take(&mut self.temps);
                    // Nested RHS cleanup must also unwind the enclosing expression on failure.
                    let mut cleanup = Vec::new();
                    if let Some(frame) = &parent_frame {
                        cleanup.push(format!("sk_temp_end(&{frame});"));
                    }
                    cleanup.extend(parent_temps.iter().cloned());
                    self.cleanup.push(cleanup);
                    self.begin_frame();
                    let value = self.expression(right)?;
                    if value.ty != Type::Bool && !value.ty.integer() {
                        return Err(self.error("non-Bool logical operand"));
                    }
                    self.write(format!("{result} = {};", value.code));
                    self.end();
                    self.cleanup.pop();
                    self.temps = parent_temps;
                    self.frame = parent_frame;
                    self.write("}");
                    return Ok(Value {
                        ty: Type::Bool,
                        code: result,
                        owned: false,
                        literal: false,
                    });
                }
                if matches!(op.as_str(), "neg" | "not") {
                    // Parser unary nodes carry their operand on the right.
                    let operand = right.as_deref().unwrap_or(left);
                    let value = self.expression_as(
                        operand,
                        if expected == Some(Type::F64) && numbers::floating_literal(operand) {
                            Some(Type::F64)
                        } else {
                            None
                        },
                    )?;
                    if let Some(result) = self.vector_unary(op, &value) {
                        return Ok(result);
                    }
                    if let Some(result) = self.numeric_unary(op, &value)? {
                        return Ok(result);
                    }
                    return match (op.as_str(), value.ty) {
                        ("not", Type::Bool) => {
                            Ok(self.scalar(Type::Bool, format!("!{}", value.code)))
                        }
                        _ => Err(self.error(format!("unary operator '{op}'"))),
                    };
                }
                let left_expression = left;
                let left_context = if super::numeric_support::signed_integer_literal(left).is_some()
                {
                    right
                        .as_deref()
                        .and_then(|value| self.numeric_hint(value))
                        .filter(|ty| ty.fits_literal(left))
                } else if numbers::floating_literal(left)
                    && right.as_deref().and_then(|value| self.numeric_hint(value))
                        == Some(Type::F64)
                {
                    Some(Type::F64)
                } else {
                    None
                };
                let mut left = self.expression_as(left, left_context)?;
                if left.ty == Type::Path {
                    let argument = self.argument(&left);
                    let right = self.expression_as(
                        right
                            .as_deref()
                            .ok_or_else(|| self.error("Path operator without right operand"))?,
                        Some(Type::Path),
                    )?;
                    if right.ty != Type::Path
                        || !matches!(op.as_str(), "==" | "!=" | "<" | ">" | "<=" | ">=")
                    {
                        return Err(self.error("non-Path comparison"));
                    }
                    let other = self.argument(&right);
                    return Ok(self.scalar(
                        Type::Bool,
                        format!("sk_unicode_path_compare({argument},{other}) {op} 0"),
                    ));
                }
                let text_left = if left.ty == Type::Text {
                    Some(self.argument(&left))
                } else {
                    None
                };
                if let Some(right) = right {
                    let right = self.expression_as(
                        right,
                        if left.ty == Type::Symbol || left.ty.fits_literal(right) {
                            Some(left.ty)
                        } else if left.ty == Type::F64 && numbers::floating_literal(right) {
                            Some(Type::F64)
                        } else {
                            None
                        },
                    )?;
                    if right.ty == Type::Symbol
                        && matches!(left_expression.as_ref(), Expression::LiteralString(_))
                    {
                        left = self.expression_as(left_expression, Some(Type::Symbol))?;
                    }
                    if right.ty.fits_literal(left_expression) && left.ty != right.ty {
                        left = self.expression_as(left_expression, Some(right.ty))?;
                    }
                    if right.ty == Type::F64
                        && left.ty != Type::F64
                        && numbers::floating_literal(left_expression)
                    {
                        left = self.expression_as(left_expression, Some(Type::F64))?;
                    }
                    if let Some(result) = self.vector_binary(op, &left, &right)? {
                        return Ok(result);
                    }
                    if let Some(result) = self.unit_binary(op, &left, &right)? {
                        return Ok(result);
                    }
                    if let Some(result) = self.numeric_binary(op, &left, &right)? {
                        return Ok(result);
                    }
                    if left.ty != right.ty {
                        return Err(self.error("mixed binary operand types"));
                    }
                    if let Some(left) = text_left.filter(|_| left.ty == Type::Text) {
                        if !matches!(op.as_str(), "==" | "!=" | "<" | ">" | "<=" | ">=") {
                            return Err(self.error(format!("Text operator '{op}'")));
                        }
                        let right = self.argument(&right);
                        return Ok(self.scalar(
                            Type::Bool,
                            format!("sk_unicode_compare({left},{right}) {op} 0"),
                        ));
                    }
                    if matches!(left.ty, Type::Color | Type::Rect)
                        && matches!(op.as_str(), "==" | "!=")
                    {
                        let fields = if left.ty == Type::Color {
                            ["r", "g", "b", "a"]
                        } else {
                            ["x", "y", "width", "height"]
                        };
                        let equal = fields
                            .iter()
                            .map(|field| {
                                format!("({}).{field} == ({}).{field}", left.code, right.code)
                            })
                            .collect::<Vec<_>>()
                            .join(" && ");
                        return Ok(self.scalar(
                            Type::Bool,
                            if op == "==" {
                                equal
                            } else {
                                format!("!({equal})")
                            },
                        ));
                    }
                    let code = match op.as_str() {
                        "==" | "!=" | "<" | ">" | "<=" | ">=" => {
                            format!("{} {op} {}", left.code, right.code)
                        }
                        _ => return Err(self.error(format!("operator '{op}'"))),
                    };
                    Ok(self.scalar(Type::Bool, code))
                } else {
                    Err(self.error(format!("operator '{op}' without right operand")))
                }
            }
            _ => Err(self.error("this expression form")),
        }
    }
    fn begin(&mut self, statement: &Statement) {
        self.line = statement.location().line;
        self.col = statement.location().column;
        self.begin_frame();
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
        let loc = statement.location();
        let collision = self
            .statement_collisions
            .entry((loc.line, loc.column))
            .and_modify(|count| *count += 1)
            .or_insert(1);
        let id = format!("SK-STMT@{}:{}#{}", loc.line, loc.column, collision);
        self.write(format!("/* {id} */"));
        if self.debug_probes && !self.interrupt_context {
            self.write(format!("sk_debug_probe(\"{id}\");"));
        }
        self.statement_body(statement)?;
        if self.debug_probes && !self.interrupt_context {
            self.debug_statement_update(statement);
        }
        self.write(format!("/* SK-END@{id} */"));
        self.source_map.push(super::CodegenSourceMapEntry {
            statement_id: id,
            statement_kind: super::c::statement_kind(statement),
            source_line: loc.line,
            source_col: loc.column,
            generated_start_line: 0,
            generated_end_line: 0,
        });
        Ok(())
    }

    fn statement_body(&mut self, statement: &Statement) -> Result<(), String> {
        self.line = statement.location().line;
        self.col = statement.location().column;
        if self.interrupt_statement(statement)? {
            return Ok(());
        }
        if self.when_statement(statement)? {
            return Ok(());
        }
        if self.range_statement(statement)? {
            return Ok(());
        }
        if self.memory_statement(statement)? {
            return Ok(());
        }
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
                if value.ty != Type::Bool && !value.ty.integer() {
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
                if value.ty != Type::Bool && !value.ty.integer() {
                    return Err(self.error("non-Bool while condition"));
                }
                self.end();
                self.write(format!("if (!{}) break;", value.code));
                self.loop_depths.push(self.cleanup.len());
                self.block(&body.statements)?;
                self.loop_depths.pop();
                self.write("}");
                return Ok(());
            }
            Statement::LoopStatement { body, .. } => {
                self.write("while (true) {");
                self.loop_depths.push(self.cleanup.len());
                self.block(&body.statements)?;
                self.loop_depths.pop();
                self.write("}");
                return Ok(());
            }
            Statement::ForLoop {
                initialization: Some(item),
                condition: Some(collection),
                style: ForLoopStyle::IterateAs | ForLoopStyle::ForIn,
                body,
                ..
            } => {
                let Expression::VariableReference(item) = item.as_ref() else {
                    return Err(self.error("non-binding iterator"));
                };
                self.write("{");
                self.scopes.push(HashMap::new());
                self.cleanup.push(Vec::new());
                self.begin(statement);
                let collection = self.expression(collection)?;
                if collection.ty == Type::Text {
                    let argument = self.argument(&collection);
                    let iterator = self.id();
                    let local = self.id();
                    self.write(format!("SkUnicodeTextIterator {iterator} = {{{argument}.view,0}}; uint32_t {local};"));
                    // Keep the snapshot guard and producer alive across every loop exit.
                    self.defer_frame();
                    self.cleanup.last_mut().unwrap().append(&mut self.temps);
                    self.write(format!(
                        "while (sk_unicode_next(&{iterator}, &{local}, NULL)) {{"
                    ));
                    self.loop_depths.push(self.cleanup.len());
                    self.bind(
                        item,
                        Variable {
                            ty: Type::Symbol,
                            code: local,
                            external: false,
                        },
                    );
                    self.block(&body.statements)?;
                    self.loop_depths.pop();
                    self.write("}");
                    for action in self.cleanup.pop().unwrap().into_iter().rev() {
                        self.write(action);
                    }
                    self.scopes.pop();
                    self.write("}");
                    return Ok(());
                }
                let element = self
                    .element(collection.ty)
                    .ok_or_else(|| self.error("non-List iteration"))?;
                let collection_code = if collection.owned {
                    let owner = self.id();
                    self.write(format!(
                        "{} {owner} = {}; {} = {}(({}).region);",
                        collection.ty.c(),
                        collection.code,
                        collection.code,
                        collection.ty.helper("empty"),
                        collection.code
                    ));
                    self.cleanup
                        .last_mut()
                        .unwrap()
                        .push(format!("{}(&{owner});", collection.ty.helper("drop")));
                    owner
                } else {
                    collection.code
                };
                self.end();
                let index = self.id();
                self.write(format!(
                    "for (size_t {index} = 0; {index} < ({collection_code}).length; ++{index}) {{"
                ));
                self.loop_depths.push(self.cleanup.len());
                self.scopes.push(HashMap::new());
                self.cleanup.push(Vec::new());
                let local = self.id();
                if matches!(collection.ty, Type::AggregateList(_)) {
                    self.write(element.declare_empty(&local, "sk_mem_current()"));
                    self.cleanup
                        .last_mut()
                        .unwrap()
                        .push(format!("{}(&{local});", element.helper("drop")));
                    let value = Value {
                        ty: element,
                        code: format!("({collection_code}).data[{index}]"),
                        owned: false,
                        literal: false,
                    };
                    self.assign_fresh(&local, &value, false);
                } else if matches!(
                    collection.ty,
                    Type::PodList(_) | Type::NominalList(_) | Type::ExternalRecordList(_)
                ) {
                    self.write(format!(
                        "{} {local} = ({collection_code}).data[{index}];",
                        element.c()
                    ));
                } else if element == Type::Text {
                    self.write(format!("SkUnicodeTextBinding {local} = {{{{({collection_code}).data[{index}].block}},sk_mem_current(),true}};"));
                } else {
                    self.write(format!("SkUnicodePathBinding {local} = {{({collection_code}).data[{index}].data,({collection_code}).data[{index}].bytes,sk_mem_current(),true}};"));
                }
                if matches!(element, Type::Text | Type::Path) {
                    self.begin_frame();
                    let guard = self.guard_read(element, &local);
                    self.write(format!("(void){guard};"));
                    self.defer_frame();
                }
                if element.managed() && !matches!(collection.ty, Type::AggregateList(_)) {
                    self.cleanup
                        .last_mut()
                        .unwrap()
                        .push(format!("{}(&{local});", element.helper("drop")));
                }
                self.bind(
                    item,
                    Variable {
                        ty: element,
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
                return Ok(());
            }
            Statement::ListPopOnError {
                target,
                list_name,
                on_error,
                ..
            } => {
                let target = self.place(target)?;
                let list = self.place(list_name)?;
                if self.element(list.ty) != Some(target.ty) {
                    return Err(self.error("List pop target/source type"));
                }
                self.recovery_attempt(statement, on_error, |lower| {
                    let error = lower.id();
                    lower.write(format!("SkUnicodeTextError {error} = {{0}};"));
                    lower.write(format!("if (!{}(&({}), &({}), &{error})) {{", list.ty.helper("pop"), list.code, target.code));
                    lower.write(format!("sk_unicode_failure = (SkUnicodeFailure){{{error}.kind == SK_UNICODE_TEXT_NO_MEMORY ? SK_UNICODE_FAILURE_MEMORY : {error}.kind == SK_UNICODE_TEXT_BOUNDS ? SK_UNICODE_FAILURE_EMPTY : SK_UNICODE_FAILURE_SOURCE, {error}.kind}};"));
                    lower.propagate_failure();
                    lower.write("}");
                    Ok(())
                })?;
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
                on_error,
                ..
            } => {
                let memory = self.variable(memory_name)?;
                if memory.ty != Type::Memory {
                    return Err(self.error("non-Memory placement"));
                }
                let restore = self.id();
                let previous = self.id();
                let failed = self.id();
                let done = self.id();
                self.write(format!(
                    "{{ SkMemoryRegion *{restore} = sk_mem_set_active({});",
                    memory.code
                ));
                self.write(format!("SkUnicodeFailure {previous} = sk_unicode_failure; sk_unicode_failure = (SkUnicodeFailure){{0}}; sk_mem_clear_failure({}); {{", memory.code));
                let depth = self.cleanup.len();
                self.cleanup.push(vec![
                    format!("sk_unicode_failure = {previous};"),
                    format!("sk_mem_set_active({restore});"),
                ]);
                self.scopes.push(HashMap::new());
                self.recoveries.push(Recovery {
                    depth,
                    label: failed.clone(),
                    memory_only: true,
                });
                self.block(&body.statements)?;
                self.recoveries.pop();
                self.scopes.pop();
                for action in self.cleanup.pop().unwrap().into_iter().rev() {
                    self.write(action);
                }
                self.write(format!("}} goto {done};\n{failed}:; sk_mem_clear_failure({}); sk_mem_set_active({restore});", memory.code));
                if let Some(handler) = on_error {
                    self.scopes.push(HashMap::new());
                    self.bind_error_snapshot(handler)?;
                    self.write("sk_unicode_failure = (SkUnicodeFailure){0};");
                    // Returns/jumps from the handler must restore the enclosing failure state.
                    self.cleanup
                        .push(vec![format!("sk_unicode_failure = {previous};")]);
                    self.block(&handler.statements)?;
                    self.scopes.pop();
                    self.cleanup.pop();
                } else {
                    self.write(
                        "sk_unicode_failure = (SkUnicodeFailure){SK_UNICODE_FAILURE_PLACEMENT, 1};",
                    );
                    self.propagate_failure();
                }
                self.write(format!("{done}:; sk_unicode_failure = {previous}; }}"));
                return Ok(());
            }
            Statement::DangerAssignOnError {
                target,
                call_name,
                args,
                on_error,
                ..
            } => {
                let target = self.place(target)?;
                self.recovery_attempt(statement, on_error, |lower| {
                    let value = lower.expression(&Expression::Call {
                        name: call_name.clone(),
                        args: args.clone(),
                    })?;
                    if value.ty != target.ty {
                        return Err(lower.error("fallible assignment type"));
                    }
                    if target.ty.owned() {
                        lower.assign_managed(&target.code, &value, value.owned);
                    } else {
                        lower.write(format!("{} = {};", target.code, value.code));
                    }
                    Ok(())
                })?;
                return Ok(());
            }
            Statement::DangerCallOnError {
                call_name,
                args,
                on_error,
                ..
            } => {
                self.recovery_attempt(statement, on_error, |lower| {
                    lower.expression(&Expression::Call {
                        name: call_name.clone(),
                        args: args.clone(),
                    })?;
                    Ok(())
                })?;
                return Ok(());
            }
            Statement::VarDecl {
                name,
                value,
                declared_type: Some(declared_type),
                on_error: Some(on_error),
                ..
            } => {
                if let Some(list_name) = crate::semantic_analysis::list_pop_receiver(value) {
                    let ty = self.parse_type(Some(declared_type))?;
                    let list = self.place(list_name)?;
                    let local = self.id();
                    if ty.owned() {
                        self.write(ty.declare_empty(&local, "sk_mem_current()"));
                        self.cleanup
                            .last_mut()
                            .unwrap()
                            .push(format!("{}(&{local});", ty.helper("drop")));
                    } else {
                        self.write(format!("{} {local} = {{0}};", ty.c()));
                    }
                    self.recovery_attempt(statement, on_error, |lower| {
                        let error = lower.id();
                        lower.write(format!("SkUnicodeTextError {error} = {{0}};"));
                        lower.write(format!(
                            "if (!{}(&({}), &({}), &{error})) {{",
                            list.ty.helper("pop"),
                            list.code,
                            local
                        ));
                        lower.write(format!(
                            "sk_unicode_failure = (SkUnicodeFailure){{{error}.kind == SK_UNICODE_TEXT_NO_MEMORY ? SK_UNICODE_FAILURE_MEMORY : {error}.kind == SK_UNICODE_TEXT_BOUNDS ? SK_UNICODE_FAILURE_EMPTY : SK_UNICODE_FAILURE_SOURCE, {error}.kind}};"
                        ));
                        lower.propagate_failure();
                        lower.write("}");
                        Ok(())
                    })?;
                    self.bind(
                        name,
                        Variable {
                            ty,
                            code: local,
                            external: false,
                        },
                    );
                    return Ok(());
                }
                let ty = self.parse_type(Some(declared_type))?;
                let local = self.id();
                if ty.owned() {
                    self.write(ty.declare_empty(&local, "sk_mem_current()"));
                    self.cleanup
                        .last_mut()
                        .unwrap()
                        .push(format!("{}(&{local});", ty.helper("drop")));
                } else {
                    self.write(format!("{} {local} = {{0}};", ty.c()));
                }
                self.recovery_attempt(statement, on_error, |lower| {
                    let value = lower.expression_as(value, Some(ty))?;
                    if value.ty != ty {
                        return Err(lower.error("fallible declaration type"));
                    }
                    lower.write(format!("{local} = {};", value.code));
                    if ty.owned() {
                        lower.write(ty.reset_empty(&value.code, &ty.region(&value.code)));
                    }
                    Ok(())
                })?;
                self.bind(
                    name,
                    Variable {
                        ty,
                        code: local,
                        external: false,
                    },
                );
                return Ok(());
            }
            _ => {}
        }
        self.begin(statement);
        match statement {
            Statement::ReturnError { code, .. } => {
                let variant = code.rsplit('.').next().unwrap_or(code);
                let value = *self
                    .error_codes
                    .get(variant)
                    .ok_or_else(|| self.error("unknown ErrorCode variant"))?;
                self.cleanup_all();
                if value == 0 {
                    self.empty_result();
                    self.write("return true;");
                } else {
                    let value = if value == i64::MIN {
                        "INT64_MIN".into()
                    } else {
                        format!("((int64_t){value})")
                    };
                    self.write(format!("sk_unicode_failure = (SkUnicodeFailure){{SK_UNICODE_FAILURE_USER, {value}}}; return false;"));
                }
            }
            Statement::StopTask { task_name, .. } => {
                let task = self.variable(task_name)?;
                if !matches!(task.ty, Type::Task(_)) {
                    return Err(self.error("stop on non-Task binding"));
                }
                self.needs_tasks = true;
                self.write(format!("sk_task_request_stop(&({})->native);", task.code));
            }
            Statement::BreakStatement { .. } | Statement::ContinueStatement { .. } => {
                let depth = self
                    .loop_depths
                    .last()
                    .copied()
                    .ok_or_else(|| self.error("loop control outside a loop"))?;
                self.cleanup_since(depth);
                self.write(if matches!(statement, Statement::BreakStatement { .. }) {
                    "break;"
                } else {
                    "continue;"
                });
            }
            Statement::IncDec {
                target,
                is_increment,
                ..
            } => {
                let target = self.place(target)?;
                if matches!(target.ty, Type::Float | Type::F64) {
                    self.write(format!(
                        "{} {}= 1.0;",
                        target.code,
                        if *is_increment { "+" } else { "-" }
                    ));
                    self.end();
                    return Ok(());
                }
                if !target.ty.integer() {
                    return Err(self.error("non-Int increment/decrement"));
                }
                self.write(format!(
                    "{} = sk_num_{}_{}({}, 1);",
                    target.code,
                    if *is_increment { "add" } else { "sub" },
                    target.ty.numeric_suffix(),
                    target.code
                ));
            }
            Statement::VarDecl {
                name,
                value,
                declared_type,
                on_error: None,
                ..
            } => {
                let expected = declared_type
                    .as_deref()
                    .map(|name| self.parse_type(Some(name)))
                    .transpose()?;
                let value = self.expression_for_fresh_record_slot(value, expected)?;
                let ty = expected.unwrap_or(value.ty);
                if ty != value.ty || ty == Type::Unit {
                    return Err(self.error("declaration type"));
                }
                if matches!(ty, Type::Input | Type::MouseInput | Type::ButtonState) {
                    // These expressions already own an inline snapshot in a fresh C temporary.
                    self.bind(
                        name,
                        Variable {
                            ty,
                            code: value.code,
                            external: false,
                        },
                    );
                    self.end();
                    return Ok(());
                }
                let local = self.id();
                if ty.owned() {
                    let region = if value.owned {
                        ty.region(&value.code)
                    } else {
                        "sk_mem_current()".into()
                    };
                    self.write(ty.declare_empty(&local, &region));
                    self.cleanup
                        .last_mut()
                        .unwrap()
                        .push(format!("{}(&{local});", ty.helper("drop")));
                    if value.literal && matches!(ty, Type::Text | Type::Path) {
                        self.write(format!(
                            "{local} = {}; {} = {}({});",
                            value.code,
                            value.code,
                            ty.helper("empty"),
                            ty.region(&value.code)
                        ));
                    } else {
                        self.assign_fresh(&local, &value, value.owned);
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
                let target = self.place(target)?;
                let value = self.expression_as(value, Some(target.ty))?;
                if target.ty != value.ty {
                    return Err(self.error("assignment type"));
                }
                if target.ty.owned() {
                    self.assign_managed(&target.code, &value, value.owned);
                } else {
                    self.write(format!("{} = {};", target.code, value.code));
                }
            }
            Statement::FieldAssignment {
                object,
                field,
                value,
                ..
            } => {
                if let Some(variable) = self
                    .variable(object)
                    .ok()
                    .filter(|variable| variable.ty == Type::Color)
                {
                    let value = self.expression_as(value, Some(Type::Int))?;
                    let id = self.next;
                    self.next += 1;
                    self.write(format!(
                        "{{ SkInt sk_color_component_{id} = {}; if (sk_color_component_{id} < 0 || sk_color_component_{id} > 255) sk_visual_panic(\"color components must be in 0..255\"); ({}).{field} = (uint8_t)sk_color_component_{id}; }}",
                        value.code, variable.code
                    ));
                } else {
                    let target = self.member(object, field)?;
                    let value = self.expression_as(value, Some(target.ty))?;
                    if target.ty != value.ty {
                        return Err(self.error("field assignment type"));
                    }
                    if target.ty.managed() {
                        self.assign_managed(&target.code, &value, value.owned);
                    } else {
                        self.write(format!("{} = {};", target.code, value.code));
                    }
                }
            }
            Statement::IndexAssignment {
                target,
                prefix_indices,
                index,
                value,
                ..
            } => {
                let mut target = self.place(target)?;
                let mut path = Vec::new();
                let mut ty = target.ty;
                for prefix in prefix_indices {
                    let index = self.expression(prefix)?;
                    if !index.ty.integer() {
                        return Err(self.error("non-Int List index"));
                    }
                    path.push(self.scalar(index.ty, index.code));
                    ty = self
                        .element(ty)
                        .ok_or_else(|| self.error("non-List nested index assignment"))?;
                }
                let element = self
                    .element(ty)
                    .ok_or_else(|| self.error("non-List index assignment"))?;
                let index = self.expression(index)?;
                if !index.ty.integer() {
                    return Err(self.error("non-Int List index"));
                }
                let index = self.scalar(index.ty, index.code);
                let value = self.expression_as(value, Some(element))?;
                if value.ty != element {
                    return Err(self.error("List element type"));
                }
                // Resolve the live owner after all indices and RHS: either can
                // replace/grow a backing array. Never retain a raw slot pointer.
                for prefix in path {
                    self.list_bounds(&target.code, &prefix.code, prefix.ty.numeric_unsigned());
                    target.ty = self.element(target.ty).unwrap();
                    let slot = self.id();
                    self.write(format!(
                        "{} *{slot} = &(({}).data[(size_t){}]);",
                        target.ty.c(),
                        target.code,
                        prefix.code
                    ));
                    target.code = format!("(*{slot})");
                }
                self.list_bounds(&target.code, &index.code, index.ty.numeric_unsigned());
                self.require(format!(
                    "{}(&({}), (size_t){}, {}, NULL)",
                    target.ty.helper(
                        if matches!(target.ty, Type::AggregateList(_)) && value.owned {
                            "set_take"
                        } else {
                            "set"
                        }
                    ),
                    target.code,
                    index.code,
                    target.ty.slot_source(&value.code)
                ));
            }
            Statement::ListPush {
                list_name, value, ..
            } => {
                let target = self.place(list_name)?;
                let element = self
                    .element(target.ty)
                    .ok_or_else(|| self.error("non-List push"))?;
                let value = self.expression_as(value, Some(element))?;
                if value.ty != element {
                    return Err(self.error("List element type"));
                }
                self.require(format!(
                    "{}(&({}), {}, NULL)",
                    target.ty.helper(
                        if matches!(target.ty, Type::AggregateList(_)) && value.owned {
                            "push_take"
                        } else {
                            "push"
                        }
                    ),
                    target.code,
                    target.ty.slot_source(&value.code)
                ));
            }
            Statement::ReturnStatement { value, .. } => {
                if let Some(expr) = value {
                    let value = self.expression_as(expr, Some(self.result))?;
                    if value.ty != self.result {
                        return Err(self.error("return type"));
                    }
                    if matches!(self.result, Type::Record(_)) && !self.main {
                        let movable = value.owned
                            || matches!(expr.as_ref(), Expression::VariableReference(name) if self.variable(name).is_ok_and(|variable| !variable.external));
                        self.return_record_slot(&value, movable);
                        self.end();
                        return Ok(());
                    }
                    let result = self.id();
                    if self.result.owned() {
                        let movable = value.owned
                            || matches!(expr.as_ref(), Expression::VariableReference(name) if self.variable(name).is_ok_and(|variable| !variable.external));
                        self.write(format!(
                            "{} {result} = {}({});",
                            self.result.c(),
                            self.result.helper("empty"),
                            self.result.region(&value.code)
                        ));
                        self.assign_managed(&result, &value, movable);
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
            Statement::MemoryClear { memory_name, .. } => {
                let variable = self.variable(memory_name)?;
                self.write(format!("sk_mem_region_clear({});", variable.code));
            }
            _ => return Err(self.error("this statement form")),
        }
        self.end();
        Ok(())
    }
    fn signature(&mut self, function: &Function, names: &[String]) -> Result<String, String> {
        if function.external {
            return self.external_signature(function, names);
        }
        let mut params = Vec::new();
        for (param, name) in function.params.iter().zip(names) {
            let ty = self.parameter_type(param.param_type.as_deref())?;
            let value = match (ty, param.borrow) {
                (Type::Text, BorrowMode::Value) => format!("SkUnicodeTextArgument {name}"),
                (Type::Path, BorrowMode::Value) => format!("SkUnicodePathArgument {name}"),
                (Type::ChannelText | Type::Channel(_), BorrowMode::View) => {
                    format!("SkChannel *const *{name}")
                }
                (Type::Record(_), BorrowMode::Value) => format!("{} *{name}", ty.c()),
                (_, BorrowMode::Value) => format!("{} {name}", ty.c()),
                (_, BorrowMode::View) => format!("const {} *{name}", ty.c()),
                (_, BorrowMode::EditMutable) => format!("{} *{name}", ty.c()),
                (ty, BorrowMode::Move) if ty.linear() => {
                    format!("{} {name}", ty.c())
                }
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

fn expression_is_readonly(expression: &Expression) -> bool {
    match expression {
        Expression::VariableReference(_)
        | Expression::MemberAccess { .. }
        | Expression::LiteralInt(_)
        | Expression::LiteralFloat(_)
        | Expression::LiteralBool(_)
        | Expression::LiteralChar(_)
        | Expression::LiteralString(_)
        | Expression::LiteralDuration { .. }
        | Expression::LiteralByteSize { .. }
        | Expression::LiteralAngle { .. } => true,
        Expression::BinaryOp { left, right, .. } => {
            expression_is_readonly(left) && right.as_deref().is_none_or(expression_is_readonly)
        }
        Expression::Index { base, index } => {
            expression_is_readonly(base) && expression_is_readonly(index)
        }
        _ => false,
    }
}

/// Shared Unicode lowering; the historical entry name is retained for carrier tests.
pub fn transpile_unicode_carrier_slice(
    program: &Program,
    options: CodegenOptions,
) -> Result<String, String> {
    transpile_unicode_with_map(program, options).map(|output| output.c_code)
}

pub(super) fn transpile_unicode_with_map(
    program: &Program,
    options: CodegenOptions,
) -> Result<super::CodegenOutput, String> {
    transpile_unicode_with_canvas_probe(program, options, None)
}

pub(super) fn transpile_unicode_with_canvas_probe(
    program: &Program,
    options: CodegenOptions,
    canvas_probe: Option<&str>,
) -> Result<super::CodegenOutput, String> {
    crate::semantic_analysis::semantic_analyze_unicode_sources(program)?;
    // This slice owns recursive Text List fields, unlike the legacy preflight.
    // Preserve all its other numeric/target checks rather than bypassing the gate.
    let mut preflight = program.clone();
    for statement in &mut preflight.statements {
        if let Statement::StructDecl { fields, .. } = statement {
            for field in fields {
                if field.field_type.ends_with(" List") {
                    field.field_type = "Text".into();
                }
            }
        }
    }
    super::c::ensure_codegen_supported_for_backend(&preflight, options, true)?;
    let program = super::names::lower(program);
    let probe_submit = if canvas_probe.is_some() {
        Some(
            program
                .statements
                .iter()
                .find_map(|statement| match statement {
                    Statement::FunctionDef { name, .. }
                        if super::names::display_name(name) == "submit_probe" =>
                    {
                        Some(name)
                    }
                    _ => None,
                })
                .ok_or("Canvas batch probe requires a submit_probe function")?,
        )
    } else {
        None
    };
    let nominals = super::unicode_nominals::collect(&program);
    let mut aggregate_lists = Vec::new();
    let records = super::unicode_records::collect(&program, &nominals, &mut aggregate_lists)?;
    let program = super::unicode_records::flatten_methods(&program);
    let mut error_codes = HashMap::new();
    for statement in &program.statements {
        if let Statement::LabelDecl { name, variants, .. } = statement
            && name == "ErrorCode"
        {
            for variant in variants {
                error_codes.insert(variant.name.clone(), variant.discriminant);
            }
        }
    }
    let mut lower = Lowerer {
        options,
        output: String::new(),
        debug_probes: options.debug_probes,
        statement_collisions: HashMap::new(),
        source_map: Vec::new(),
        needs_interrupts: false,
        interrupt_context: false,
        interrupt_code: String::new(),
        literals: String::new(),
        next: 0,
        functions: HashMap::new(),
        task_entries: HashMap::new(),
        needs_tasks: false,
        needs_window_run: false,
        error_codes,
        recoveries: Vec::new(),
        danger: false,
        records,
        nominals,
        nominal_lists: Vec::new(),
        external_record_lists: Vec::new(),
        needs_args: false,
        needs_channels: false,
        needs_canvas_text: false,
        needs_canvas_image: false,
        needs_png_decoder: false,
        needs_time: false,
        needs_math: false,
        needs_applied: false,
        needs_display: false,
        needs_error_details: false,
        needs_list_output: false,
        needs_range: false,
        needs_bits: false,
        needs_wrapping: false,
        needs_unsigned_units: false,
        needs_vectors: false,
        needs_vector_lengths: false,
        pod_lists: Vec::new(),
        aggregate_lists,
        channel_payloads: Vec::new(),
        scopes: Vec::new(),
        globals: HashMap::new(),
        cleanup: Vec::new(),
        loop_depths: Vec::new(),
        temps: Vec::new(),
        frame: None,
        guard_counts: HashMap::new(),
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
            ..
        } = statement
        {
            lower.line = statement.location().line;
            lower.col = statement.location().column;
            let result = lower.parse_type(returns.as_deref())?;
            if result == Type::Memory {
                return Err(lower.error("Memory return"));
            }
            let code = if *is_external {
                name.clone()
            } else {
                lower.id()
            };
            lower.functions.insert(
                name.clone(),
                Function {
                    code,
                    params: params.clone(),
                    result,
                    danger: *is_danger,
                    external: *is_external,
                },
            );
        }
    }
    lower.emit_global_constants(&program)?;
    for statement in &program.statements {
        if let Statement::FunctionDef { name, params, .. } = statement {
            let function = lower.functions[name].clone();
            let names = params.iter().map(|_| lower.id()).collect::<Vec<_>>();
            let signature = lower.signature(&function, &names)?;
            lower.write(format!("{signature};"));
        }
    }
    let mut task_code = String::new();
    let mut entries = super::c::collect_task_entries(&program)
        .into_iter()
        .collect::<Vec<_>>();
    entries.sort();
    for name in entries {
        let (function, receiver) = lower.callable(&name)?;
        if receiver.is_some()
            || function.danger
            || function
                .params
                .iter()
                .any(|p| p.borrow != BorrowMode::Value)
        {
            return Err(lower.error("borrowed/method/danger task entry"));
        }
        let kind =
            TaskValue::from_type(function.result).ok_or_else(|| lower.error("task result type"))?;
        let params = function
            .params
            .iter()
            .map(|p| lower.parameter_type(p.param_type.as_deref()))
            .collect::<Result<Vec<_>, _>>()?;
        if params
            .iter()
            .any(|ty| TaskValue::from_type(*ty).is_none() && ty.channel_payload().is_none())
        {
            return Err(lower.error("task capture type"));
        }
        let prefix = lower.id();
        let entry = super::unicode_tasks::Entry::new(
            &prefix,
            &function.code,
            params,
            Type::Task(kind),
            function.result,
        );
        task_code.push_str(&entry.emit());
        lower.task_entries.insert(name, entry);
    }
    lower.write(&task_code);
    for statement in &program.statements {
        if let Statement::FunctionDef {
            name, params, body, ..
        } = statement
        {
            let function = lower.functions[name].clone();
            if function.external {
                if probe_submit == Some(name) {
                    return Err("Canvas batch probe submit_probe must be a Skadi function".into());
                }
                continue;
            }
            let names = params.iter().map(|_| lower.id()).collect::<Vec<_>>();
            let probe_call = if probe_submit == Some(name) {
                Some(canvas_batch::emit_probe_submit(
                    &mut lower,
                    &function,
                    &names,
                    canvas_probe.is_some_and(|prelude| !prelude.is_empty()),
                )?)
            } else {
                None
            };
            lower.result = function.result;
            lower.danger = function.danger;
            lower.scopes.push(HashMap::new());
            lower.cleanup.push(Vec::new());
            let signature = lower.signature(&function, &names)?;
            lower.write(format!("{signature} {{"));
            if lower.debug_probes {
                lower.write(format!(
                    "sk_debug_enter(\"{}\");",
                    super::names::display_name(name)
                ));
                lower
                    .cleanup
                    .last_mut()
                    .unwrap()
                    .push("sk_debug_leave();".into());
            }
            for (param, code) in params.iter().zip(names) {
                let ty = lower.parameter_type(param.param_type.as_deref())?;
                let external = matches!(param.borrow, BorrowMode::View | BorrowMode::EditMutable)
                    || (ty.channel_payload().is_some() && param.borrow == BorrowMode::Value);
                let code = if matches!(ty, Type::Text | Type::Path) && !external {
                    let local = lower.id();
                    lower.write(format!(
                        "{} {local} = {}({code},sk_mem_current());",
                        ty.c(),
                        ty.helper("parameter")
                    ));
                    lower
                        .cleanup
                        .last_mut()
                        .unwrap()
                        .push(format!("{}(&{local});", ty.helper("drop")));
                    local
                } else if matches!(ty, Type::Record(_)) && param.borrow == BorrowMode::Value {
                    let slot = format!("(*{code})");
                    lower
                        .cleanup
                        .last_mut()
                        .unwrap()
                        .push(format!("{}(&{slot});", ty.helper("drop")));
                    slot
                } else if external
                    && !(ty.channel_payload().is_some() && param.borrow == BorrowMode::Value)
                {
                    format!("(*{code})")
                } else {
                    if ty.owned() && !external {
                        lower
                            .cleanup
                            .last_mut()
                            .unwrap()
                            .push(format!("{}(&{code});", ty.helper("drop")));
                    }
                    code
                };
                lower.bind(&param.name, Variable { ty, code, external });
            }
            if let Some(call) = probe_call {
                lower.write(call);
            } else {
                lower.block(&body.statements)?;
            }
            for action in lower.cleanup.pop().unwrap().into_iter().rev() {
                lower.write(action);
            }
            lower.scopes.pop();
            if function.danger {
                lower.write("sk_unicode_failure = (SkUnicodeFailure){SK_UNICODE_FAILURE_USER, 1}; return false;");
            } else {
                lower.empty_result();
                lower.write("return true;");
            }
            lower.write("}");
        }
    }
    lower.main = true;
    lower.danger = false;
    lower.result = Type::Int;
    lower.write("int main(void) {");
    lower.scopes.push(HashMap::new());
    lower.cleanup.push(Vec::new());
    if lower.debug_probes {
        lower.write("sk_debug_enter(\"<main>\");");
        lower
            .cleanup
            .last_mut()
            .unwrap()
            .push("sk_debug_leave();".into());
    }
    for statement in &program.statements {
        if !matches!(
            statement,
            Statement::FunctionDef { .. }
                | Statement::StructDecl { .. }
                | Statement::LabelDecl { .. }
                | Statement::TagDecl { .. }
        ) {
            lower.statement(statement)?;
        }
    }
    if let Some(function) = lower.functions.get("main").cloned() {
        if function.danger
            || !function.params.is_empty()
            || !matches!(function.result, Type::Int | Type::Unit)
        {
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
    let functions = lower.functions.values().cloned().collect::<Vec<_>>();
    let mut signature_types = Vec::new();
    for function in functions {
        signature_types.push(function.result);
        for param in function.params {
            signature_types.push(lower.parameter_type(param.param_type.as_deref())?);
        }
    }
    // Include dependencies of unused signatures and nested containers before runtime selection.
    let declared_lists = lower
        .records
        .iter()
        .flat_map(|record| record.fields.iter().map(|(_, ty)| *ty))
        .chain(signature_types.iter().copied())
        .chain(lower.aggregate_lists.iter().copied())
        .collect::<Vec<_>>();
    for ty in declared_lists {
        if let Type::ExternalRecordList(id) = ty
            && !lower.external_record_lists.contains(&id)
        {
            lower.external_record_lists.push(id);
        }
        if let Type::NominalList(id) = ty
            && !lower.nominal_lists.contains(&id)
        {
            lower.nominal_lists.push(id);
        }
        if let Type::PodList(element) = ty
            && !lower.pod_lists.contains(&element)
        {
            lower.pod_lists.push(element);
        }
    }
    let channels = lower.needs_channels
        || signature_types
            .iter()
            .any(|ty| ty.channel_payload().is_some());
    let mut prelude = format!(
        "#include <stdio.h>\n#include <stdlib.h>\n#include <stddef.h>\n#include <stdint.h>\n#include <stdbool.h>\n#include <string.h>\n#include <limits.h>\n#include <math.h>\n#include <time.h>\n#include <errno.h>\ntypedef {} SkInt;\n",
        options.int_width.c_type()
    );
    if options.target == CTarget::EspIdf {
        prelude.push_str("#include \"freertos/FreeRTOS.h\"\n#include \"freertos/task.h\"\n#include \"freertos/queue.h\"\n#include \"freertos/semphr.h\"\n#include \"esp_timer.h\"\n#include \"esp_attr.h\"\n#include \"esp_err.h\"\n#include \"driver/gptimer.h\"\n#include \"driver/gpio.h\"\n#include \"esp_intr_alloc.h\"\n#define SK_INTERRUPT_ATTR IRAM_ATTR\n");
        prelude.push_str(&format!("#define SKADI_STATIC_RUNTIME {}\n#define SKADI_TASK_STACK_BYTES {}\n#define SKADI_TASK_PRIORITY {}\n#define SKADI_TASK_CORE {}\n",usize::from(options.embedded.allocation==super::RuntimeAllocation::Static),options.embedded.task_stack_bytes,options.embedded.task_priority,if options.embedded.task_core<0 {"tskNO_AFFINITY".to_string()}else{options.embedded.task_core.to_string()}));
    }
    if options.target == CTarget::EspIdf {
        prelude.push_str(include_str!("unicode_static_slots.c"));
    }
    prelude.push_str("#include <float.h>\n");
    super::runtime_memory::emit_thread_local_support(&mut prelude);
    if lower.debug_probes {
        prelude.push_str("#if defined(_WIN32)\n#include <winsock2.h>\n#include <ws2tcpip.h>\n#include <windows.h>\n#else\n#include <pthread.h>\n#include <sys/socket.h>\n#include <netinet/in.h>\n#include <arpa/inet.h>\n#include <unistd.h>\n#endif\n");
        prelude.push_str(include_str!("debug_runtime.c"));
    }
    super::runtime_numbers::emit_numeric_runtime(&mut prelude, options.int_width);
    if lower.needs_range {
        prelude.push_str(include_str!("range_runtime.c"));
    }
    if lower.needs_math {
        super::runtime_numbers::emit_math_runtime(&mut prelude);
    }
    if lower.needs_bits {
        super::runtime_numbers::emit_bit_runtime(&mut prelude);
    }
    if lower.needs_wrapping {
        super::runtime_numbers::emit_wrapping_runtime(&mut prelude);
    }
    if lower.needs_unsigned_units {
        super::runtime_numbers::emit_unsigned_unit_runtime(&mut prelude);
    }
    super::runtime_vectors::emit_vector_declarations(&mut prelude);
    if lower.needs_applied {
        prelude.push_str(include_str!("applied_math.c"));
    }
    if lower.needs_vectors {
        super::runtime_vectors::emit_vector_runtime(&mut prelude, lower.needs_vector_lengths);
    }
    let visual = lower.needs_canvas_image
        || super::c::program_uses_visual_runtime(&program)
        || lower.pod_lists.iter().any(|element| {
            matches!(
                super::unicode_pod_lists::ELEMENTS[*element],
                Type::Color | Type::Rect | Type::Input | Type::MouseInput | Type::ButtonState
            )
        })
        || lower.channel_payloads.iter().any(|ty| {
            matches!(
                ty,
                Type::Color | Type::Rect | Type::Input | Type::MouseInput | Type::ButtonState
            )
        });
    let window = super::c::program_uses_window_runtime(&program);
    if (window || lower.needs_time) && options.target == CTarget::Desktop {
        prelude.push_str("\n#if defined(_WIN32)\n#include <windows.h>\n#endif\n");
    }
    if visual {
        if canvas_probe.is_some() {
            prelude.push_str("#define SK_CANVAS_OWNS_IMAGE_BATCH 1\n");
        }
        if lower.needs_window_run {
            prelude.push_str("#define SK_CANVAS_FRAME_STREAM 1\n");
        }
        super::runtime_visual::emit_visual_runtime(&mut prelude, window);
    }
    if lower.needs_time {
        super::runtime_time::emit_time_runtime(&mut prelude, options.target);
    }
    let tasks = lower.needs_tasks || !lower.task_entries.is_empty();
    if channels || tasks || lower.needs_interrupts {
        if options.target == CTarget::Desktop {
            prelude.push_str("\n#if defined(_WIN32)\n#include <windows.h>\n#else\n#include <pthread.h>\n#include <errno.h>\n#include <time.h>\n#endif\n");
        }
        super::runtime_tasks::emit_unicode_task_runtime(&mut prelude, options);
        if channels {
            super::runtime_channels::emit_unicode_channel_runtime_with_options(
                &mut prelude,
                options,
            );
        }
    }
    if lower.needs_interrupts {
        if options.target == CTarget::Desktop {
            prelude.push_str("#define SK_INTERRUPT_ATTR\n");
        }
        super::runtime_interrupts::emit_interrupt_runtime(&mut prelude, options.target);
    }
    super::unicode_texts::emit_codec(&mut prelude);
    prelude.push_str(super::temporaries::RUNTIME);
    super::runtime_memory::emit_unicode_memory_runtime(&mut prelude);
    super::unicode_texts::emit_text_runtime(&mut prelude, channels || tasks);
    if lower.needs_list_output {
        prelude.push_str(include_str!("list_output.c"));
    }
    if options.target == CTarget::EspIdf {
        prelude.push_str(include_str!("unicode_output_esp32.c"));
    }
    if lower.needs_display {
        prelude.push_str(include_str!("value_display.c"));
    }
    if visual {
        prelude.push_str(include_str!("unicode_canvas.c"));
        if window {
            prelude.push_str(include_str!("unicode_window.c"));
        }
    }
    if lower.needs_canvas_text {
        prelude.push_str(include_str!("canvas_text.c"));
        prelude.push_str("\nstatic SkCanvasTextView sk_canvas_unicode_text_argument(SkUnicodeTextArgument text) { return (SkCanvasTextView){text.view.data,text.view.info.bytes}; }\n");
    }
    if channels {
        super::unicode_texts::emit_text_payload_runtime(&mut prelude);
        prelude.push_str(if options.target == CTarget::EspIdf {
            include_str!("unicode_channels_esp.c")
        } else {
            include_str!("unicode_channels.c")
        });
    }
    prelude.push_str(include_str!("unicode_paths.c"));
    if lower.debug_probes {
        prelude.push_str(include_str!("unicode_debug_preview.c"));
    }
    prelude.push_str(include_str!("unicode_path_list.c"));
    prelude.push_str(include_str!("unicode_io.c"));
    prelude.push_str(include_str!("unicode_files.c"));
    if lower.needs_canvas_image {
        prelude.push_str(include_str!("canvas_image.c"));
        prelude.push_str(include_str!("unicode_image.c"));
    }
    if lower.needs_png_decoder {
        prelude.push_str("#define STB_IMAGE_IMPLEMENTATION\n#define STBI_ONLY_PNG\n");
        prelude.push_str(include_str!("stb_image.h"));
        prelude.push_str("\n#undef STB_IMAGE_IMPLEMENTATION\n#undef STBI_ONLY_PNG\n");
        prelude.push_str(include_str!("unicode_image_png.c"));
    }
    if let Some(probe) = canvas_probe {
        if !lower.needs_canvas_image {
            return Err("Canvas batch probe requires Image drawing".into());
        }
        prelude.push_str(include_str!("canvas_image_batch.c"));
        prelude.push('\n');
        prelude.push_str(include_str!("unicode_image_batch.c"));
        prelude.push('\n');
        prelude.push_str(probe);
        prelude.push('\n');
    }
    if lower.needs_interrupts {
        prelude.push_str(include_str!("unicode_interrupts.c"));
    }
    prelude.push_str(&ffi::declarations(&lower.records));
    prelude.push_str(&super::unicode_nominals::declarations(&lower.nominals));
    prelude.push_str(&super::unicode_pod_lists::emit(&lower.pod_lists));
    prelude.push_str(&super::unicode_pod_lists::emit_named(
        &lower
            .external_record_lists
            .iter()
            .map(|id| (format!("external_record_{id}"), Type::ExternalRecord(*id)))
            .collect::<Vec<_>>(),
    ));
    prelude.push_str(&super::unicode_pod_lists::emit_named(
        &lower
            .nominal_lists
            .iter()
            .map(|id| (format!("nominal_{id}"), Type::Nominal(*id)))
            .collect::<Vec<_>>(),
    ));
    let (uses_fs_list, uses_fs_is_dir, _) = super::c::program_uses_fs_runtime(&program);
    if uses_fs_list || uses_fs_is_dir || super::c::program_uses_fs_queries(&program) {
        prelude.push_str(include_str!("unicode_filesystem.c"));
    }
    if lower.needs_args {
        prelude.push_str(include_str!("unicode_arguments.c"));
        lower.output = lower.output.replace("int main(void) {","int main(int argc, char **argv) {\nsk_unicode_process_argc = argc; sk_unicode_process_argv = argv;");
    }
    if options.target == CTarget::EspIdf {
        lower.output = lower.output.replace(
            "int main(void) {",
            "static int sk_unicode_application(void) {",
        );
        lower
            .output
            .push_str("\nvoid app_main(void) { (void)sk_unicode_application(); }\n");
    }
    prelude.push_str("\ntypedef enum { SK_UNICODE_FAILURE_NONE, SK_UNICODE_FAILURE_MEMORY, SK_UNICODE_FAILURE_USER, SK_UNICODE_FAILURE_BOUNDS, SK_UNICODE_FAILURE_PLACEMENT, SK_UNICODE_FAILURE_SOURCE, SK_UNICODE_FAILURE_CHANNEL, SK_UNICODE_FAILURE_CHANNEL_FATAL, SK_UNICODE_FAILURE_VISUAL, SK_UNICODE_FAILURE_TASK_TIMEOUT, SK_UNICODE_FAILURE_TASK_FATAL, SK_UNICODE_FAILURE_TASK_WORKER, SK_UNICODE_FAILURE_VALUE, SK_UNICODE_FAILURE_EMPTY, SK_UNICODE_FAILURE_FOREIGN } SkUnicodeFailureKind;\ntypedef struct { SkUnicodeFailureKind kind; int64_t code; } SkUnicodeFailure;\nstatic SK_THREAD_LOCAL SkUnicodeFailure sk_unicode_failure;\nstatic SK_THREAD_LOCAL bool sk_unicode_timed_out;\n");
    if lower.needs_window_run {
        prelude.push_str(include_str!("canvas_window_run.c"));
    }
    prelude.push_str(error_details::DECLARATION);
    if lower.needs_error_details {
        prelude.push_str(&error_details::runtime(channels));
    }
    if tasks {
        prelude.push_str(include_str!("unicode_tasks.c"));
    }
    let payload_code = super::unicode_payload_channels::emit(&lower.channel_payloads);
    let record_code = super::unicode_records::emit(&lower.records, &lower.aggregate_lists)?;
    let output = guards::finalize(&lower.output, &lower.guard_counts);
    let c_code = format!(
        "{prelude}\n{record_code}\n{payload_code}\n{}\n{}\n{}",
        lower.literals, lower.interrupt_code, output
    );
    let markers = c_code
        .lines()
        .enumerate()
        .filter_map(|(line, text)| {
            text.strip_prefix("/* ")
                .and_then(|text| text.strip_suffix(" */"))
                .map(|id| (id.to_string(), line as u32 + 1))
        })
        .collect::<HashMap<_, _>>();
    for entry in &mut lower.source_map {
        entry.generated_start_line = markers[&entry.statement_id];
        entry.generated_end_line = markers[&format!("SK-END@{}", entry.statement_id)];
    }
    lower
        .source_map
        .sort_by_key(|entry| entry.generated_start_line);
    Ok(super::CodegenOutput {
        c_code,
        source_map: lower.source_map,
    })
}
