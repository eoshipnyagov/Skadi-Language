use std::cell::Cell;
use std::collections::{HashMap, HashSet};

use crate::ast_nodes::{
    BlockStatement, BorrowMode, Expression, ForLoopStyle, FunctionParam, LabelVariant, Program,
    Statement,
};
use crate::builtins::{
    Builtin, builtin_accepts_arity, builtin_arity_description, builtin_from_name,
};
use crate::diagnostics::{DiagnosticKind, format_diagnostic};
mod applied_math;
mod channels;
mod display;
mod entrypoint;
mod error_details;
mod memory_effects;
mod places;
mod ranges;
mod regions;
mod unicode_sources;
use regions::Origin;

#[derive(Clone, Debug, PartialEq, Eq)]
enum ValueType {
    ErrorInfo,
    ErrorReason,
    Int,
    I8,
    I16,
    I32,
    I64,
    U8,
    U16,
    U32,
    U64,
    Float,
    F64,
    Bool,
    Char,
    Symbol,
    Text,
    Path,
    Time,
    Duration,
    ByteSize,
    Angle,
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
    Canvas,
    Image,
    ImageFilter,
    Window,
    File,
    FileMode,
    Memory,
    Interrupt,
    Task(Option<Box<ValueType>>),
    Channel(Box<ValueType>),
    Buffer(Box<ValueType>),
    List(Box<ValueType>),
    Struct(String),
    ExternalResource(String),
    Label(String),
    Tag(String),
    NoValue,
    Unknown,
}

#[derive(Clone, Debug)]
struct FunctionSig {
    is_danger: bool,
    is_external: bool,
    return_type: Option<ValueType>,
    has_explicit_return: bool,
    param_types: Vec<ValueType>,
    param_borrows: Vec<BorrowMode>,
    return_origins: HashSet<Origin>,
    cleared_memory_params: HashSet<usize>,
}

#[derive(Clone)]
struct FnContext {
    is_danger: bool,
    return_type: Option<ValueType>,
    self_struct: Option<String>,
    is_task_context: bool,
    is_timed_error_context: bool,
    /// True for a real function or method body; false for top-level script recovery.
    is_function_context: bool,
}

#[derive(Clone, Debug, Default)]
struct MemoryBinding {
    is_external: bool,
    is_cleared: bool,
    clear_generation: usize,
    parent: Option<String>,
}

#[derive(Clone, Debug)]
struct TaskBinding {
    result_type: Option<ValueType>,
    waited: bool,
    stopped: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ResourceLifecycle {
    Open,
    MaybeClosed,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OwnershipState {
    Owned,
    MaybeMoved,
    Moved,
}

impl OwnershipState {
    fn merge(self, other: Self) -> Self {
        if self == other {
            self
        } else {
            Self::MaybeMoved
        }
    }
}

#[derive(Clone, Debug)]
struct OwnershipBinding {
    state: OwnershipState,
    moved_to: Option<String>,
}

impl ResourceLifecycle {
    fn merge(self, other: Self) -> Self {
        if self == other {
            self
        } else {
            Self::MaybeClosed
        }
    }
}

#[derive(Clone, Debug, Default)]
struct MemoryState {
    active_memory: Option<String>,
    active_placements: HashSet<String>,
    memories: HashMap<String, MemoryBinding>,
    variable_memory: HashMap<String, HashSet<String>>,
    invalidated_values: HashMap<String, HashSet<String>>,
    tasks: HashMap<String, TaskBinding>,
    channels: HashMap<String, ValueType>,
    channel_owners: HashSet<String>,
    resource_lifecycles: HashMap<String, ResourceLifecycle>,
    ownership: HashMap<String, OwnershipBinding>,
    interrupt_owners: HashSet<String>,
    constants: HashSet<String>,
    views: HashSet<String>,
    labels: HashMap<String, HashSet<String>>,
    tags: HashMap<String, HashSet<String>>,
    error_code_values: HashMap<String, i64>,
}

fn is_movable_resource(ty: &ValueType) -> bool {
    matches!(
        ty,
        ValueType::Canvas
            | ValueType::Image
            | ValueType::Window
            | ValueType::File
            | ValueType::Interrupt
            | ValueType::Channel(_)
            | ValueType::ExternalResource(_)
    )
}

fn requires_explicit_resource_mode(ty: &ValueType) -> bool {
    matches!(
        ty,
        ValueType::Canvas
            | ValueType::Image
            | ValueType::Window
            | ValueType::File
            | ValueType::Interrupt
            | ValueType::ExternalResource(_)
    )
}

fn merge_ownership_states(
    target: &mut MemoryState,
    branches: &[&MemoryState],
    original: &MemoryState,
) {
    for (name, original_binding) in &original.ownership {
        let mut branch_bindings = branches
            .iter()
            .map(|branch| branch.ownership.get(name).unwrap_or(original_binding));
        let first = branch_bindings.next().unwrap_or(original_binding);
        let merged = branch_bindings.fold(first.state, |state, binding| state.merge(binding.state));
        let moved_to = branches
            .iter()
            .filter_map(|branch| branch.ownership.get(name))
            .find_map(|binding| binding.moved_to.clone())
            .or_else(|| original_binding.moved_to.clone());
        target.ownership.insert(
            name.clone(),
            OwnershipBinding {
                state: merged,
                moved_to,
            },
        );
    }
}

fn require_owned_resource(state: &MemoryState, name: &str) -> Result<(), String> {
    let name = places::root(name);
    match state.ownership.get(name) {
        Some(OwnershipBinding {
            state: OwnershipState::Moved,
            moved_to,
        }) => Err(sem_err(
            SEM_INVALID_CONTEXT,
            format!(
                "resource '{}' was moved{} and is no longer available.",
                name,
                moved_to
                    .as_deref()
                    .map(|target| format!(" to '{target}'"))
                    .unwrap_or_default()
            ),
        )),
        Some(OwnershipBinding {
            state: OwnershipState::MaybeMoved,
            ..
        }) => Err(sem_err(
            SEM_INVALID_CONTEXT,
            format!(
                "resource '{}' is available only on some control-flow paths after a move; move it after the branch or keep all uses inside each branch.",
                name
            ),
        )),
        _ => Ok(()),
    }
}

fn mark_resource_moved(
    state: &mut MemoryState,
    name: &str,
    destination: impl Into<String>,
) -> Result<(), String> {
    require_owned_resource(state, name)?;
    let Some(binding) = state.ownership.get_mut(name) else {
        return Err(sem_err(
            SEM_INVALID_CONTEXT,
            format!("'move {}' requires an owning resource binding.", name),
        ));
    };
    binding.state = OwnershipState::Moved;
    binding.moved_to = Some(destination.into());
    Ok(())
}

fn ensure_loop_preserves_ownership(
    stmt: &Statement,
    original: &MemoryState,
    body: &MemoryState,
) -> Result<(), String> {
    for (name, original_binding) in &original.ownership {
        let body_state = body
            .ownership
            .get(name)
            .map(|binding| binding.state)
            .unwrap_or(original_binding.state);
        if body_state != original_binding.state {
            return Err(err_at_code(
                stmt,
                SEM_INVALID_CONTEXT,
                format!(
                    "resource '{}' cannot be moved from a repeating loop body; create the owner inside the iteration, return immediately, or move it after the loop.",
                    name
                ),
            ));
        }
    }
    Ok(())
}

fn merge_resource_lifecycles(
    target: &mut MemoryState,
    branches: &[&MemoryState],
    original: &MemoryState,
) {
    for name in original.variable_memory.keys() {
        let mut dependencies = HashSet::new();
        let mut invalidated = HashSet::new();
        for branch in branches {
            dependencies.extend(
                branch
                    .variable_memory
                    .get(name)
                    .cloned()
                    .unwrap_or_default(),
            );
            invalidated.extend(
                branch
                    .invalidated_values
                    .get(name)
                    .cloned()
                    .unwrap_or_default(),
            );
        }
        if dependencies.is_empty() {
            target.variable_memory.remove(name);
        } else {
            target.variable_memory.insert(name.clone(), dependencies);
        }
        if invalidated.is_empty() {
            target.invalidated_values.remove(name);
        } else {
            target.invalidated_values.insert(name.clone(), invalidated);
        }
    }
    for (name, original_binding) in &original.memories {
        if let Some(binding) = target.memories.get_mut(name) {
            binding.clear_generation = branches
                .iter()
                .map(|branch| {
                    branch
                        .memories
                        .get(name)
                        .unwrap_or(original_binding)
                        .clear_generation
                })
                .max()
                .unwrap_or(original_binding.clear_generation);
            binding.is_cleared = branches.iter().any(|branch| {
                branch
                    .memories
                    .get(name)
                    .unwrap_or(original_binding)
                    .is_cleared
            });
        }
    }
    for (name, original_state) in &original.resource_lifecycles {
        let mut branch_states = branches.iter().map(|branch| {
            branch
                .resource_lifecycles
                .get(name)
                .copied()
                .unwrap_or(*original_state)
        });
        let first = branch_states.next().unwrap_or(*original_state);
        let merged = branch_states.fold(first, ResourceLifecycle::merge);
        target.resource_lifecycles.insert(name.clone(), merged);
    }
    merge_ownership_states(target, branches, original);
}

fn require_open_resource(state: &MemoryState, name: &str, operation: &str) -> Result<(), String> {
    require_owned_resource(state, name)?;
    match state.resource_lifecycles.get(name) {
        Some(ResourceLifecycle::MaybeClosed) => Err(sem_err(
            SEM_INVALID_CONTEXT,
            format!(
                "resource '{}' may be closed before '{}'; handle the operation with 'on error' or restructure the control flow.",
                name, operation
            ),
        )),
        Some(ResourceLifecycle::Closed) => Err(sem_err(
            SEM_INVALID_CONTEXT,
            format!(
                "resource '{}' is already closed before '{}'; handle the operation with 'on error'.",
                name, operation
            ),
        )),
        _ => Ok(()),
    }
}

fn is_file_mode_variant(name: &str) -> bool {
    matches!(name, "Read" | "Write" | "Append" | "ReadWrite")
}

fn is_key_variant(name: &str) -> bool {
    (name.len() == 1 && name.as_bytes()[0].is_ascii_uppercase())
        || name
            .strip_prefix("Digit")
            .is_some_and(|digit| digit.len() == 1 && digit.as_bytes()[0].is_ascii_digit())
        || matches!(
            name,
            "Space"
                | "Escape"
                | "Enter"
                | "Tab"
                | "Backspace"
                | "Left"
                | "Right"
                | "Up"
                | "Down"
                | "Shift"
                | "Control"
                | "Alt"
        )
        || name
            .strip_prefix('F')
            .and_then(|number| number.parse::<u8>().ok())
            .is_some_and(|number| (1..=12).contains(&number))
}

fn is_mouse_button_variant(name: &str) -> bool {
    matches!(name, "Left" | "Middle" | "Right")
}

fn is_interrupt_edge_expression(expression: &Expression) -> bool {
    matches!(
        expression,
        Expression::MemberAccess { base, field }
            if base == "InterruptEdge"
                && matches!(field.as_str(), "Rising" | "Falling" | "Change" | "Low" | "High")
    )
}

fn is_gpio_pull_expression(expression: &Expression) -> bool {
    matches!(
        expression,
        Expression::MemberAccess { base, field }
            if base == "GpioPull" && matches!(field.as_str(), "None" | "Up" | "Down")
    )
}

#[allow(clippy::too_many_arguments)]
fn validate_file_open_call(
    args: &[Expression],
    scope: &HashMap<String, ValueType>,
    memory_state: &MemoryState,
    functions: &HashMap<String, FunctionSig>,
    structs: &HashMap<String, StructInfo>,
    fn_ctx: Option<&FnContext>,
) -> Result<(), String> {
    if args.len() != 2 {
        return Err(sem_err(
            SEM_ARG_COUNT,
            format!("fs.open expects 2 arguments, got {}.", args.len()),
        ));
    }
    let path_ty = infer_expression_type(&args[0], scope, memory_state, functions, structs, fn_ctx)?;
    if !is_legacy_byte_string(&path_ty) {
        return Err(sem_err(
            SEM_ARG_TYPE,
            format!("fs.open path expects Text or Path, got {:?}.", path_ty),
        ));
    }
    let mode_ty = infer_expression_type(&args[1], scope, memory_state, functions, structs, fn_ctx)?;
    if mode_ty != ValueType::FileMode {
        return Err(sem_err(
            SEM_ARG_TYPE,
            format!("fs.open mode expects FileMode, got {:?}.", mode_ty),
        ));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn validate_file_method_call(
    file_name: &str,
    method: &str,
    args: &[Expression],
    scope: &HashMap<String, ValueType>,
    memory_state: &MemoryState,
    functions: &HashMap<String, FunctionSig>,
    structs: &HashMap<String, StructInfo>,
    fn_ctx: Option<&FnContext>,
) -> Result<ValueType, String> {
    if scope.get(file_name) != Some(&ValueType::File) {
        return Err(sem_err(
            SEM_TYPE_MISMATCH,
            format!(
                "file operation '{}.{}' requires File receiver.",
                file_name, method
            ),
        ));
    }
    require_open_resource(memory_state, file_name, method)?;
    if memory_state.views.contains(file_name) {
        return Err(sem_err(
            SEM_INVALID_CONTEXT,
            format!(
                "view parameter '{}' cannot call cursor-mutating File method '{}'.",
                file_name, method
            ),
        ));
    }
    match method {
        "read_all" => {
            if !args.is_empty() {
                return Err(sem_err(
                    SEM_ARG_COUNT,
                    format!("File.read_all expects 0 arguments, got {}.", args.len()),
                ));
            }
            Ok(ValueType::Text)
        }
        "write" => {
            if args.len() != 1 {
                return Err(sem_err(
                    SEM_ARG_COUNT,
                    format!("File.write expects 1 argument, got {}.", args.len()),
                ));
            }
            let data_ty =
                infer_expression_type(&args[0], scope, memory_state, functions, structs, fn_ctx)?;
            if !is_legacy_byte_string(&data_ty)
                || (unicode_sources::enabled() && data_ty != ValueType::Text)
            {
                return Err(sem_err(
                    SEM_ARG_TYPE,
                    format!("File.write expects Text, got {:?}.", data_ty),
                ));
            }
            Ok(ValueType::Unknown)
        }
        "close" => {
            if !args.is_empty() {
                return Err(sem_err(
                    SEM_ARG_COUNT,
                    format!("File.close expects 0 arguments, got {}.", args.len()),
                ));
            }
            if !memory_state.resource_lifecycles.contains_key(file_name) {
                return Err(sem_err(
                    SEM_INVALID_CONTEXT,
                    format!(
                        "only owning File binding may close '{}'; borrowed File parameters cannot close their owner.",
                        file_name
                    ),
                ));
            }
            Ok(ValueType::Unknown)
        }
        _ => Err(sem_err(
            SEM_UNKNOWN_FUNCTION,
            format!("unknown File method '{}.{}'.", file_name, method),
        )),
    }
}

fn ensure_external_resources_consumed(
    scope: &HashMap<String, ValueType>,
    state: &MemoryState,
    only_new_since: Option<&HashSet<String>>,
) -> Result<(), String> {
    for (name, binding) in &state.ownership {
        if only_new_since.is_some_and(|existing| existing.contains(name)) {
            continue;
        }
        if !matches!(scope.get(name), Some(ValueType::ExternalResource(_))) {
            continue;
        }
        match binding.state {
            OwnershipState::Moved => {}
            OwnershipState::Owned => {
                return Err(sem_err(
                    SEM_INVALID_CONTEXT,
                    format!(
                        "external resource '{}' must be passed to a 'move' parameter before leaving its owning scope.",
                        name
                    ),
                ));
            }
            OwnershipState::MaybeMoved => {
                return Err(sem_err(
                    SEM_INVALID_CONTEXT,
                    format!(
                        "external resource '{}' is consumed only on some control-flow paths; pass it to a 'move' parameter on every path.",
                        name
                    ),
                ));
            }
        }
    }
    Ok(())
}

fn read_only_binding_kind(state: &MemoryState, name: &str) -> Option<&'static str> {
    let name = places::root(name);
    if state.views.contains(name) {
        Some("view parameter")
    } else if state.constants.contains(name) {
        Some("constant binding")
    } else {
        None
    }
}

#[derive(Clone, Debug)]
struct StructInfo {
    fields: HashMap<String, ValueType>,
    hidden_fields: std::collections::HashSet<String>,
    methods: HashMap<String, FunctionSig>,
    read_only_methods: HashSet<String>,
    is_external_resource: bool,
}

const SEM_REDECLARATION: &str = "SC-SEM-010";
const SEM_INVALID_INIT: &str = "SC-SEM-011";
const SEM_USE_BEFORE_DEF: &str = "SC-SEM-012";
const SEM_TYPE_MISMATCH: &str = "SC-SEM-020";
const SEM_UNKNOWN_FUNCTION: &str = "SC-SEM-030";
const SEM_ARG_COUNT: &str = "SC-SEM-031";
const SEM_ARG_TYPE: &str = "SC-SEM-032";
const SEM_BUILTIN_ARG: &str = "SC-SEM-033";
const SEM_INVALID_CONTEXT: &str = "SC-SEM-040";
const SEM_RETURN_RULE: &str = "SC-SEM-050";
const SEM_ERRORCODE_RULE: &str = "SC-SEM-051";
const SEM_MEMORY_RULE: &str = "SC-SEM-060";
const SEM_MEMORY_LIFETIME: &str = "SC-SEM-061";
const SEM_MEMORY_CAPABILITY: &str = "SC-SEM-062";
const SEM_TASK_RULE: &str = "SC-SEM-070";
const SEM_TASK_CAPABILITY: &str = "SC-SEM-071";
const SEM_CHANNEL_RULE: &str = "SC-SEM-080";
const SEM_INTERNAL: &str = "SC-SEM-900";

fn statement_loc(stmt: &Statement) -> Option<(u32, u32)> {
    match stmt {
        Statement::VarDecl { loc, .. }
        | Statement::MemoryDecl { loc, .. }
        | Statement::Assignment { loc, .. }
        | Statement::IndexAssignment { loc, .. }
        | Statement::IncDec { loc, .. }
        | Statement::FieldAssignment { loc, .. }
        | Statement::FunctionDef { loc, .. }
        | Statement::IfStatement { loc, .. }
        | Statement::ForLoop { loc, .. }
        | Statement::WhenBlock { loc, .. }
        | Statement::WhileLoop { loc, .. }
        | Statement::LoopStatement { loc, .. }
        | Statement::BreakStatement { loc }
        | Statement::ContinueStatement { loc }
        | Statement::PassStatement { loc }
        | Statement::LabelDecl { loc, .. }
        | Statement::TagDecl { loc, .. }
        | Statement::StructDecl { loc, .. }
        | Statement::OnBlock { loc, .. }
        | Statement::DangerAssignOnError { loc, .. }
        | Statement::DangerCallOnError { loc, .. }
        | Statement::ListPush { loc, .. }
        | Statement::ListPopOnError { loc, .. }
        | Statement::PlaceIn { loc, .. }
        | Statement::MemoryClear { loc, .. }
        | Statement::StopTask { loc, .. }
        | Statement::ReturnError { loc, .. }
        | Statement::ReturnStatement { loc, .. }
        | Statement::ExpressionStatement { loc, .. }
        | Statement::BlockStatement { loc, .. }
        | Statement::OnErrorBlock { loc, .. } => Some((loc.line, loc.column)),
    }
}

thread_local! {
    static CURRENT_SEMANTIC_LOCATION: Cell<Option<(u32, u32)>> = const { Cell::new(None) };
}

fn current_semantic_location() -> Option<(u32, u32)> {
    CURRENT_SEMANTIC_LOCATION.with(|location| location.get())
}

fn set_semantic_location(location: Option<(u32, u32)>) {
    CURRENT_SEMANTIC_LOCATION.with(|current| current.set(location));
}

fn sem_err(code: &'static str, msg: String) -> String {
    match current_semantic_location() {
        Some((line, col)) => format_diagnostic(
            DiagnosticKind::Semantic,
            Some(code),
            msg,
            Some(line),
            Some(col),
            None,
        ),
        None => format_diagnostic(DiagnosticKind::Semantic, Some(code), msg, None, None, None),
    }
}

fn sem_err_at(line: u32, col: u32, code: &'static str, msg: String) -> String {
    format_diagnostic(
        DiagnosticKind::Semantic,
        Some(code),
        msg,
        Some(line),
        Some(col),
        None,
    )
}

fn is_external_abi_type_name(name: &str) -> bool {
    matches!(
        name,
        "i8" | "i16"
            | "i32"
            | "i64"
            | "u8"
            | "u16"
            | "u32"
            | "u64"
            | "f32"
            | "f64"
            | "Bool"
            | "Char"
    )
}

fn is_external_abi_value_type(
    name: &str,
    external_structs: &std::collections::HashSet<String>,
) -> bool {
    if is_external_abi_type_name(name) {
        return true;
    }
    let unqualified = name.rsplit('.').next().unwrap_or(name);
    external_structs.contains(unqualified)
}

fn external_buffer_element(name: &str) -> Option<&str> {
    name.strip_prefix("Buffer(")
        .and_then(|inner| inner.strip_suffix(')'))
        .map(str::trim)
}

fn err_at_code(stmt: &Statement, code: &'static str, msg: String) -> String {
    if let Some((line, col)) = statement_loc(stmt) {
        format_diagnostic(
            DiagnosticKind::Semantic,
            Some(code),
            msg,
            Some(line),
            Some(col),
            None,
        )
    } else {
        sem_err(code, msg)
    }
}

pub fn semantic_analyze(program: &Program) -> Result<(), String> {
    unicode_sources::analyze(program, false)
}

pub(crate) fn semantic_analyze_unicode_sources(program: &Program) -> Result<(), String> {
    unicode_sources::analyze(program, true)
}

fn semantic_analyze_impl(program: &Program) -> Result<(), String> {
    entrypoint::validate(program)?;
    error_details::validate_names(program)?;
    let mut functions: HashMap<String, FunctionSig> = HashMap::new();
    let mut labels: HashMap<String, Vec<LabelVariant>> = HashMap::new();
    let mut tags: HashMap<String, Vec<String>> = HashMap::new();
    let mut structs: HashMap<String, StructInfo> = HashMap::new();
    let external_structs: std::collections::HashSet<String> = program
        .statements
        .iter()
        .filter_map(|statement| match statement {
            Statement::StructDecl {
                name,
                is_external: true,
                is_resource: false,
                ..
            } => Some(name.clone()),
            _ => None,
        })
        .collect();
    let external_resources: std::collections::HashSet<String> = program
        .statements
        .iter()
        .filter_map(|statement| match statement {
            Statement::StructDecl {
                name,
                is_external: true,
                is_resource: true,
                ..
            } => Some(name.clone()),
            _ => None,
        })
        .collect();
    let task_context_functions = collect_task_context_functions(&program.statements);

    for stmt in &program.statements {
        if matches!(stmt, Statement::StructDecl { name, .. } | Statement::LabelDecl { name, .. } | Statement::TagDecl { name, .. } if name == "Symbol")
        {
            return Err(err_at_code(
                stmt,
                SEM_INVALID_CONTEXT,
                "type name 'Symbol' is reserved for the built-in Unicode scalar type.".to_string(),
            ));
        }
        if let Statement::FunctionDef {
            name,
            is_danger,
            returns,
            params,
            uses_returns_keyword: _,
            is_local,
            is_external,
            ..
        } = stmt
        {
            if *is_external {
                if name == "main" || builtin_from_name(name).is_some() {
                    return Err(err_at_code(
                        stmt,
                        SEM_INVALID_CONTEXT,
                        format!("external function name '{}' is reserved by Skadi.", name),
                    ));
                }
                for parameter in params {
                    let Some(parameter_type) = parameter.param_type.as_deref() else {
                        return Err(err_at_code(
                            stmt,
                            SEM_INVALID_CONTEXT,
                            format!(
                                "external parameter '{}' requires an explicit fixed ABI type.",
                                parameter.name
                            ),
                        ));
                    };
                    let short_type = parameter_type.rsplit('.').next().unwrap_or(parameter_type);
                    if external_resources.contains(short_type) {
                        if parameter.borrow == BorrowMode::Value {
                            return Err(err_at_code(
                                stmt,
                                SEM_INVALID_CONTEXT,
                                format!(
                                    "external resource parameter '{}' must use 'view', 'edit', or 'move'.",
                                    parameter.name
                                ),
                            ));
                        }
                    } else if let Some(element) = external_buffer_element(parameter_type) {
                        if !is_external_abi_type_name(element) {
                            return Err(err_at_code(
                                stmt,
                                SEM_INVALID_CONTEXT,
                                format!(
                                    "external buffer parameter '{}' uses unsupported element type '{}'; use a fixed scalar ABI type.",
                                    parameter.name, element
                                ),
                            ));
                        }
                        if !matches!(parameter.borrow, BorrowMode::View | BorrowMode::EditMutable) {
                            return Err(err_at_code(
                                stmt,
                                SEM_INVALID_CONTEXT,
                                format!(
                                    "external buffer parameter '{}' requires 'view Buffer({})' or 'edit Buffer({})'.",
                                    parameter.name, element, element
                                ),
                            ));
                        }
                    } else if !is_external_abi_value_type(parameter_type, &external_structs) {
                        return Err(err_at_code(
                            stmt,
                            SEM_INVALID_CONTEXT,
                            format!(
                                "external parameter '{}' uses unsupported ABI type '{}'; use a fixed scalar or an 'external struct'.",
                                parameter.name, parameter_type
                            ),
                        ));
                    } else if parameter.borrow != BorrowMode::Value {
                        return Err(err_at_code(
                            stmt,
                            SEM_INVALID_CONTEXT,
                            format!(
                                "external value parameter '{}' must be passed by value; only Buffer(T) supports 'view' or 'edit'.",
                                parameter.name
                            ),
                        ));
                    }
                }
                if let Some(return_type) = returns.as_deref()
                    && !is_external_abi_value_type(return_type, &external_structs)
                    && !external_resources
                        .contains(return_type.rsplit('.').next().unwrap_or(return_type))
                {
                    return Err(err_at_code(
                        stmt,
                        SEM_INVALID_CONTEXT,
                        format!(
                            "external function '{}' uses unsupported return ABI type '{}'; omit 'returns' for void or use a fixed scalar or 'external struct'.",
                            name, return_type
                        ),
                    ));
                }
            }
            if let Some(return_name) = returns.as_deref() {
                let return_ty = parse_type_name_with_resources(return_name, &external_resources);
                if matches!(return_ty, ValueType::Buffer(_)) {
                    return Err(err_at_code(
                        stmt,
                        SEM_INVALID_CONTEXT,
                        "Buffer(T) is a call-scoped external parameter and cannot be returned."
                            .to_string(),
                    ));
                }
                ensure_memory_type_allowed(stmt, &return_ty, "function return type", false)?;
                ensure_task_type_allowed(stmt, &return_ty, "function return type", false)?;
                ensure_channel_type_allowed(
                    stmt,
                    &return_ty,
                    "function return type",
                    matches!(return_ty, ValueType::Channel(_)),
                )?;
            }
            for param in params {
                if let Some(param_name) = param.param_type.as_deref() {
                    let param_ty = parse_type_name_with_resources(param_name, &external_resources);
                    if matches!(param_ty, ValueType::Buffer(_)) && !*is_external {
                        return Err(err_at_code(
                            stmt,
                            SEM_INVALID_CONTEXT,
                            "Buffer(T) is available only as a 'view' or 'edit' external function parameter."
                                .to_string(),
                        ));
                    }
                    if requires_explicit_resource_mode(&param_ty)
                        && param.borrow == BorrowMode::Value
                    {
                        return Err(err_at_code(
                            stmt,
                            SEM_INVALID_CONTEXT,
                            format!(
                                "resource parameter '{}' must use 'edit', 'view', or 'move'.",
                                param.name
                            ),
                        ));
                    }
                    if param.borrow == BorrowMode::Move && !is_movable_resource(&param_ty) {
                        return Err(err_at_code(
                            stmt,
                            SEM_INVALID_CONTEXT,
                            format!(
                                "'move' parameter '{}' requires an owning resource type, got {:?}.",
                                param.name, param_ty
                            ),
                        ));
                    }
                    ensure_memory_type_allowed(
                        stmt,
                        &param_ty,
                        "function parameter type",
                        param_ty == ValueType::Memory,
                    )?;
                    ensure_task_type_allowed(stmt, &param_ty, "function parameter type", false)?;
                    ensure_channel_type_allowed(
                        stmt,
                        &param_ty,
                        "function parameter type",
                        matches!(param_ty, ValueType::Channel(_)),
                    )?;
                }
            }
            if !*is_local
                && (functions.contains_key(name)
                    || labels.contains_key(name)
                    || structs.contains_key(name))
            {
                return Err(err_at_code(
                    stmt,
                    SEM_REDECLARATION,
                    format!(
                        "top-level symbol collision for '{}'. use distinct names or qualification.",
                        name
                    ),
                ));
            }
            functions.insert(
                name.clone(),
                FunctionSig {
                    return_origins: HashSet::new(),
                    cleared_memory_params: HashSet::new(),
                    is_danger: *is_danger,
                    is_external: *is_external,
                    return_type: returns.as_deref().map(parse_type_name),
                    has_explicit_return: returns.is_some(),
                    param_types: params
                        .iter()
                        .map(|param| {
                            param
                                .param_type
                                .as_deref()
                                .map(|name| {
                                    parse_type_name_with_resources(name, &external_resources)
                                })
                                .unwrap_or(ValueType::Int)
                        })
                        .collect(),
                    param_borrows: params.iter().map(|param| param.borrow).collect(),
                },
            );
        }
        if let Statement::LabelDecl {
            name,
            variants,
            is_local,
            ..
        } = stmt
        {
            if !*is_local
                && (functions.contains_key(name)
                    || labels.contains_key(name)
                    || tags.contains_key(name)
                    || structs.contains_key(name))
            {
                return Err(err_at_code(
                    stmt,
                    SEM_REDECLARATION,
                    format!(
                        "top-level symbol collision for '{}'. use distinct names or qualification.",
                        name
                    ),
                ));
            }
            labels.insert(name.clone(), variants.clone());
        }
        if let Statement::TagDecl {
            name,
            variants,
            is_local,
            ..
        } = stmt
        {
            if !*is_local
                && (functions.contains_key(name)
                    || labels.contains_key(name)
                    || tags.contains_key(name)
                    || structs.contains_key(name))
            {
                return Err(err_at_code(
                    stmt,
                    SEM_REDECLARATION,
                    format!(
                        "top-level symbol collision for '{}'. use distinct names or qualification.",
                        name
                    ),
                ));
            }
            tags.insert(name.clone(), variants.clone());
        }
        if let Statement::StructDecl {
            name,
            fields,
            methods,
            is_local,
            is_external,
            is_resource,
            ..
        } = stmt
        {
            if !*is_local
                && (functions.contains_key(name)
                    || labels.contains_key(name)
                    || tags.contains_key(name)
                    || structs.contains_key(name))
            {
                return Err(err_at_code(
                    stmt,
                    SEM_REDECLARATION,
                    format!(
                        "top-level symbol collision for '{}'. use distinct names or qualification.",
                        name
                    ),
                ));
            }
            if *is_external {
                if *is_local {
                    return Err(err_at_code(
                        stmt,
                        SEM_INVALID_CONTEXT,
                        format!("external struct '{}' cannot be local.", name),
                    ));
                }
                if *is_resource && (!fields.is_empty() || !methods.is_empty()) {
                    return Err(err_at_code(
                        stmt,
                        SEM_INVALID_CONTEXT,
                        format!(
                            "external resource '{}' is opaque and cannot declare fields or methods.",
                            name
                        ),
                    ));
                }
                if !*is_resource && fields.is_empty() {
                    return Err(err_at_code(
                        stmt,
                        SEM_INVALID_CONTEXT,
                        format!("external struct '{}' requires at least one field.", name),
                    ));
                }
                if !*is_resource && !methods.is_empty() {
                    return Err(err_at_code(
                        stmt,
                        SEM_INVALID_CONTEXT,
                        format!(
                            "external struct '{}' cannot declare methods; wrap behavior in Skadi functions.",
                            name
                        ),
                    ));
                }
                let mut field_names = std::collections::HashSet::new();
                for field in fields {
                    if field.is_hidden {
                        return Err(err_at_code(
                            stmt,
                            SEM_INVALID_CONTEXT,
                            format!(
                                "external struct '{}' field '{}' cannot be hidden.",
                                name, field.name
                            ),
                        ));
                    }
                    if !is_external_abi_type_name(&field.field_type) {
                        return Err(err_at_code(
                            stmt,
                            SEM_INVALID_CONTEXT,
                            format!(
                                "external struct '{}' field '{}' uses unsupported ABI type '{}'; use fixed-width integers, f32/f64, Bool, or Char.",
                                name, field.name, field.field_type
                            ),
                        ));
                    }
                    if !field_names.insert(field.name.as_str()) {
                        return Err(err_at_code(
                            stmt,
                            SEM_REDECLARATION,
                            format!(
                                "external struct '{}' declares field '{}' more than once.",
                                name, field.name
                            ),
                        ));
                    }
                }
            }
            let mut fmap = HashMap::new();
            let mut hidden = std::collections::HashSet::new();
            for f in fields {
                let field_ty = parse_type_name_with_resources(&f.field_type, &external_resources);
                if matches!(field_ty, ValueType::ExternalResource(_)) {
                    return Err(err_at_code(
                        stmt,
                        SEM_INVALID_CONTEXT,
                        format!(
                            "struct field '{}' cannot own an external resource; keep the handle in a separate binding.",
                            f.name
                        ),
                    ));
                }
                if is_movable_resource(&field_ty) {
                    return Err(err_at_code(
                        stmt,
                        SEM_INVALID_CONTEXT,
                        format!(
                            "struct field '{}' cannot own a resource; keep the handle in a separate binding and transfer it with 'move'.",
                            f.name
                        ),
                    ));
                }
                ensure_memory_type_allowed(stmt, &field_ty, "struct field type", false)?;
                ensure_task_type_allowed(stmt, &field_ty, "struct field type", false)?;
                ensure_channel_type_allowed(stmt, &field_ty, "struct field type", false)?;
                fmap.insert(f.name.clone(), field_ty);
                if f.is_hidden {
                    hidden.insert(f.name.clone());
                }
            }
            let mut mmap = HashMap::new();
            for m in methods {
                if let Some(return_name) = m.returns.as_deref() {
                    let return_ty =
                        parse_type_name_with_resources(return_name, &external_resources);
                    ensure_memory_type_allowed(
                        stmt,
                        &return_ty,
                        "struct method return type",
                        false,
                    )?;
                    ensure_task_type_allowed(stmt, &return_ty, "struct method return type", false)?;
                    ensure_channel_type_allowed(
                        stmt,
                        &return_ty,
                        "struct method return type",
                        matches!(return_ty, ValueType::Channel(_)),
                    )?;
                }
                for param in &m.params {
                    if let Some(param_name) = param.param_type.as_deref() {
                        let param_ty =
                            parse_type_name_with_resources(param_name, &external_resources);
                        if requires_explicit_resource_mode(&param_ty)
                            && param.borrow == BorrowMode::Value
                        {
                            return Err(err_at_code(
                                stmt,
                                SEM_INVALID_CONTEXT,
                                format!(
                                    "resource parameter '{}' must use 'edit', 'view', or 'move'.",
                                    param.name
                                ),
                            ));
                        }
                        if param.borrow == BorrowMode::Move && !is_movable_resource(&param_ty) {
                            return Err(err_at_code(
                                stmt,
                                SEM_INVALID_CONTEXT,
                                format!(
                                    "'move' parameter '{}' requires an owning resource type, got {:?}.",
                                    param.name, param_ty
                                ),
                            ));
                        }
                        ensure_memory_type_allowed(
                            stmt,
                            &param_ty,
                            "struct method parameter type",
                            param_ty == ValueType::Memory,
                        )?;
                        ensure_task_type_allowed(
                            stmt,
                            &param_ty,
                            "struct method parameter type",
                            false,
                        )?;
                        ensure_channel_type_allowed(
                            stmt,
                            &param_ty,
                            "struct method parameter type",
                            matches!(param_ty, ValueType::Channel(_)),
                        )?;
                    }
                }
                mmap.insert(
                    m.name.clone(),
                    FunctionSig {
                        return_origins: HashSet::new(),
                        cleared_memory_params: HashSet::new(),
                        is_danger: m.is_danger,
                        is_external: false,
                        return_type: m
                            .returns
                            .as_deref()
                            .map(|name| parse_type_name_with_resources(name, &external_resources)),
                        has_explicit_return: m.returns.is_some(),
                        param_types: m
                            .params
                            .iter()
                            .map(|param| {
                                param
                                    .param_type
                                    .as_deref()
                                    .map(|name| {
                                        parse_type_name_with_resources(name, &external_resources)
                                    })
                                    .unwrap_or(ValueType::Int)
                            })
                            .collect(),
                        param_borrows: m.params.iter().map(|param| param.borrow).collect(),
                    },
                );
            }
            structs.insert(
                name.clone(),
                StructInfo {
                    fields: fmap,
                    hidden_fields: hidden,
                    methods: mmap,
                    read_only_methods: HashSet::new(),
                    is_external_resource: *is_resource,
                },
            );
        }
    }

    for signature in crate::receiver_effects::read_only_methods(program) {
        if let Some((owner, method)) = signature.rsplit_once('.')
            && let Some(info) = structs.get_mut(owner)
        {
            info.read_only_methods.insert(method.to_string());
        }
    }
    let nominal_types: HashMap<String, ValueType> = labels
        .keys()
        .map(|name| (name.clone(), ValueType::Label(name.clone())))
        .chain(
            tags.keys()
                .map(|name| (name.clone(), ValueType::Tag(name.clone()))),
        )
        .collect();

    // User-defined nominal types may be declared after functions. Resolve function
    // signatures again once the complete struct table is available.
    for stmt in &program.statements {
        if let Statement::FunctionDef {
            name,
            returns,
            params,
            ..
        } = stmt
            && let Some(sig) = functions.get_mut(name)
        {
            sig.return_type = returns
                .as_deref()
                .map(|name| parse_declared_type_name(name, &structs, &nominal_types));
            sig.param_types = params
                .iter()
                .map(|param| {
                    param
                        .param_type
                        .as_deref()
                        .map(|name| parse_declared_type_name(name, &structs, &nominal_types))
                        .unwrap_or(ValueType::Int)
                })
                .collect();
        }
    }

    let resolved_structs = structs.clone();
    for statement in &program.statements {
        if let Statement::StructDecl {
            name,
            methods,
            fields,
            ..
        } = statement
        {
            if let Some(info) = structs.get_mut(name) {
                for field in fields {
                    info.fields.insert(
                        field.name.clone(),
                        parse_declared_type_name(
                            &field.field_type,
                            &resolved_structs,
                            &nominal_types,
                        ),
                    );
                }
            }
            for method in methods {
                if let Some(sig) = structs
                    .get_mut(name)
                    .and_then(|info| info.methods.get_mut(&method.name))
                {
                    sig.return_type = method
                        .returns
                        .as_deref()
                        .map(|ty| parse_declared_type_name(ty, &resolved_structs, &nominal_types));
                    sig.param_types = method
                        .params
                        .iter()
                        .map(|param| {
                            param
                                .param_type
                                .as_deref()
                                .map(|ty| {
                                    parse_declared_type_name(ty, &resolved_structs, &nominal_types)
                                })
                                .unwrap_or(ValueType::Int)
                        })
                        .collect();
                }
            }
        }
    }
    regions::infer_contracts(program, &mut functions, &mut structs, &nominal_types);
    validate_nominal_sets(&labels, &tags)?;
    let label_names: HashMap<String, Vec<String>> = labels
        .iter()
        .map(|(name, variants)| {
            (
                name.clone(),
                variants
                    .iter()
                    .map(|variant| variant.name.clone())
                    .collect(),
            )
        })
        .collect();

    let mut scope: HashMap<String, ValueType> = HashMap::new();
    let mut memory_state = MemoryState {
        labels: labels
            .iter()
            .map(|(name, variants)| {
                (
                    name.clone(),
                    variants
                        .iter()
                        .map(|variant| variant.name.clone())
                        .collect(),
                )
            })
            .collect(),
        tags: tags
            .iter()
            .map(|(name, variants)| (name.clone(), variants.iter().cloned().collect()))
            .collect(),
        error_code_values: labels
            .get("ErrorCode")
            .map(|variants| {
                variants
                    .iter()
                    .map(|variant| (variant.name.clone(), variant.discriminant))
                    .collect()
            })
            .unwrap_or_default(),
        ..MemoryState::default()
    };
    analyze_statements(
        &program.statements,
        &mut scope,
        &mut memory_state,
        &functions,
        &label_names,
        &structs,
        &task_context_functions,
        None,
        false,
    )?;
    ensure_external_resources_consumed(&scope, &memory_state, None)?;
    validate_task_lifecycle(program)
}

pub fn semantic_style_warnings(program: &Program) -> Vec<String> {
    let user_types: std::collections::HashSet<String> = program
        .statements
        .iter()
        .filter_map(|s| match s {
            Statement::StructDecl { name, .. } | Statement::LabelDecl { name, .. } => {
                Some(name.clone())
            }
            _ => None,
        })
        .collect();

    fn is_known_type_name(type_name: &str, user_types: &std::collections::HashSet<String>) -> bool {
        if type_name == "Task" {
            return true;
        }
        if let Some(inner) = type_name
            .strip_prefix("Task(")
            .and_then(|s| s.strip_suffix(')'))
        {
            return is_known_type_name(inner.trim(), user_types);
        }
        if let Some(inner) = type_name
            .strip_prefix("Channel(")
            .and_then(|s| s.strip_suffix(')'))
        {
            return is_known_type_name(inner.trim(), user_types);
        }
        if user_types.contains(type_name) {
            return true;
        }
        matches!(
            type_name,
            "Int"
                | "Float"
                | "Memory"
                | "Text"
                | "Path"
                | "Time"
                | "Duration"
                | "ByteSize"
                | "Angle"
                | "List"
                | "Vec2"
                | "Vec3"
                | "Vec4"
                | "Color"
                | "Rect"
                | "Canvas"
                | "Image"
                | "ImageFilter"
                | "Window"
                | "File"
                | "FileMode"
                | "ErrorInfo"
                | "ErrorReason"
                | "Interrupt"
                | "Bool"
                | "Char"
                | "Symbol"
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
        )
    }

    fn warn_type_style(
        type_name: &str,
        line: u32,
        col: u32,
        user_types: &std::collections::HashSet<String>,
        out: &mut Vec<String>,
    ) {
        if !is_known_type_name(type_name, user_types) {
            let msg = format!(
                "style warning at line {}, col {}: non-canonical type spelling '{}'.",
                line, col, type_name
            );
            out.push(msg);
            return;
        }
        if type_name == "bool" {
            out.push(format!(
                "style warning at line {}, col {}: prefer 'Bool' over 'bool' in showcase-style code.",
                line, col
            ));
        } else if type_name == "char" {
            out.push(format!(
                "style warning at line {}, col {}: prefer 'Char' over 'char' in showcase-style code.",
                line, col
            ));
        }
    }

    fn warn_memory_name(name: &str, line: u32, col: u32, out: &mut Vec<String>) {
        if !name.ends_with("_memory") {
            out.push(format!(
                "style warning at line {}, col {}: prefer '_memory' suffix for Memory handles like '{}_memory'.",
                line, col, name
            ));
        }
    }

    fn visit_expression_style(expr: &Expression, line: u32, col: u32, out: &mut Vec<String>) {
        match expr {
            Expression::ListLiteral(items) => {
                for item in items {
                    visit_expression_style(item, line, col, out);
                }
            }
            Expression::Index { base, index } => {
                visit_expression_style(base, line, col, out);
                visit_expression_style(index, line, col, out);
            }
            Expression::Call { args, .. } | Expression::RunTask { args, .. } => {
                for arg in args {
                    visit_expression_style(arg, line, col, out);
                }
            }
            Expression::WaitTask { .. } | Expression::Stopping | Expression::TimedOut => {}
            Expression::BinaryOp { left, right, .. } => {
                visit_expression_style(left, line, col, out);
                if let Some(right) = right {
                    visit_expression_style(right, line, col, out);
                }
            }
            Expression::StructConstruction { fields } => {
                for (field_name, field_value) in fields {
                    if let Expression::VariableReference(var_name) = field_value.as_ref()
                        && field_name == var_name
                    {
                        out.push(format!(
                            "style warning at line {line}, col {col}: avoid collapsed field init like '{{{field} = {field}}}' or '{{{field}}}'; prefer a distinct value name such as '{field}_value'.",
                            line = line,
                            col = col,
                            field = field_name
                        ));
                    }
                    visit_expression_style(field_value, line, col, out);
                }
            }
            _ => {}
        }
    }

    fn visit_statements(
        stmts: &[Statement],
        user_types: &std::collections::HashSet<String>,
        out: &mut Vec<String>,
    ) {
        for stmt in stmts {
            match stmt {
                Statement::VarDecl {
                    declared_type: Some(dt),
                    value,
                    loc,
                    on_error,
                    ..
                } => {
                    if let Some(elem) = dt.strip_suffix(" List") {
                        warn_type_style(elem.trim(), loc.line, loc.column, user_types, out);
                    } else {
                        warn_type_style(dt, loc.line, loc.column, user_types, out);
                    }
                    visit_expression_style(value, loc.line, loc.column, out);
                    if let Some(on_error) = on_error {
                        visit_statements(&on_error.statements, user_types, out);
                    }
                }
                Statement::MemoryDecl {
                    name,
                    loc,
                    on_error,
                    ..
                } => {
                    warn_memory_name(name, loc.line, loc.column, out);
                    if let Some(on_error) = on_error {
                        visit_statements(&on_error.statements, user_types, out);
                    }
                }
                Statement::VarDecl {
                    value,
                    loc,
                    on_error,
                    ..
                } => {
                    visit_expression_style(value, loc.line, loc.column, out);
                    if let Some(on_error) = on_error {
                        visit_statements(&on_error.statements, user_types, out);
                    }
                }
                Statement::FunctionDef {
                    params,
                    returns,
                    uses_returns_keyword,
                    body,
                    loc,
                    ..
                } => {
                    for p in params {
                        if let Some(pt) = p.param_type.as_deref() {
                            warn_type_style(pt, loc.line, loc.column, user_types, out);
                            if pt == "Memory" {
                                warn_memory_name(&p.name, loc.line, loc.column, out);
                            }
                        }
                    }
                    if let Some(rt) = returns.as_deref() {
                        if let Some(elem) = rt.strip_suffix(" List") {
                            warn_type_style(elem.trim(), loc.line, loc.column, user_types, out);
                        } else {
                            warn_type_style(rt, loc.line, loc.column, user_types, out);
                        }
                    }
                    if returns.is_some() && !*uses_returns_keyword {
                        out.push(format!(
                            "style warning at line {}, col {}: prefer explicit 'returns <type>' in function declaration.",
                            loc.line, loc.column
                        ));
                    }
                    visit_statements(&body.statements, user_types, out);
                }
                Statement::IfStatement {
                    condition,
                    then_block,
                    else_block,
                    loc,
                    ..
                } => {
                    visit_expression_style(condition, loc.line, loc.column, out);
                    visit_statements(&then_block.statements, user_types, out);
                    if let Some(b) = else_block {
                        visit_statements(&b.statements, user_types, out);
                    }
                }
                Statement::ForLoop {
                    initialization,
                    condition,
                    update,
                    style,
                    body,
                    loc,
                    ..
                } => {
                    if *style == ForLoopStyle::ForIn {
                        out.push(format!(
                            "style warning at line {}, col {}: prefer 'iterate <collection> as <item>' over 'for <item> in <collection>' in showcase-style code.",
                            loc.line, loc.column
                        ));
                    }
                    if let Some(initialization) = initialization {
                        visit_expression_style(initialization, loc.line, loc.column, out);
                    }
                    if let Some(condition) = condition {
                        visit_expression_style(condition, loc.line, loc.column, out);
                    }
                    if let Some(update) = update {
                        visit_expression_style(update, loc.line, loc.column, out);
                    }
                    visit_statements(&body.statements, user_types, out);
                }
                Statement::WhileLoop {
                    condition,
                    body,
                    loc,
                } => {
                    visit_expression_style(condition, loc.line, loc.column, out);
                    visit_statements(&body.statements, user_types, out);
                }
                Statement::LoopStatement { body, .. } => {
                    visit_statements(&body.statements, user_types, out);
                }
                Statement::PlaceIn { on_error, body, .. } => {
                    if let Some(on_error) = on_error {
                        visit_statements(&on_error.statements, user_types, out);
                    }
                    visit_statements(&body.statements, user_types, out);
                }
                Statement::WhenBlock {
                    when_expression,
                    cases,
                    else_block,
                    loc,
                    ..
                } => {
                    visit_expression_style(when_expression, loc.line, loc.column, out);
                    for (_, b) in cases {
                        visit_statements(&b.statements, user_types, out);
                    }
                    if let Some(b) = else_block {
                        visit_statements(&b.statements, user_types, out);
                    }
                }
                Statement::OnErrorBlock { statements, .. }
                | Statement::BlockStatement { statements, .. } => {
                    visit_statements(statements, user_types, out);
                }
                Statement::ListPopOnError { on_error, .. } => {
                    visit_statements(&on_error.statements, user_types, out);
                }
                Statement::IndexAssignment {
                    prefix_indices,
                    index,
                    value,
                    loc,
                    ..
                } => {
                    for prefix in prefix_indices {
                        visit_expression_style(prefix, loc.line, loc.column, out);
                    }
                    visit_expression_style(index, loc.line, loc.column, out);
                    visit_expression_style(value, loc.line, loc.column, out);
                }
                Statement::Assignment { value, loc, .. }
                | Statement::FieldAssignment { value, loc, .. }
                | Statement::ListPush { value, loc, .. } => {
                    visit_expression_style(value, loc.line, loc.column, out);
                }
                Statement::DangerAssignOnError {
                    args,
                    on_error,
                    loc,
                    ..
                }
                | Statement::DangerCallOnError {
                    args,
                    on_error,
                    loc,
                    ..
                } => {
                    for arg in args {
                        visit_expression_style(arg, loc.line, loc.column, out);
                    }
                    visit_statements(&on_error.statements, user_types, out);
                }
                Statement::ReturnStatement {
                    value: Some(value),
                    loc,
                } => visit_expression_style(value, loc.line, loc.column, out),
                Statement::ExpressionStatement { expr, loc } => {
                    visit_expression_style(expr, loc.line, loc.column, out);
                }
                Statement::StructDecl { methods, .. } => {
                    for method in methods {
                        visit_statements(&method.body.statements, user_types, out);
                    }
                }
                _ => {}
            }
        }
    }

    fn merge_warning_states(
        target: &mut HashMap<String, ResourceLifecycle>,
        branches: &[&HashMap<String, ResourceLifecycle>],
        original: &HashMap<String, ResourceLifecycle>,
    ) {
        for (name, original_state) in original {
            let mut states = branches
                .iter()
                .map(|branch| branch.get(name).copied().unwrap_or(*original_state));
            let first = states.next().unwrap_or(*original_state);
            target.insert(name.clone(), states.fold(first, ResourceLifecycle::merge));
        }
    }

    fn visit_lifecycle_warnings(
        statements: &[Statement],
        states: &mut HashMap<String, ResourceLifecycle>,
        out: &mut Vec<String>,
    ) {
        for statement in statements {
            match statement {
                Statement::VarDecl {
                    name,
                    declared_type: Some(declared_type),
                    on_error,
                    ..
                } if declared_type == "Window" || declared_type.starts_with("Channel(") => {
                    if let Some(on_error) = on_error {
                        let mut handler_states = states.clone();
                        visit_lifecycle_warnings(&on_error.statements, &mut handler_states, out);
                    }
                    states.insert(name.clone(), ResourceLifecycle::Open);
                }
                Statement::ExpressionStatement { expr, .. } => {
                    if let Expression::Call { name, .. } = expr.as_ref()
                        && let Some((resource, "close")) = name.split_once('.')
                        && states.contains_key(resource)
                    {
                        states.insert(resource.to_string(), ResourceLifecycle::Closed);
                    }
                }
                Statement::DangerCallOnError {
                    call_name,
                    on_error,
                    loc,
                    ..
                } => {
                    if let Some((resource, operation)) = call_name.split_once('.')
                        && states.get(resource) == Some(&ResourceLifecycle::Closed)
                        && matches!(operation, "present" | "show" | "send" | "receive" | "close")
                    {
                        out.push(format!(
                            "style warning at line {}, col {}: resource '{}' is already closed; '{}.{}' is guaranteed to enter its 'on error' handler.",
                            loc.line, loc.column, resource, resource, operation
                        ));
                    }
                    if let Some((resource, "close")) = call_name.split_once('.')
                        && states.contains_key(resource)
                    {
                        states.insert(resource.to_string(), ResourceLifecycle::Closed);
                    }
                    let mut handler_states = states.clone();
                    visit_lifecycle_warnings(&on_error.statements, &mut handler_states, out);
                }
                Statement::DangerAssignOnError { on_error, .. }
                | Statement::ListPopOnError { on_error, .. } => {
                    let mut handler_states = states.clone();
                    visit_lifecycle_warnings(&on_error.statements, &mut handler_states, out);
                }
                Statement::IfStatement {
                    then_block,
                    else_block,
                    ..
                } => {
                    let original = states.clone();
                    let mut then_states = original.clone();
                    visit_lifecycle_warnings(&then_block.statements, &mut then_states, out);
                    let mut branches = Vec::new();
                    if !block_guarantees_termination(then_block) {
                        branches.push(then_states);
                    }
                    if let Some(else_block) = else_block {
                        let mut else_states = original.clone();
                        visit_lifecycle_warnings(&else_block.statements, &mut else_states, out);
                        if !block_guarantees_termination(else_block) {
                            branches.push(else_states);
                        }
                    } else {
                        branches.push(original.clone());
                    }
                    if !branches.is_empty() {
                        let refs = branches.iter().collect::<Vec<_>>();
                        merge_warning_states(states, &refs, &original);
                    }
                }
                Statement::WhenBlock {
                    cases, else_block, ..
                } => {
                    let original = states.clone();
                    let mut branches = Vec::new();
                    for (_, block) in cases {
                        let mut case_states = original.clone();
                        visit_lifecycle_warnings(&block.statements, &mut case_states, out);
                        if !block_guarantees_termination(block) {
                            branches.push(case_states);
                        }
                    }
                    if let Some(else_block) = else_block {
                        let mut else_states = original.clone();
                        visit_lifecycle_warnings(&else_block.statements, &mut else_states, out);
                        if !block_guarantees_termination(else_block) {
                            branches.push(else_states);
                        }
                    } else {
                        branches.push(original.clone());
                    }
                    if !branches.is_empty() {
                        let refs = branches.iter().collect::<Vec<_>>();
                        merge_warning_states(states, &refs, &original);
                    }
                }
                Statement::ForLoop { body, .. }
                | Statement::WhileLoop { body, .. }
                | Statement::LoopStatement { body, .. } => {
                    let original = states.clone();
                    let mut body_states = original.clone();
                    visit_lifecycle_warnings(&body.statements, &mut body_states, out);
                    merge_warning_states(states, &[&original, &body_states], &original);
                }
                Statement::FunctionDef { body, .. } => {
                    let mut function_states = HashMap::new();
                    visit_lifecycle_warnings(&body.statements, &mut function_states, out);
                }
                Statement::StructDecl { methods, .. } => {
                    for method in methods {
                        let mut method_states = HashMap::new();
                        visit_lifecycle_warnings(&method.body.statements, &mut method_states, out);
                    }
                }
                Statement::BlockStatement { statements, .. }
                | Statement::OnErrorBlock { statements, .. } => {
                    visit_lifecycle_warnings(statements, states, out);
                }
                Statement::PlaceIn { body, on_error, .. } => {
                    visit_lifecycle_warnings(&body.statements, states, out);
                    if let Some(on_error) = on_error {
                        let mut handler_states = states.clone();
                        visit_lifecycle_warnings(&on_error.statements, &mut handler_states, out);
                    }
                }
                Statement::MemoryDecl {
                    on_error: Some(on_error),
                    ..
                } => {
                    let mut handler_states = states.clone();
                    visit_lifecycle_warnings(&on_error.statements, &mut handler_states, out);
                }
                _ => {}
            }
        }
    }

    let mut warnings = Vec::new();
    visit_statements(&program.statements, &user_types, &mut warnings);
    visit_lifecycle_warnings(&program.statements, &mut HashMap::new(), &mut warnings);
    warnings
}

fn validate_nominal_sets(
    labels: &HashMap<String, Vec<LabelVariant>>,
    tags: &HashMap<String, Vec<String>>,
) -> Result<(), String> {
    for (name, variants) in labels {
        let mut variant_names = HashSet::new();
        let mut discriminants = HashSet::new();
        for variant in variants {
            if !variant_names.insert(&variant.name) {
                return Err(sem_err(
                    SEM_ERRORCODE_RULE,
                    format!(
                        "label '{}' contains duplicate variant '{}'.",
                        name, variant.name
                    ),
                ));
            }
            if !discriminants.insert(variant.discriminant) {
                return Err(sem_err(
                    SEM_ERRORCODE_RULE,
                    format!(
                        "label '{}' contains duplicate discriminant {}.",
                        name, variant.discriminant
                    ),
                ));
            }
        }
    }
    for (name, variants) in tags {
        let mut names = HashSet::new();
        for variant in variants {
            if !names.insert(variant) {
                return Err(sem_err(
                    SEM_ERRORCODE_RULE,
                    format!("tag '{}' contains duplicate variant '{}'.", name, variant),
                ));
            }
        }
    }
    if let Some(error_codes) = labels.get("ErrorCode") {
        if error_codes.is_empty() {
            return Err(sem_err(
                SEM_ERRORCODE_RULE,
                "label ErrorCode must define at least one variant.".to_string(),
            ));
        }
        if error_codes[0].name != "Ok" || error_codes[0].discriminant != 0 {
            return Err(sem_err(
                SEM_ERRORCODE_RULE,
                "label ErrorCode must start with 'Ok = 0' variant.".to_string(),
            ));
        }
    }
    Ok(())
}

// Temporary compatibility until the new Text carrier replaces byte-string lowering.
// Path identity must survive analysis even while legacy conversions remain allowed.
fn is_legacy_byte_string(ty: &ValueType) -> bool {
    matches!(ty, ValueType::Text | ValueType::Path)
}

fn is_text_operation_operand(ty: &ValueType) -> bool {
    *ty == ValueType::Text || (!unicode_sources::enabled() && *ty == ValueType::Path)
}

#[cfg(test)]
mod path_identity_tests {
    use super::*;

    #[test]
    fn path_is_distinct_but_legacy_byte_bridge_is_explicit() {
        assert_eq!(parse_primitive_type_name("Path"), ValueType::Path);
        assert_ne!(
            parse_primitive_type_name("Path"),
            parse_primitive_type_name("Text")
        );
        assert!(region_relevant(&ValueType::Path, &HashMap::new()));
        assert!(can_assign(&ValueType::Path, &ValueType::Text));
        assert!(can_assign(&ValueType::Text, &ValueType::Path));
        assert!(!can_assign(&ValueType::Path, &ValueType::Symbol));
    }
}

fn parse_primitive_type_name(name: &str) -> ValueType {
    match name {
        "ErrorInfo" => ValueType::ErrorInfo,
        "ErrorReason" => ValueType::ErrorReason,
        "Int" => ValueType::Int,
        "i8" => ValueType::I8,
        "i16" => ValueType::I16,
        "i32" => ValueType::I32,
        "i64" => ValueType::I64,
        "u8" => ValueType::U8,
        "u16" => ValueType::U16,
        "u32" => ValueType::U32,
        "u64" => ValueType::U64,
        "Float" | "f32" => ValueType::Float,
        "f64" => ValueType::F64,
        "bool" | "Bool" => ValueType::Bool,
        "char" | "Char" => ValueType::Char,
        "Symbol" => ValueType::Symbol,
        "Memory" => ValueType::Memory,
        "Interrupt" => ValueType::Interrupt,
        "Text" => ValueType::Text,
        "Path" => ValueType::Path,
        "Time" => ValueType::Time,
        "Duration" => ValueType::Duration,
        "ByteSize" => ValueType::ByteSize,
        "Angle" => ValueType::Angle,
        "Vec2" => ValueType::Vec2,
        "Vec3" => ValueType::Vec3,
        "Vec4" => ValueType::Vec4,
        "Color" => ValueType::Color,
        "Rect" => ValueType::Rect,
        "Input" => ValueType::Input,
        "MouseInput" => ValueType::MouseInput,
        "ButtonState" => ValueType::ButtonState,
        "Key" => ValueType::Key,
        "MouseButton" => ValueType::MouseButton,
        "Canvas" => ValueType::Canvas,
        "Image" => ValueType::Image,
        "ImageFilter" => ValueType::ImageFilter,
        "Window" => ValueType::Window,
        "File" => ValueType::File,
        "FileMode" => ValueType::FileMode,
        _ => ValueType::Unknown,
    }
}

fn parse_type_name(name: &str) -> ValueType {
    if let Some(inner) = name.strip_prefix("Task(").and_then(|s| s.strip_suffix(')')) {
        return ValueType::Task(Some(Box::new(parse_type_name(inner.trim()))));
    }
    if name == "Task" {
        return ValueType::Task(None);
    }
    if let Some(inner) = name
        .strip_prefix("Channel(")
        .and_then(|s| s.strip_suffix(')'))
    {
        return ValueType::Channel(Box::new(parse_type_name(inner.trim())));
    }
    if let Some(inner) = name
        .strip_prefix("Buffer(")
        .and_then(|s| s.strip_suffix(')'))
    {
        return ValueType::Buffer(Box::new(parse_type_name(inner.trim())));
    }
    if let Some(elem) = name.strip_suffix(" List") {
        return ValueType::List(Box::new(parse_type_name(elem.trim())));
    }
    parse_primitive_type_name(name)
}

fn parse_type_name_with_resources(
    name: &str,
    external_resources: &std::collections::HashSet<String>,
) -> ValueType {
    let short = name.rsplit('.').next().unwrap_or(name);
    if external_resources.contains(short) {
        ValueType::ExternalResource(short.to_string())
    } else {
        parse_type_name(name)
    }
}

fn interrupt_safe_expression(expr: &Expression) -> bool {
    match expr {
        Expression::FieldAccess { .. } => false,
        Expression::LiteralInt(_)
        | Expression::LiteralFloat(_)
        | Expression::LiteralBool(_)
        | Expression::LiteralChar(_)
        | Expression::LiteralDuration { .. }
        | Expression::LiteralByteSize { .. }
        | Expression::LiteralAngle { .. } => true,
        Expression::VariableReference(name) => {
            matches!(name.as_str(), "PI" | "TAU" | "E" | "EPSILON")
        }
        Expression::MemberAccess { .. } => true,
        Expression::BinaryOp { left, right, .. } => {
            interrupt_safe_expression(left)
                && right
                    .as_deref()
                    .map(interrupt_safe_expression)
                    .unwrap_or(true)
        }
        Expression::Call { name, args } => {
            matches!(
                name.as_str(),
                "abs"
                    | "min"
                    | "max"
                    | "clamp"
                    | "floor"
                    | "ceil"
                    | "round"
                    | "sign"
                    | "trunc"
                    | "fract"
                    | "lerp"
                    | "inverse_lerp"
                    | "remap"
                    | "smoothstep"
                    | "sin"
                    | "cos"
                    | "tan"
                    | "asin"
                    | "acos"
                    | "atan"
                    | "atan2"
                    | "normalize_angle"
                    | "sqrt"
                    | "root"
                    | "is_nan"
                    | "is_finite"
                    | "is_infinite"
                    | "deg_to_rad"
                    | "rad_to_deg"
                    | "as_radians"
                    | "as_nanoseconds"
                    | "as_bytes"
                    | "bit_and"
                    | "bit_or"
                    | "bit_xor"
                    | "bit_not"
                    | "bit_shift_left"
                    | "bit_shift_right"
                    | "bit_is_set"
                    | "bit_set"
                    | "bit_clear"
                    | "bit_toggle"
                    | "bit_write"
            ) && args.iter().all(interrupt_safe_expression)
        }
        Expression::LiteralString(_)
        | Expression::ListLiteral(_)
        | Expression::Index { .. }
        | Expression::EditBorrow(_)
        | Expression::ViewBorrow(_)
        | Expression::Move(_)
        | Expression::RunTask { .. }
        | Expression::WaitTask { .. }
        | Expression::Stopping
        | Expression::TimedOut
        | Expression::StructConstruction { .. } => false,
    }
}

fn validate_interrupt_block(
    block: &BlockStatement,
    memory_state: &MemoryState,
    structs: &HashMap<String, StructInfo>,
) -> Result<(), String> {
    for statement in &block.statements {
        match statement {
            Statement::PassStatement { .. } => {}
            Statement::ExpressionStatement { expr, .. } => {
                let Expression::Call { name, args } = expr.as_ref() else {
                    return Err(sem_err(
                        SEM_INVALID_CONTEXT,
                        "interrupt handler permits only Channel.try_send statements and finite branching."
                            .to_string(),
                    ));
                };
                let Some((channel, method)) = name.split_once('.') else {
                    return Err(sem_err(
                        SEM_INVALID_CONTEXT,
                        format!(
                            "call '{}' is not interrupt-safe; use Channel.try_send as the normal-context bridge.",
                            name
                        ),
                    ));
                };
                if method != "try_send"
                    || !memory_state.channels.contains_key(channel)
                    || memory_state
                        .channels
                        .get(channel)
                        .is_some_and(|ty| region_relevant(ty, structs))
                    || args.len() != 1
                    || !interrupt_safe_expression(&args[0])
                {
                    return Err(sem_err(
                        SEM_INVALID_CONTEXT,
                        format!(
                            "call '{}' is not interrupt-safe; only Channel.try_send with a non-allocating value expression is allowed.",
                            name
                        ),
                    ));
                }
            }
            Statement::IfStatement {
                condition,
                then_block,
                else_block,
                ..
            } => {
                if !interrupt_safe_expression(condition) {
                    return Err(sem_err(
                        SEM_INVALID_CONTEXT,
                        "interrupt condition must be a non-allocating scalar expression."
                            .to_string(),
                    ));
                }
                validate_interrupt_block(then_block, memory_state, structs)?;
                if let Some(else_block) = else_block {
                    validate_interrupt_block(else_block, memory_state, structs)?;
                }
            }
            _ => {
                return Err(sem_err(
                    SEM_INVALID_CONTEXT,
                    "operation is forbidden in interrupt context: handlers cannot allocate, block, perform I/O, manage tasks/resources, or call ordinary functions."
                        .to_string(),
                ));
            }
        }
    }
    Ok(())
}

fn collect_task_context_functions(statements: &[Statement]) -> HashSet<String> {
    fn visit_expr(expr: &Expression, out: &mut HashSet<String>) {
        match expr {
            Expression::RunTask { call_name, args } => {
                out.insert(call_name.clone());
                for arg in args {
                    visit_expr(arg, out);
                }
            }
            Expression::FieldAccess { base, .. } => visit_expr(base, out),
            Expression::Call { args, .. } | Expression::ListLiteral(args) => {
                for arg in args {
                    visit_expr(arg, out);
                }
            }
            Expression::BinaryOp { left, right, .. } => {
                visit_expr(left, out);
                if let Some(right) = right {
                    visit_expr(right, out);
                }
            }
            Expression::Index { base, index } => {
                visit_expr(base, out);
                visit_expr(index, out);
            }
            Expression::StructConstruction { fields } => {
                for value in fields.values() {
                    visit_expr(value, out);
                }
            }
            Expression::VariableReference(_)
            | Expression::EditBorrow(_)
            | Expression::ViewBorrow(_)
            | Expression::Move(_)
            | Expression::MemberAccess { .. }
            | Expression::WaitTask { .. }
            | Expression::Stopping
            | Expression::TimedOut
            | Expression::LiteralInt(_)
            | Expression::LiteralFloat(_)
            | Expression::LiteralBool(_)
            | Expression::LiteralChar(_)
            | Expression::LiteralString(_)
            | Expression::LiteralDuration { .. }
            | Expression::LiteralByteSize { .. }
            | Expression::LiteralAngle { .. } => {}
        }
    }

    fn visit_block(block: &BlockStatement, out: &mut HashSet<String>) {
        visit_statements(&block.statements, out);
    }

    fn visit_statements(statements: &[Statement], out: &mut HashSet<String>) {
        for stmt in statements {
            match stmt {
                Statement::VarDecl {
                    value, on_error, ..
                } => {
                    visit_expr(value, out);
                    if let Some(on_error) = on_error {
                        visit_block(on_error, out);
                    }
                }
                Statement::IndexAssignment {
                    prefix_indices,
                    index,
                    value,
                    ..
                } => {
                    for prefix in prefix_indices {
                        visit_expr(prefix, out);
                    }
                    visit_expr(index, out);
                    visit_expr(value, out);
                }
                Statement::Assignment { value, .. }
                | Statement::FieldAssignment { value, .. }
                | Statement::ListPush { value, .. } => visit_expr(value, out),
                Statement::ReturnStatement { value, .. } => {
                    if let Some(value) = value {
                        visit_expr(value, out);
                    }
                }
                Statement::ExpressionStatement { expr, .. } => visit_expr(expr, out),
                Statement::FunctionDef { body, .. } => visit_block(body, out),
                Statement::StructDecl { methods, .. } => {
                    for method in methods {
                        visit_block(&method.body, out);
                    }
                }
                Statement::IfStatement {
                    condition,
                    then_block,
                    else_block,
                    ..
                } => {
                    visit_expr(condition, out);
                    visit_block(then_block, out);
                    if let Some(block) = else_block {
                        visit_block(block, out);
                    }
                }
                Statement::ForLoop {
                    initialization,
                    condition,
                    update,
                    body,
                    ..
                } => {
                    if let Some(expr) = initialization {
                        visit_expr(expr, out);
                    }
                    if let Some(expr) = condition {
                        visit_expr(expr, out);
                    }
                    if let Some(expr) = update {
                        visit_expr(expr, out);
                    }
                    visit_block(body, out);
                }
                Statement::WhenBlock {
                    when_expression,
                    cases,
                    else_block,
                    ..
                } => {
                    visit_expr(when_expression, out);
                    for (exprs, block) in cases {
                        for expr in exprs {
                            visit_expr(expr, out);
                        }
                        visit_block(block, out);
                    }
                    if let Some(block) = else_block {
                        visit_block(block, out);
                    }
                }
                Statement::WhileLoop {
                    condition, body, ..
                } => {
                    visit_expr(condition, out);
                    visit_block(body, out);
                }
                Statement::LoopStatement { body, .. }
                | Statement::OnBlock { body, .. }
                | Statement::PlaceIn { body, .. } => visit_block(body, out),
                Statement::DangerAssignOnError { args, on_error, .. }
                | Statement::DangerCallOnError { args, on_error, .. } => {
                    for arg in args {
                        visit_expr(arg, out);
                    }
                    visit_block(on_error, out);
                }
                Statement::ListPopOnError { on_error, .. } => visit_block(on_error, out),
                Statement::MemoryDecl { on_error, .. } => {
                    if let Some(block) = on_error {
                        visit_block(block, out);
                    }
                }
                Statement::BlockStatement { statements, .. }
                | Statement::OnErrorBlock { statements, .. } => visit_statements(statements, out),
                Statement::MemoryClear { .. }
                | Statement::StopTask { .. }
                | Statement::ReturnError { .. }
                | Statement::IncDec { .. }
                | Statement::BreakStatement { .. }
                | Statement::ContinueStatement { .. }
                | Statement::PassStatement { .. }
                | Statement::LabelDecl { .. }
                | Statement::TagDecl { .. } => {}
            }
        }
    }

    let mut out = HashSet::new();
    visit_statements(statements, &mut out);
    out
}

fn builtin_constant_type(name: &str) -> Option<ValueType> {
    match name {
        "PI" | "TAU" | "E" | "EPSILON" => Some(ValueType::Float),
        _ => None,
    }
}

fn is_color_constant(name: &str) -> bool {
    matches!(
        name,
        "black"
            | "red"
            | "green"
            | "yellow"
            | "blue"
            | "magenta"
            | "cyan"
            | "white"
            | "transparent"
            | "terminal_black"
            | "terminal_red"
            | "terminal_green"
            | "terminal_yellow"
            | "terminal_blue"
            | "terminal_magenta"
            | "terminal_cyan"
            | "terminal_white"
            | "terminal_bright_black"
            | "terminal_bright_red"
            | "terminal_bright_green"
            | "terminal_bright_yellow"
            | "terminal_bright_blue"
            | "terminal_bright_magenta"
            | "terminal_bright_cyan"
            | "terminal_bright_white"
    )
}

fn is_integer_type(ty: &ValueType) -> bool {
    matches!(
        ty,
        ValueType::Int
            | ValueType::I8
            | ValueType::I16
            | ValueType::I32
            | ValueType::I64
            | ValueType::U8
            | ValueType::U16
            | ValueType::U32
            | ValueType::U64
    )
}

fn is_fixed_integer_type(ty: &ValueType) -> bool {
    matches!(
        ty,
        ValueType::I8
            | ValueType::I16
            | ValueType::I32
            | ValueType::I64
            | ValueType::U8
            | ValueType::U16
            | ValueType::U32
            | ValueType::U64
    )
}

fn is_float_type(ty: &ValueType) -> bool {
    matches!(ty, ValueType::Float | ValueType::F64)
}

/// Value types that own storage and therefore cannot be read from a temporary.
fn is_owned_value_type(
    ty: &ValueType,
    structs: &HashMap<String, StructInfo>,
    visiting: &mut Vec<String>,
) -> bool {
    match ty {
        ValueType::Text
        | ValueType::Path
        | ValueType::List(_)
        | ValueType::File
        | ValueType::Canvas
        | ValueType::Image
        | ValueType::Window
        | ValueType::Channel(_)
        | ValueType::Task(_)
        | ValueType::Memory
        | ValueType::Interrupt
        | ValueType::ExternalResource(_)
        | ValueType::Buffer(_) => true,
        ValueType::Struct(name) => {
            if visiting.contains(name) {
                return false;
            }
            let Some(info) = structs.get(name) else {
                return true;
            };
            visiting.push(name.clone());
            let owned = info
                .fields
                .values()
                .any(|field| is_owned_value_type(field, structs, visiting));
            visiting.pop();
            owned
        }
        _ => false,
    }
}

fn checked_numeric_conversion_target(builtin: Builtin) -> Option<ValueType> {
    match builtin {
        Builtin::AsI8 => Some(ValueType::I8),
        Builtin::AsI16 => Some(ValueType::I16),
        Builtin::AsI32 => Some(ValueType::I32),
        Builtin::AsI64 => Some(ValueType::I64),
        Builtin::AsU8 => Some(ValueType::U8),
        Builtin::AsU16 => Some(ValueType::U16),
        Builtin::AsU32 => Some(ValueType::U32),
        Builtin::AsU64 => Some(ValueType::U64),
        Builtin::AsF32 => Some(ValueType::Float),
        Builtin::AsInt => Some(ValueType::Int),
        Builtin::DurationFromSeconds => Some(ValueType::Duration),
        _ => None,
    }
}

fn is_unsigned_fixed_integer_type(ty: &ValueType) -> bool {
    matches!(
        ty,
        ValueType::U8 | ValueType::U16 | ValueType::U32 | ValueType::U64
    )
}

fn integer_width(ty: &ValueType) -> Option<u32> {
    match ty {
        ValueType::I8 | ValueType::U8 => Some(8),
        ValueType::I16 | ValueType::U16 => Some(16),
        ValueType::Int | ValueType::I32 | ValueType::U32 => Some(32),
        ValueType::I64 | ValueType::U64 => Some(64),
        _ => None,
    }
}

fn integer_literal_fits(value: i128, ty: &ValueType) -> bool {
    match ty {
        ValueType::I8 => i8::try_from(value).is_ok(),
        ValueType::I16 => i16::try_from(value).is_ok(),
        ValueType::I32 | ValueType::Int => i32::try_from(value).is_ok(),
        ValueType::I64 => i64::try_from(value).is_ok(),
        ValueType::U8 => u8::try_from(value).is_ok(),
        ValueType::U16 => u16::try_from(value).is_ok(),
        ValueType::U32 => u32::try_from(value).is_ok(),
        ValueType::U64 => u64::try_from(value).is_ok(),
        _ => false,
    }
}

fn constant_integer_value(expr: &Expression) -> Option<i128> {
    match expr {
        Expression::LiteralInt(value) => Some(*value),
        Expression::BinaryOp {
            op, left, right, ..
        } if op == "neg" => {
            constant_integer_value(right.as_deref().unwrap_or(left)).and_then(i128::checked_neg)
        }
        _ => None,
    }
}

fn bit_binary_result_type(
    name: &str,
    args: &[Expression],
    left: ValueType,
    right: ValueType,
) -> Result<ValueType, String> {
    if left == right && is_fixed_integer_type(&left) {
        return Ok(left);
    }
    if is_fixed_integer_type(&right)
        && constant_integer_value(&args[0]).is_some_and(|value| integer_literal_fits(value, &right))
    {
        return Ok(right);
    }
    if is_fixed_integer_type(&left)
        && constant_integer_value(&args[1]).is_some_and(|value| integer_literal_fits(value, &left))
    {
        return Ok(left);
    }
    if !is_fixed_integer_type(&left) || !is_fixed_integer_type(&right) {
        return Err(sem_err(
            SEM_TYPE_MISMATCH,
            format!(
                "builtin '{}' expects fixed-width integer arguments, got ({:?}, {:?}).",
                name, left, right
            ),
        ));
    }
    Err(sem_err(
        SEM_TYPE_MISMATCH,
        format!(
            "builtin '{}' requires equal integer widths and signedness, got ({:?}, {:?}).",
            name, left, right
        ),
    ))
}

fn validate_bit_index(name: &str, value_ty: &ValueType, index: &Expression) -> Result<(), String> {
    let Some(index) = constant_integer_value(index) else {
        return Ok(());
    };
    let width = integer_width(value_ty).expect("validated integer bit value");
    if index < 0 || index >= i128::from(width) {
        return Err(sem_err(
            SEM_TYPE_MISMATCH,
            format!(
                "builtin '{}' bit index {} is outside 0..{} for {:?}.",
                name,
                index,
                width - 1,
                value_ty
            ),
        ));
    }
    Ok(())
}

fn is_numeric_type(ty: &ValueType) -> bool {
    is_integer_type(ty) || is_float_type(ty)
}

fn vector_dimension(ty: &ValueType) -> Option<usize> {
    match ty {
        ValueType::Vec2 => Some(2),
        ValueType::Vec3 => Some(3),
        ValueType::Vec4 => Some(4),
        _ => None,
    }
}

fn validate_expression_for_target(
    target: &ValueType,
    expr: &Expression,
    scope: &HashMap<String, ValueType>,
    memory_state: &MemoryState,
    functions: &HashMap<String, FunctionSig>,
    structs: &HashMap<String, StructInfo>,
    fn_ctx: Option<&FnContext>,
) -> Result<(), String> {
    if *target == ValueType::Symbol
        && let Expression::LiteralString(raw) = expr
    {
        validate_symbol_literal(raw)?;
    }
    if *target == ValueType::Float
        && let Expression::LiteralFloat(value) = expr
        && value.abs() > f32::MAX as f64
    {
        return Err(sem_err(
            SEM_TYPE_MISMATCH,
            format!(
                "floating-point literal '{}' does not fit Float/f32; declare the value as f64.",
                value
            ),
        ));
    }
    if is_fixed_integer_type(target)
        && let Some(value) = constant_integer_value(expr)
        && !integer_literal_fits(value, target)
    {
        return Err(sem_err(
            SEM_TYPE_MISMATCH,
            format!(
                "integer literal '{}' does not fit target type {:?}.",
                value, target
            ),
        ));
    }
    if let (ValueType::Struct(name), Expression::StructConstruction { fields }) = (target, expr)
        && let Some(info) = structs.get(name)
    {
        for (field, value) in fields {
            if let Some(expected) = info.fields.get(field)
                && (matches!(expected, ValueType::Symbol | ValueType::Struct(_))
                    || matches!(expected, ValueType::List(inner) if **inner == ValueType::Symbol))
            {
                validate_expression_for_target(
                    expected,
                    value,
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx,
                )?;
                if *expected == ValueType::Symbol {
                    let actual = infer_expression_type(
                        value,
                        scope,
                        memory_state,
                        functions,
                        structs,
                        fn_ctx,
                    )?;
                    if !can_assign_expression(expected, &actual, value) {
                        return Err(sem_err(
                            SEM_TYPE_MISMATCH,
                            format!(
                                "field '{}.{}' requires Symbol or a one-scalar literal, got {:?}.",
                                name, field, actual
                            ),
                        ));
                    }
                }
            }
        }
    }
    if let Some(dimension) = vector_dimension(target) {
        if let Expression::StructConstruction { fields } = expr {
            let expected = ["x", "y", "z", "w"];
            let expected = &expected[..dimension];
            let mut actual: Vec<&str> = fields.keys().map(String::as_str).collect();
            actual.sort_unstable();
            let mut expected_sorted = expected.to_vec();
            expected_sorted.sort_unstable();
            if actual != expected_sorted {
                return Err(sem_err(
                    SEM_TYPE_MISMATCH,
                    format!(
                        "{:?} construction requires exactly fields {}, got {}.",
                        target,
                        expected.join(", "),
                        if actual.is_empty() {
                            "none".to_string()
                        } else {
                            actual.join(", ")
                        }
                    ),
                ));
            }
            for field in expected {
                let value_ty = infer_expression_type(
                    fields.get(*field).expect("validated vector field"),
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx,
                )?;
                if !is_numeric_type(&value_ty) {
                    return Err(sem_err(
                        SEM_TYPE_MISMATCH,
                        format!(
                            "{:?} field '{}' expects Int or Float, got {:?}.",
                            target, field, value_ty
                        ),
                    ));
                }
            }
        }
    } else if let (ValueType::List(element), Expression::ListLiteral(items)) = (target, expr) {
        for item in items {
            validate_expression_for_target(
                element,
                item,
                scope,
                memory_state,
                functions,
                structs,
                fn_ctx,
            )?;
        }
    }
    Ok(())
}

fn ensure_numeric_args(name: &str, arg_tys: &[ValueType]) -> Result<(), String> {
    if arg_tys.iter().all(is_numeric_type) {
        Ok(())
    } else {
        Err(sem_err(
            SEM_TYPE_MISMATCH,
            format!(
                "builtin '{}' expects numeric arguments, got {:?}.",
                name, arg_tys
            ),
        ))
    }
}

fn numeric_result_type(arg_tys: &[ValueType], preserve_int: bool) -> ValueType {
    if preserve_int && arg_tys.iter().all(is_integer_type) {
        arg_tys
            .first()
            .filter(|first| arg_tys.iter().all(|ty| ty == *first))
            .cloned()
            .unwrap_or(ValueType::Int)
    } else if arg_tys.contains(&ValueType::F64) {
        ValueType::F64
    } else {
        ValueType::Float
    }
}

fn can_assign(target: &ValueType, source: &ValueType) -> bool {
    if *target == ValueType::Symbol || *source == ValueType::Symbol {
        return target == source;
    }
    if is_legacy_byte_string(target) && is_legacy_byte_string(source) {
        return !unicode_sources::enabled() || target == source;
    }
    if *source == ValueType::Unknown || *target == ValueType::Unknown {
        return true;
    }
    if *source == ValueType::NoValue || *target == ValueType::NoValue {
        return false;
    }
    if target == source {
        return true;
    }
    match (target, source) {
        (ValueType::Float, source) if is_integer_type(source) => true,
        (ValueType::F64, source) if is_numeric_type(source) => true,
        (ValueType::List(t), ValueType::List(s)) => **s == ValueType::Unknown || can_assign(t, s),
        (ValueType::Task(None), ValueType::Task(None)) => true,
        (ValueType::Task(Some(t)), ValueType::Task(Some(s))) => can_assign(t, s),
        (ValueType::Channel(t), ValueType::Channel(s)) => {
            **s == ValueType::Unknown || can_assign(t, s)
        }
        _ => false,
    }
}

fn can_assign_expression(target: &ValueType, source: &ValueType, expr: &Expression) -> bool {
    if unicode_sources::enabled()
        && *target == ValueType::Path
        && matches!(expr, Expression::LiteralString(_))
    {
        return true;
    }
    if *target == ValueType::Symbol
        && let Expression::LiteralString(raw) = expr
    {
        return crate::unicode::scalar_literal(raw).is_ok();
    }
    if can_assign(target, source) {
        return true;
    }
    if is_fixed_integer_type(target)
        && let Some(value) = constant_integer_value(expr)
    {
        return integer_literal_fits(value, target);
    }
    if let (ValueType::List(element), Expression::ListLiteral(items)) = (target, expr) {
        return items.iter().all(|item| {
            infer_literal_type(item)
                .is_some_and(|source| can_assign_expression(element, &source, item))
        });
    }
    false
}

fn validate_symbol_literal(raw: &str) -> Result<(), String> {
    crate::unicode::scalar_literal(raw)
        .map(|_| ())
        .map_err(|error| {
            let message = match error {
                crate::unicode::ScalarLiteralError::ScalarCount(count) => format!(
                    "Symbol literal must contain exactly one Unicode scalar value, got {}.",
                    count
                ),
                crate::unicode::ScalarLiteralError::InvalidEscape => {
                    "invalid escape in Symbol literal.".to_string()
                }
                crate::unicode::ScalarLiteralError::InvalidUtf8 => {
                    "Symbol literal must encode a valid Unicode scalar value.".to_string()
                }
            };
            sem_err(SEM_TYPE_MISMATCH, message)
        })
}

fn infer_literal_type(expr: &Expression) -> Option<ValueType> {
    if constant_integer_value(expr).is_some() {
        return Some(ValueType::Int);
    }
    match expr {
        Expression::LiteralInt(_) => Some(ValueType::Int),
        Expression::LiteralFloat(_) => Some(ValueType::Float),
        Expression::LiteralBool(_) => Some(ValueType::Bool),
        Expression::LiteralChar(_) => Some(ValueType::Char),
        Expression::LiteralString(_) => Some(ValueType::Text),
        Expression::LiteralDuration { .. } => Some(ValueType::Duration),
        Expression::LiteralByteSize { .. } => Some(ValueType::ByteSize),
        Expression::LiteralAngle { .. } => Some(ValueType::Angle),
        _ => None,
    }
}

fn validate_method_receiver(
    name: &str,
    scope: &HashMap<String, ValueType>,
    memory_state: &MemoryState,
    structs: &HashMap<String, StructInfo>,
) -> Result<(), String> {
    if let Some((receiver, method)) = name.rsplit_once('.')
        && let Some(kind) = read_only_binding_kind(memory_state, receiver)
        && let Some(ValueType::Struct(owner)) = places::lookup(receiver, scope, structs)
        && let Some(info) = structs.get(&owner)
        && !info.read_only_methods.contains(method)
    {
        return Err(sem_err(
            SEM_INVALID_CONTEXT,
            format!(
                "{} '{}' cannot call mutating method '{}'.",
                kind, receiver, method
            ),
        ));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn validate_call_args(
    name: &str,
    args: &[Expression],
    sig: &FunctionSig,
    scope: &HashMap<String, ValueType>,
    memory_state: &MemoryState,
    functions: &HashMap<String, FunctionSig>,
    structs: &HashMap<String, StructInfo>,
    fn_ctx: Option<&FnContext>,
) -> Result<(), String> {
    entrypoint::reject_call(name, scope, functions, structs)?;
    if args.len() != sig.param_types.len() {
        return Err(sem_err(
            SEM_ARG_COUNT,
            format!(
                "argument count mismatch for '{}': expected {}, got {}.",
                name,
                sig.param_types.len(),
                args.len()
            ),
        ));
    }
    for (index, arg) in args.iter().enumerate() {
        if let Expression::ViewBorrow(resource) | Expression::EditBorrow(resource) = arg
            && matches!(
                places::lookup(resource, scope, structs),
                Some(ValueType::ExternalResource(_) | ValueType::Image)
            )
            && args
                .iter()
                .enumerate()
                .any(|(other, arg)| other != index && expression_moves_owner(arg, resource))
        {
            return Err(sem_err(
                SEM_INVALID_CONTEXT,
                format!(
                    "borrowed resource '{resource}' cannot also be moved by another argument of '{name}'; finish the borrowed call before transferring ownership."
                ),
            ));
        }
    }
    if let Some((receiver, _)) = name.rsplit_once('.')
        && scope.contains_key(places::root(receiver))
    {
        infer_expression_type(
            &places::expression(receiver),
            scope,
            memory_state,
            functions,
            structs,
            fn_ctx,
        )?;
    }
    validate_method_receiver(name, scope, memory_state, structs)?;
    for ((arg, expected_ty), borrow) in args
        .iter()
        .zip(sig.param_types.iter().cloned())
        .zip(sig.param_borrows.iter().copied())
    {
        match (borrow, arg) {
            (
                BorrowMode::Value,
                Expression::EditBorrow(_) | Expression::ViewBorrow(_) | Expression::Move(_),
            ) => {
                return Err(sem_err(
                    SEM_ARG_TYPE,
                    format!(
                        "value parameter of '{}' must not use 'view', 'edit', or 'move' at call site.",
                        name
                    ),
                ));
            }
            (BorrowMode::EditMutable, Expression::EditBorrow(_)) => {}
            (BorrowMode::View, Expression::ViewBorrow(_)) => {}
            (BorrowMode::Move, Expression::Move(_)) => {}
            (BorrowMode::EditMutable, _) => {
                return Err(sem_err(
                    SEM_ARG_TYPE,
                    format!(
                        "mutable borrowed parameter of '{}' requires explicit 'edit <identifier>' argument.",
                        name
                    ),
                ));
            }
            (BorrowMode::View, _) => {
                return Err(sem_err(
                    SEM_ARG_TYPE,
                    format!(
                        "read-only borrowed parameter of '{}' requires explicit 'view <identifier>' argument.",
                        name
                    ),
                ));
            }
            (BorrowMode::Move, _) => {
                return Err(sem_err(
                    SEM_ARG_TYPE,
                    format!(
                        "owning parameter of '{}' requires explicit 'move <identifier>' argument.",
                        name
                    ),
                ));
            }
            _ => {}
        }
        let actual_ty =
            infer_expression_type(arg, scope, memory_state, functions, structs, fn_ctx)?;
        validate_expression_for_target(
            &expected_ty,
            arg,
            scope,
            memory_state,
            functions,
            structs,
            fn_ctx,
        )?;
        if let ValueType::Buffer(expected_element) = &expected_ty {
            let ValueType::List(actual_element) = actual_ty else {
                return Err(sem_err(
                    SEM_ARG_TYPE,
                    format!(
                        "external Buffer parameter of '{}' requires a typed List, got {:?}.",
                        name, actual_ty
                    ),
                ));
            };
            if !can_assign(expected_element, &actual_element)
                || !can_assign(&actual_element, expected_element)
            {
                return Err(sem_err(
                    SEM_ARG_TYPE,
                    format!(
                        "external Buffer element mismatch for '{}': expected {:?} List, got {:?} List.",
                        name, expected_element, actual_element
                    ),
                ));
            }
            continue;
        }
        if !can_assign_expression(&expected_ty, &actual_ty, arg) {
            return Err(sem_err(
                SEM_ARG_TYPE,
                format!(
                    "argument type mismatch for '{}': expected {:?}, got {:?}.",
                    name, expected_ty, actual_ty
                ),
            ));
        }
    }
    Ok(())
}

fn expression_moves_owner(expression: &Expression, resource: &str) -> bool {
    match expression {
        Expression::Move(name) => name == resource,
        Expression::Call { args, .. }
        | Expression::RunTask { args, .. }
        | Expression::ListLiteral(args) => {
            args.iter().any(|arg| expression_moves_owner(arg, resource))
        }
        Expression::BinaryOp { left, right, .. } => {
            expression_moves_owner(left, resource)
                || right
                    .as_deref()
                    .is_some_and(|right| expression_moves_owner(right, resource))
        }
        Expression::Index { base, index } => {
            expression_moves_owner(base, resource) || expression_moves_owner(index, resource)
        }
        Expression::StructConstruction { fields } => fields
            .values()
            .any(|value| expression_moves_owner(value, resource)),
        Expression::WaitTask { timeout, .. } => timeout
            .as_deref()
            .is_some_and(|timeout| expression_moves_owner(timeout, resource)),
        _ => false,
    }
}

fn resolve_function_name<'a>(
    raw_name: &'a str,
    scope: &HashMap<String, ValueType>,
    functions: &HashMap<String, FunctionSig>,
) -> Option<&'a str> {
    if functions.contains_key(raw_name) {
        return Some(raw_name);
    }
    if let Some((base, short)) = raw_name.split_once('.') {
        if base == "my" || scope.contains_key(base) {
            return None;
        }
        if functions.contains_key(short) {
            return Some(short);
        }
    }
    None
}

fn resolve_callable<'a, 'n>(
    name: &'n str,
    scope: &HashMap<String, ValueType>,
    functions: &'a HashMap<String, FunctionSig>,
    structs: &'a HashMap<String, StructInfo>,
) -> Option<(&'n str, &'a FunctionSig)> {
    if let Some((receiver, method)) = name.rsplit_once('.')
        && let Some(ValueType::Struct(ty)) = places::lookup(receiver, scope, structs)
    {
        return structs.get(&ty)?.methods.get(method).map(|sig| (name, sig));
    }
    let resolved = resolve_function_name(name, scope, functions)?;
    functions.get(resolved).map(|sig| (resolved, sig))
}

fn parse_declared_type_name(
    name: &str,
    structs: &HashMap<String, StructInfo>,
    nominal_types: &HashMap<String, ValueType>,
) -> ValueType {
    let resolve_struct_name = |raw: &str| -> Option<String> {
        if structs.contains_key(raw) {
            return Some(raw.to_string());
        }
        if let Some((_, short)) = raw.split_once('.')
            && structs.contains_key(short)
        {
            return Some(short.to_string());
        }
        None
    };

    if let Some(inner) = name.strip_prefix("Task(").and_then(|s| s.strip_suffix(')')) {
        return ValueType::Task(Some(Box::new(parse_declared_type_name(
            inner.trim(),
            structs,
            nominal_types,
        ))));
    }
    if name == "Task" {
        return ValueType::Task(None);
    }
    if let Some(inner) = name
        .strip_prefix("Channel(")
        .and_then(|s| s.strip_suffix(')'))
    {
        return ValueType::Channel(Box::new(parse_declared_type_name(
            inner.trim(),
            structs,
            nominal_types,
        )));
    }
    if let Some(inner) = name
        .strip_prefix("Buffer(")
        .and_then(|s| s.strip_suffix(')'))
    {
        return ValueType::Buffer(Box::new(parse_declared_type_name(
            inner.trim(),
            structs,
            nominal_types,
        )));
    }
    if let Some(elem) = name.strip_suffix(" List") {
        let elem = elem.trim();
        let parsed_elem = parse_declared_type_name(elem, structs, nominal_types);
        return ValueType::List(Box::new(parsed_elem));
    }
    let parsed = parse_type_name(name);
    if parsed == ValueType::Unknown {
        let short = name.rsplit('.').next().unwrap_or(name);
        if let Some(nominal) = nominal_types.get(short) {
            return nominal.clone();
        }
    }
    if parsed == ValueType::Unknown
        && let Some(resolved_struct) = resolve_struct_name(name)
    {
        if structs
            .get(&resolved_struct)
            .is_some_and(|info| info.is_external_resource)
        {
            ValueType::ExternalResource(resolved_struct)
        } else {
            ValueType::Struct(resolved_struct)
        }
    } else {
        parsed
    }
}

fn type_contains_memory(ty: &ValueType) -> bool {
    match ty {
        ValueType::Memory => true,
        ValueType::List(inner) | ValueType::Buffer(inner) => type_contains_memory(inner),
        ValueType::Task(Some(inner)) | ValueType::Channel(inner) => type_contains_memory(inner),
        _ => false,
    }
}

fn type_contains_task(ty: &ValueType) -> bool {
    match ty {
        ValueType::Task(_) => true,
        ValueType::List(inner) | ValueType::Channel(inner) | ValueType::Buffer(inner) => {
            type_contains_task(inner)
        }
        _ => false,
    }
}

fn type_contains_channel(ty: &ValueType) -> bool {
    match ty {
        ValueType::Channel(_) => true,
        ValueType::List(inner) | ValueType::Buffer(inner) => type_contains_channel(inner),
        ValueType::Task(Some(inner)) => type_contains_channel(inner),
        _ => false,
    }
}

fn is_value_safe_channel_message(ty: &ValueType, structs: &HashMap<String, StructInfo>) -> bool {
    channel_message_is_safe(ty, structs, &mut Vec::new())
}

fn channel_message_is_safe(
    ty: &ValueType,
    structs: &HashMap<String, StructInfo>,
    visiting: &mut Vec<String>,
) -> bool {
    if type_contains_memory(ty) || type_contains_task(ty) || type_contains_channel(ty) {
        return false;
    }
    match ty {
        ValueType::Struct(name) => {
            if visiting.contains(name) {
                return true;
            }
            let Some(info) = structs.get(name) else {
                return false;
            };
            visiting.push(name.clone());
            let safe = info
                .fields
                .values()
                .all(|field_ty| channel_message_is_safe(field_ty, structs, visiting));
            visiting.pop();
            safe
        }
        ValueType::List(inner) if unicode_sources::enabled() => {
            channel_message_is_safe(inner, structs, visiting)
        }
        ValueType::List(_)
        | ValueType::Buffer(_)
        | ValueType::Canvas
        | ValueType::Image
        | ValueType::Window
        | ValueType::File
        | ValueType::Interrupt
        | ValueType::ExternalResource(_) => false,
        _ => true,
    }
}

fn is_task_safe_boundary_type(
    ty: &ValueType,
    structs: &HashMap<String, StructInfo>,
    allow_channel: bool,
) -> bool {
    task_boundary_is_safe(ty, structs, allow_channel, &mut Vec::new())
}

fn task_boundary_is_safe(
    ty: &ValueType,
    structs: &HashMap<String, StructInfo>,
    allow_channel: bool,
    visiting: &mut Vec<String>,
) -> bool {
    match ty {
        ValueType::ErrorInfo | ValueType::ErrorReason => false,
        ValueType::Int
        | ValueType::I8
        | ValueType::I16
        | ValueType::I32
        | ValueType::I64
        | ValueType::U8
        | ValueType::U16
        | ValueType::U32
        | ValueType::U64
        | ValueType::Float
        | ValueType::F64
        | ValueType::Bool
        | ValueType::Char
        | ValueType::Symbol
        | ValueType::Text
        | ValueType::Path
        | ValueType::Time
        | ValueType::Duration
        | ValueType::ByteSize
        | ValueType::Angle
        | ValueType::Vec2
        | ValueType::Vec3
        | ValueType::Vec4
        | ValueType::Color
        | ValueType::Rect
        | ValueType::Input
        | ValueType::MouseInput
        | ValueType::ButtonState
        | ValueType::Key
        | ValueType::MouseButton
        | ValueType::FileMode
        | ValueType::ImageFilter
        | ValueType::Label(_)
        | ValueType::Tag(_) => true,
        ValueType::Struct(name) => {
            if visiting.contains(name) {
                return true;
            }
            let Some(info) = structs.get(name) else {
                return false;
            };
            visiting.push(name.clone());
            let safe = info
                .fields
                .values()
                .all(|field_ty| task_boundary_is_safe(field_ty, structs, false, visiting));
            visiting.pop();
            safe
        }
        ValueType::Channel(inner) => allow_channel && is_value_safe_channel_message(inner, structs),
        // Unicode boundaries clone List backing; the legacy reference ABI cannot do this safely.
        ValueType::List(inner) if unicode_sources::enabled() => {
            task_boundary_is_safe(inner, structs, false, visiting)
        }
        ValueType::List(_)
        | ValueType::Buffer(_)
        | ValueType::Memory
        | ValueType::Interrupt
        | ValueType::Canvas
        | ValueType::Image
        | ValueType::Window
        | ValueType::File
        | ValueType::ExternalResource(_)
        | ValueType::Task(_)
        | ValueType::NoValue
        | ValueType::Unknown => false,
    }
}

fn ensure_memory_type_allowed(
    stmt: &Statement,
    ty: &ValueType,
    context: &str,
    allow_direct_memory: bool,
) -> Result<(), String> {
    fn contains_explicit_resource(ty: &ValueType) -> bool {
        match ty {
            ValueType::Canvas
            | ValueType::Image
            | ValueType::Window
            | ValueType::File
            | ValueType::Interrupt
            | ValueType::ExternalResource(_) => true,
            ValueType::List(inner)
            | ValueType::Buffer(inner)
            | ValueType::Channel(inner)
            | ValueType::Task(Some(inner)) => contains_explicit_resource(inner),
            _ => false,
        }
    }

    if !matches!(
        ty,
        ValueType::Canvas
            | ValueType::Image
            | ValueType::Window
            | ValueType::File
            | ValueType::Interrupt
            | ValueType::ExternalResource(_)
    ) && contains_explicit_resource(ty)
    {
        return Err(err_at_code(
            stmt,
            SEM_INVALID_CONTEXT,
            format!(
                "{} cannot contain an owning resource; keep each handle in its own binding and transfer it explicitly with 'move'.",
                context
            ),
        ));
    }
    if *ty == ValueType::Memory && allow_direct_memory {
        return Ok(());
    }
    if type_contains_memory(ty) {
        return Err(err_at_code(
            stmt,
            SEM_MEMORY_CAPABILITY,
            format!(
                "illegal Memory value usage: {} must not use Memory as a regular storable/returnable value.",
                context
            ),
        ));
    }
    Ok(())
}

fn ensure_task_type_allowed(
    stmt: &Statement,
    ty: &ValueType,
    context: &str,
    allow_direct_task: bool,
) -> Result<(), String> {
    if matches!(ty, ValueType::Task(_)) && allow_direct_task {
        return Ok(());
    }
    if type_contains_task(ty) {
        return Err(err_at_code(
            stmt,
            SEM_TASK_CAPABILITY,
            format!(
                "illegal Task value usage: {} must not use Task as a regular storable/returnable value.",
                context
            ),
        ));
    }
    Ok(())
}

fn ensure_channel_type_allowed(
    stmt: &Statement,
    ty: &ValueType,
    context: &str,
    allow_direct_channel: bool,
) -> Result<(), String> {
    if matches!(ty, ValueType::Channel(_)) && allow_direct_channel {
        return Ok(());
    }
    if type_contains_channel(ty) {
        return Err(err_at_code(
            stmt,
            SEM_CHANNEL_RULE,
            format!(
                "illegal Channel value usage: {} must not use Channel as a regular storable/returnable value.",
                context
            ),
        ));
    }
    Ok(())
}

fn is_region_relevant_type(
    ty: &ValueType,
    structs: &HashMap<String, StructInfo>,
    visiting: &mut Vec<String>,
) -> bool {
    match ty {
        ValueType::Text | ValueType::Path | ValueType::List(_) => true,
        ValueType::Struct(name) => {
            if visiting.iter().any(|item| item == name) {
                return false;
            }
            let Some(info) = structs.get(name) else {
                return false;
            };
            visiting.push(name.clone());
            let result = info
                .fields
                .values()
                .any(|field_ty| is_region_relevant_type(field_ty, structs, visiting));
            visiting.pop();
            result
        }
        _ => false,
    }
}

fn region_relevant(ty: &ValueType, structs: &HashMap<String, StructInfo>) -> bool {
    is_region_relevant_type(ty, structs, &mut Vec::new())
}

fn memory_is_external(memory_state: &MemoryState, memory_name: &str) -> bool {
    memory_state
        .memories
        .get(memory_name)
        .map(|binding| binding.is_external)
        .unwrap_or(false)
}

fn cleared_value_memory<'a>(state: &'a MemoryState, name: &str) -> Option<&'a String> {
    let name = places::root(name);
    if let Some(regions) = state.invalidated_values.get(name) {
        return regions.iter().min();
    }
    state
        .variable_memory
        .get(name)?
        .iter()
        .filter(|region| {
            state
                .memories
                .get(*region)
                .is_some_and(|binding| binding.is_cleared)
        })
        .min()
}

fn assign_memory_provenance(
    memory_state: &mut MemoryState,
    target: &str,
    ty: &ValueType,
    source_memory: HashSet<String>,
    structs: &HashMap<String, StructInfo>,
) {
    if target.contains('.') {
        return;
    }
    memory_state.invalidated_values.remove(target);
    if region_relevant(ty, structs) && !source_memory.is_empty() {
        for memory_name in &source_memory {
            if let Some(binding) = memory_state.memories.get_mut(memory_name) {
                binding.is_cleared = false;
            }
        }
        memory_state
            .variable_memory
            .insert(target.to_string(), source_memory);
        return;
    }
    memory_state.variable_memory.remove(target);
}

fn ensure_memory_sink_compatible(
    stmt: &Statement,
    memory_state: &MemoryState,
    sink_memory: Option<&HashSet<String>>,
    source_memory: &HashSet<String>,
) -> Result<(), String> {
    for source in source_memory {
        if memory_is_external(memory_state, source)
            || sink_memory.is_some_and(|sink| sink.contains(source))
        {
            continue;
        }
        return Err(err_at_code(
            stmt,
            SEM_MEMORY_RULE,
            format!(
                "memory escape is not allowed: region-owned value from '{}' cannot be stored into a longer-lived owner.",
                source
            ),
        ));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn analyze_statements(
    statements: &[Statement],
    scope: &mut HashMap<String, ValueType>,
    memory_state: &mut MemoryState,
    functions: &HashMap<String, FunctionSig>,
    labels: &HashMap<String, Vec<String>>,
    structs: &HashMap<String, StructInfo>,
    task_context_functions: &HashSet<String>,
    fn_ctx: Option<FnContext>,
    in_loop: bool,
) -> Result<(), String> {
    for stmt in statements {
        let previous_location = current_semantic_location();
        set_semantic_location(statement_loc(stmt));
        let result = analyze_statement(
            stmt,
            scope,
            memory_state,
            functions,
            labels,
            structs,
            task_context_functions,
            fn_ctx.clone(),
            in_loop,
        );
        set_semantic_location(previous_location);
        result?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn analyze_statement(
    stmt: &Statement,
    scope: &mut HashMap<String, ValueType>,
    memory_state: &mut MemoryState,
    functions: &HashMap<String, FunctionSig>,
    labels: &HashMap<String, Vec<String>>,
    structs: &HashMap<String, StructInfo>,
    task_context_functions: &HashSet<String>,
    fn_ctx: Option<FnContext>,
    in_loop: bool,
) -> Result<(), String> {
    memory_effects::apply(stmt, scope, memory_state, functions, structs)?;
    match stmt {
        Statement::MemoryDecl {
            name,
            size,
            kind,
            allow_grow,
            on_error,
            ..
        } => {
            if scope.contains_key(name) {
                return Err(err_at_code(
                    stmt,
                    SEM_REDECLARATION,
                    format!(
                        "redeclaration in same scope: '{}' is already defined.",
                        name
                    ),
                ));
            }
            let size_ty = infer_expression_type(
                size,
                scope,
                memory_state,
                functions,
                structs,
                fn_ctx.as_ref(),
            )?;
            if size_ty != ValueType::ByteSize {
                return Err(err_at_code(
                    stmt,
                    SEM_MEMORY_RULE,
                    format!(
                        "memory(size) expects ByteSize, got {:?}. use a literal like '4kb' or a ByteSize value.",
                        size_ty
                    ),
                ));
            }
            match kind {
                crate::ast_nodes::MemoryKind::Child => {
                    if memory_state.active_memory.is_none() {
                        return Err(err_at_code(
                            stmt,
                            SEM_MEMORY_RULE,
                            "memory.child(size) is allowed only inside 'place in <parent> { ... }'."
                                .to_string(),
                        ));
                    }
                    if *allow_grow {
                        return Err(err_at_code(
                            stmt,
                            SEM_MEMORY_RULE,
                            "child Memory has fixed capacity borrowed from its parent and cannot use 'allow grow'."
                                .to_string(),
                        ));
                    }
                }
                crate::ast_nodes::MemoryKind::Static => {
                    if fn_ctx.is_some() {
                        return Err(err_at_code(
                            stmt,
                            SEM_MEMORY_RULE,
                            "memory.static(size) is allowed only at program root so its buffer cannot be aliased by recursive or concurrent function calls."
                                .to_string(),
                        ));
                    }
                    if !matches!(size.as_ref(), Expression::LiteralByteSize { bytes, .. } if *bytes > 0)
                    {
                        return Err(err_at_code(
                            stmt,
                            SEM_MEMORY_RULE,
                            "memory.static(size) requires a positive compile-time ByteSize literal."
                                .to_string(),
                        ));
                    }
                    if *allow_grow {
                        return Err(err_at_code(
                            stmt,
                            SEM_MEMORY_RULE,
                            "static Memory has fixed capacity and cannot use 'allow grow'."
                                .to_string(),
                        ));
                    }
                }
                crate::ast_nodes::MemoryKind::Dynamic => {}
            }
            scope.insert(name.clone(), ValueType::Memory);
            memory_state.memories.insert(
                name.clone(),
                MemoryBinding {
                    is_external: false,
                    is_cleared: false,
                    clear_generation: 0,
                    parent: (*kind == crate::ast_nodes::MemoryKind::Child)
                        .then(|| memory_state.active_memory.clone())
                        .flatten(),
                },
            );
            if let Some(on_error) = on_error {
                let mut on_error_scope = scope.clone();
                let mut on_error_memory = memory_state.clone();
                memory_effects::recovery(
                    on_error,
                    &mut on_error_scope,
                    &mut on_error_memory,
                    memory_state,
                    functions,
                    labels,
                    structs,
                    task_context_functions,
                    fn_ctx,
                    in_loop,
                )?;
            }
            Ok(())
        }
        Statement::VarDecl {
            name,
            value,
            is_constant,
            declared_type,
            on_error,
            ..
        } => {
            if scope.contains_key(name) {
                return Err(err_at_code(
                    stmt,
                    SEM_REDECLARATION,
                    format!(
                        "redeclaration in same scope: '{}' is already defined.",
                        name
                    ),
                ));
            }
            if contains_variable(value, name) {
                return Err(err_at_code(
                    stmt,
                    SEM_INVALID_INIT,
                    format!(
                        "invalid initialization: '{}' is used in its own initializing expression.",
                        name
                    ),
                ));
            }
            let mut pop_receiver: Option<String> = None;
            let value_ty = if let Some(on_error) = on_error {
                if *is_constant {
                    return Err(err_at_code(
                        stmt,
                        SEM_INVALID_CONTEXT,
                        "fallible declaration must use 'new'; a constant cannot be initialized by an operation that may fail. Initialize the constant with a plain value."
                            .to_string(),
                    ));
                }
                if declared_type.is_none() {
                    return Err(err_at_code(
                        stmt,
                        SEM_TYPE_MISMATCH,
                        format!(
                            "fallible declaration '{}' requires an explicit type: use 'new <Type> {} = ... on error {{ ... }}'.",
                            name, name
                        ),
                    ));
                }
                let Expression::Call {
                    name: call_name,
                    args,
                } = value.as_ref()
                else {
                    return Err(err_at_code(
                        stmt,
                        SEM_INVALID_CONTEXT,
                        "fallible declaration requires a direct danger fn call before 'on error'."
                            .to_string(),
                    ));
                };
                let list_pop = if let Some(list_name) = list_pop_receiver(value) {
                    if let Some(kind) = read_only_binding_kind(memory_state, list_name) {
                        return Err(err_at_code(
                            stmt,
                            SEM_INVALID_CONTEXT,
                            format!("{kind} '{}' cannot be modified.", list_name),
                        ));
                    }
                    let list_ty = infer_expression_type(
                        &places::expression(list_name),
                        scope,
                        memory_state,
                        functions,
                        structs,
                        fn_ctx.as_ref(),
                    )?;
                    let element = match list_ty {
                        ValueType::List(element) => *element,
                        other => {
                            return Err(err_at_code(
                                stmt,
                                SEM_TYPE_MISMATCH,
                                format!(
                                    "fallible declaration pop is supported only for List, got {other:?}."
                                ),
                            ));
                        }
                    };
                    pop_receiver = Some(list_name.to_string());
                    Some(element)
                } else {
                    None
                };
                let channel_receive = if unicode_sources::enabled() {
                    channels::checked_receive(
                        stmt,
                        call_name,
                        args,
                        scope,
                        memory_state,
                        functions,
                        structs,
                        fn_ctx.as_ref(),
                    )?
                } else {
                    None
                };
                let builtin_result = if let Some(element) = list_pop {
                    Some(element)
                } else if let Some((element, _)) = &channel_receive {
                    Some(element.clone())
                } else if let Some(builtin) = builtin_from_name(call_name)
                    && unicode_sources::result(builtin).is_some()
                {
                    Some(unicode_sources::validate(
                        builtin,
                        args,
                        scope,
                        memory_state,
                        functions,
                        structs,
                        fn_ctx.as_ref(),
                    )?)
                } else if matches!(call_name.as_str(), "window.open" | "window.run")
                    || call_name.rsplit_once('.').is_some_and(|(base, method)| {
                        method == "get_framebuffer" && scope.get(base) == Some(&ValueType::Window)
                    })
                {
                    Some(infer_expression_type(
                        value,
                        scope,
                        memory_state,
                        functions,
                        structs,
                        fn_ctx.as_ref(),
                    )?)
                } else if call_name == "images.load_png" {
                    if args.len() != 1 {
                        return Err(err_at_code(
                            stmt,
                            SEM_ARG_COUNT,
                            "images.load_png expects a path.".to_string(),
                        ));
                    }
                    let ty = infer_expression_type(
                        &args[0],
                        scope,
                        memory_state,
                        functions,
                        structs,
                        fn_ctx.as_ref(),
                    )?;
                    if !matches!(ty, ValueType::Path | ValueType::Text) {
                        return Err(err_at_code(
                            stmt,
                            SEM_ARG_TYPE,
                            format!("images.load_png argument 1 expects Path or Text, got {ty:?}."),
                        ));
                    }
                    Some(ValueType::Image)
                } else if call_name == "images.load_rgba8" {
                    if args.len() != 3 {
                        return Err(err_at_code(
                            stmt,
                            SEM_ARG_COUNT,
                            "images.load_rgba8 expects path, width and height.".to_string(),
                        ));
                    }
                    for (index, arg) in args.iter().enumerate() {
                        let ty = infer_expression_type(
                            arg,
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx.as_ref(),
                        )?;
                        let valid = if index == 0 {
                            matches!(ty, ValueType::Path | ValueType::Text)
                        } else {
                            ty == ValueType::Int
                        };
                        if !valid {
                            return Err(err_at_code(
                                stmt,
                                SEM_ARG_TYPE,
                                format!(
                                    "images.load_rgba8 argument {} expects {}, got {ty:?}.",
                                    index + 1,
                                    if index == 0 { "Path or Text" } else { "Int" }
                                ),
                            ));
                        }
                    }
                    Some(ValueType::Image)
                } else if call_name == "fs.open" {
                    validate_file_open_call(
                        args,
                        scope,
                        memory_state,
                        functions,
                        structs,
                        fn_ctx.as_ref(),
                    )?;
                    Some(ValueType::File)
                } else if let Some((file_name, method)) = call_name.split_once('.')
                    && scope.get(file_name) == Some(&ValueType::File)
                {
                    let result = validate_file_method_call(
                        file_name,
                        method,
                        args,
                        scope,
                        memory_state,
                        functions,
                        structs,
                        fn_ctx.as_ref(),
                    )?;
                    if result == ValueType::Unknown {
                        return Err(err_at_code(
                            stmt,
                            SEM_TYPE_MISMATCH,
                            format!(
                                "File method '{}.{}' does not return a value for declaration '{}'.",
                                file_name, method, name
                            ),
                        ));
                    }
                    Some(result)
                } else if let Some(builtin) = builtin_from_name(call_name)
                    && let Some(result) = checked_numeric_conversion_target(builtin)
                {
                    if args.len() != 1 {
                        return Err(err_at_code(
                            stmt,
                            SEM_ARG_COUNT,
                            format!(
                                "builtin '{}' expects 1 argument, got {}.",
                                call_name,
                                args.len()
                            ),
                        ));
                    }
                    let source = infer_expression_type(
                        &args[0],
                        scope,
                        memory_state,
                        functions,
                        structs,
                        fn_ctx.as_ref(),
                    )?;
                    if !is_numeric_type(&source) {
                        return Err(err_at_code(
                            stmt,
                            SEM_TYPE_MISMATCH,
                            format!(
                                "builtin '{}' expects a numeric argument, got {:?}.",
                                call_name, source
                            ),
                        ));
                    }
                    Some(result)
                } else {
                    None
                };
                if let Some(return_type) = builtin_result {
                    if return_type == ValueType::Unknown {
                        return Err(err_at_code(
                            stmt,
                            SEM_TYPE_MISMATCH,
                            format!(
                                "builtin '{call_name}' does not return a value; use '{call_name}(...) on error {{ ... }}' as a statement."
                            ),
                        ));
                    }
                    for arg in args {
                        record_task_effects_in_expr(stmt, arg, scope, memory_state)?;
                    }
                    let mut handler_scope = scope.clone();
                    let mut handler_memory_state = memory_state.clone();
                    analyze_block(
                        on_error,
                        &mut handler_scope,
                        &mut handler_memory_state,
                        functions,
                        labels,
                        structs,
                        task_context_functions,
                        timed_error_context(
                            fn_ctx.clone(),
                            channel_receive.as_ref().is_some_and(|(_, timed)| *timed),
                        ),
                        in_loop,
                    )?;
                    if !block_guarantees_handler_exit(on_error) {
                        return Err(err_at_code(
                            stmt,
                            SEM_INVALID_CONTEXT,
                            format!(
                                "fallible declaration '{}' requires its 'on error' handler to terminate with return, return error, break, or continue; the binding does not exist on failure.",
                                name
                            ),
                        ));
                    }
                    return_type
                } else {
                    if builtin_from_name(call_name).is_some() {
                        return Err(err_at_code(
                            stmt,
                            SEM_INVALID_CONTEXT,
                            format!(
                                "fallible declaration requires danger fn call: builtin '{}' is not danger.",
                                call_name
                            ),
                        ));
                    }
                    let Some((resolved_name, sig)) =
                        resolve_callable(call_name, scope, functions, structs)
                    else {
                        return Err(err_at_code(
                            stmt,
                            SEM_UNKNOWN_FUNCTION,
                            format!("unknown function '{}' in fallible declaration.", call_name),
                        ));
                    };
                    if !sig.is_danger {
                        return Err(err_at_code(
                            stmt,
                            SEM_INVALID_CONTEXT,
                            format!(
                                "fallible declaration requires danger fn call: '{}' is not declared as danger.",
                                call_name
                            ),
                        ));
                    }
                    let Some(return_type) = sig.return_type.clone() else {
                        return Err(err_at_code(
                            stmt,
                            SEM_TYPE_MISMATCH,
                            format!(
                                "danger fn '{}' does not return a value for declaration '{}'.",
                                call_name, name
                            ),
                        ));
                    };
                    validate_call_args(
                        resolved_name,
                        args,
                        sig,
                        scope,
                        memory_state,
                        functions,
                        structs,
                        fn_ctx.as_ref(),
                    )?;
                    for arg in args {
                        record_task_effects_in_expr(stmt, arg, scope, memory_state)?;
                    }
                    let mut handler_scope = scope.clone();
                    let mut handler_memory_state = memory_state.clone();
                    analyze_block(
                        on_error,
                        &mut handler_scope,
                        &mut handler_memory_state,
                        functions,
                        labels,
                        structs,
                        task_context_functions,
                        fn_ctx.clone(),
                        in_loop,
                    )?;
                    if !block_guarantees_handler_exit(on_error) {
                        return Err(err_at_code(
                            stmt,
                            SEM_INVALID_CONTEXT,
                            format!(
                                "fallible declaration '{}' requires its 'on error' handler to terminate with return, return error, break, or continue; the binding does not exist on failure.",
                                name
                            ),
                        ));
                    }
                    return_type
                }
            } else {
                infer_expression_type(
                    value,
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx.as_ref(),
                )?
            };
            let pop_element_type = pop_receiver.as_ref().map(|_| value_ty.clone());
            let final_ty = if let Some(tn) = declared_type {
                let declared = if memory_state.labels.contains_key(tn) {
                    ValueType::Label(tn.clone())
                } else if memory_state.tags.contains_key(tn) {
                    ValueType::Tag(tn.clone())
                } else {
                    let nominal_types = memory_state
                        .labels
                        .keys()
                        .map(|name| (name.clone(), ValueType::Label(name.clone())))
                        .chain(
                            memory_state
                                .tags
                                .keys()
                                .map(|name| (name.clone(), ValueType::Tag(name.clone()))),
                        )
                        .collect();
                    parse_declared_type_name(tn, structs, &nominal_types)
                };
                if matches!(declared, ValueType::Buffer(_)) {
                    return Err(err_at_code(
                        stmt,
                        SEM_INVALID_CONTEXT,
                        "Buffer(T) cannot be stored; use a typed List and pass it to an external function with 'view' or 'edit'."
                            .to_string(),
                    ));
                }
                if on_error.is_none() {
                    validate_expression_for_target(
                        &declared,
                        value,
                        scope,
                        memory_state,
                        functions,
                        structs,
                        fn_ctx.as_ref(),
                    )?;
                }
                if let ValueType::Channel(elem_ty) = &declared
                    && !is_value_safe_channel_message(elem_ty, structs)
                {
                    return Err(err_at_code(
                        stmt,
                        SEM_CHANNEL_RULE,
                        format!(
                            "Channel message type must be value-safe, got {:?}.",
                            elem_ty
                        ),
                    ));
                }
                ensure_memory_type_allowed(stmt, &declared, "variable declaration type", false)?;
                ensure_task_type_allowed(
                    stmt,
                    &declared,
                    "variable declaration type",
                    matches!(declared, ValueType::Task(_)),
                )?;
                ensure_channel_type_allowed(
                    stmt,
                    &declared,
                    "variable declaration type",
                    matches!(declared, ValueType::Channel(_)),
                )?;
                if !can_assign_expression(&declared, &value_ty, value) {
                    return Err(err_at_code(
                        stmt,
                        SEM_TYPE_MISMATCH,
                        format!(
                            "type mismatch in declaration '{}': cannot assign {:?} to {:?}.",
                            name, value_ty, declared
                        ),
                    ));
                }
                declared
            } else {
                if on_error.is_none() {
                    validate_expression_for_target(
                        &value_ty,
                        value,
                        scope,
                        memory_state,
                        functions,
                        structs,
                        fn_ctx.as_ref(),
                    )?;
                }
                value_ty
            };
            if let Some(element_ty) = &pop_element_type
                && final_ty != *element_ty
            {
                return Err(err_at_code(
                    stmt,
                    SEM_TYPE_MISMATCH,
                    format!(
                        "type mismatch in list pop declaration '{}': cannot assign {element_ty:?} to {final_ty:?}; use the list element type.",
                        name
                    ),
                ));
            }
            if declared_type.is_none()
                && matches!(
                    final_ty,
                    ValueType::List(_)
                        | ValueType::Struct(_)
                        | ValueType::Vec2
                        | ValueType::Vec3
                        | ValueType::Vec4
                        | ValueType::Color
                        | ValueType::Rect
                        | ValueType::Canvas
                        | ValueType::Image
                        | ValueType::Window
                        | ValueType::File
                        | ValueType::Memory
                        | ValueType::Task(_)
                        | ValueType::Channel(_)
                        | ValueType::ExternalResource(_)
                        | ValueType::Unknown
                )
            {
                return Err(err_at_code(
                    stmt,
                    SEM_TYPE_MISMATCH,
                    format!(
                        "explicit type required for composite declaration '{}': inferred {:?}. use 'new <Type> {} = ...'.",
                        name, final_ty, name
                    ),
                ));
            }
            if is_movable_resource(&final_ty)
                && matches!(
                    value.as_ref(),
                    Expression::VariableReference(_)
                        | Expression::EditBorrow(_)
                        | Expression::ViewBorrow(_)
                )
            {
                return Err(err_at_code(
                    stmt,
                    SEM_INVALID_CONTEXT,
                    format!(
                        "resource declaration '{}' would copy ownership; use 'move <identifier>' or create a new resource.",
                        name
                    ),
                ));
            }
            ensure_memory_type_allowed(stmt, &final_ty, "variable declaration value", false)?;
            if matches!(final_ty, ValueType::Task(_))
                && !matches!(value.as_ref(), Expression::RunTask { .. })
            {
                return Err(err_at_code(
                    stmt,
                    SEM_TASK_RULE,
                    format!(
                        "Task declaration '{}' requires 'run'; task handles cannot be copied or moved.",
                        name
                    ),
                ));
            }
            ensure_task_type_allowed(
                stmt,
                &final_ty,
                "variable declaration value",
                matches!(final_ty, ValueType::Task(_)),
            )?;
            ensure_channel_type_allowed(
                stmt,
                &final_ty,
                "variable declaration value",
                matches!(final_ty, ValueType::Channel(_)),
            )?;
            if *is_constant
                && matches!(
                    final_ty,
                    ValueType::List(_)
                        | ValueType::Memory
                        | ValueType::Interrupt
                        | ValueType::Canvas
                        | ValueType::Image
                        | ValueType::Window
                        | ValueType::File
                        | ValueType::Task(_)
                        | ValueType::Channel(_)
                        | ValueType::ExternalResource(_)
                )
            {
                return Err(err_at_code(
                    stmt,
                    SEM_INVALID_CONTEXT,
                    format!(
                        "constant binding '{}' requires a value type; mutable capability {:?} is not allowed.",
                        name, final_ty
                    ),
                ));
            }
            let source_memory = if let Some(list_name) = pop_receiver.as_deref() {
                memory_state
                    .variable_memory
                    .get(places::root(list_name))
                    .cloned()
                    .unwrap_or_default()
            } else if matches!(
                final_ty,
                ValueType::List(_) | ValueType::Text | ValueType::Path | ValueType::Struct(_)
            ) && matches!(
                value.as_ref(),
                Expression::VariableReference(_)
                    | Expression::MemberAccess { .. }
                    | Expression::Index { .. }
                    | Expression::StructConstruction { .. }
            ) {
                memory_state.active_memory.clone().into_iter().collect()
            } else {
                infer_expression_memory_provenance(
                    value,
                    &final_ty,
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx.as_ref(),
                )?
            };
            scope.insert(name.clone(), final_ty);
            if *is_constant {
                memory_state.constants.insert(name.clone());
            }
            let final_ty = scope.get(name).cloned().unwrap_or(ValueType::Unknown);
            if matches!(final_ty, ValueType::Channel(_)) && in_loop {
                return Err(err_at_code(
                    stmt,
                    SEM_CHANNEL_RULE,
                    "Channel owner cannot be created inside a loop because break/continue could bypass deterministic cleanup. Create it in the enclosing scope."
                        .to_string(),
                ));
            }
            if matches!(final_ty, ValueType::Channel(_)) && memory_state.active_memory.is_some() {
                return Err(err_at_code(
                    stmt,
                    SEM_CHANNEL_RULE,
                    "Channel owner cannot be created inside 'place in' because recovery control flow could bypass deterministic cleanup. Create it outside the memory region."
                        .to_string(),
                ));
            }
            if let ValueType::Task(result_type) = &final_ty {
                memory_state.tasks.insert(
                    name.clone(),
                    TaskBinding {
                        result_type: result_type.as_ref().map(|ty| (**ty).clone()),
                        waited: false,
                        stopped: false,
                    },
                );
            }
            if let ValueType::Channel(elem_ty) = &final_ty {
                memory_state
                    .channels
                    .insert(name.clone(), (**elem_ty).clone());
                memory_state.channel_owners.insert(name.clone());
            }
            if is_movable_resource(&final_ty) {
                memory_state.ownership.insert(
                    name.clone(),
                    OwnershipBinding {
                        state: OwnershipState::Owned,
                        moved_to: None,
                    },
                );
            }
            if matches!(
                final_ty,
                ValueType::Window | ValueType::File | ValueType::Channel(_)
            ) {
                let lifecycle = match value.as_ref() {
                    Expression::Move(source) => memory_state
                        .resource_lifecycles
                        .get(source)
                        .copied()
                        .unwrap_or(ResourceLifecycle::Open),
                    _ => ResourceLifecycle::Open,
                };
                memory_state
                    .resource_lifecycles
                    .insert(name.clone(), lifecycle);
            }
            if final_ty == ValueType::Interrupt {
                memory_state.interrupt_owners.insert(name.clone());
            }
            if on_error.is_none() {
                record_task_effects_in_expr(stmt, value, scope, memory_state)?;
            }
            assign_memory_provenance(memory_state, name, &final_ty, source_memory, structs);
            Ok(())
        }
        Statement::Assignment { target, value, .. } => {
            let Some(target_ty) = scope.get(target).cloned() else {
                return Err(err_at_code(
                    stmt,
                    SEM_USE_BEFORE_DEF,
                    format!(
                        "use-before-definition: '{}' is not defined in current scope.",
                        target
                    ),
                ));
            };
            if let Some(kind) = read_only_binding_kind(memory_state, target) {
                return Err(err_at_code(
                    stmt,
                    SEM_INVALID_CONTEXT,
                    format!("{} '{}' cannot be reassigned.", kind, target),
                ));
            }
            if target_ty == ValueType::Memory {
                return Err(err_at_code(
                    stmt,
                    SEM_MEMORY_CAPABILITY,
                    format!(
                        "illegal Memory value usage: '{}' cannot be reassigned or copied as a regular value.",
                        target
                    ),
                ));
            }
            if matches!(target_ty, ValueType::Task(_) | ValueType::Channel(_)) {
                return Err(err_at_code(
                    stmt,
                    SEM_TASK_CAPABILITY,
                    format!(
                        "illegal Task/Channel value usage: '{}' cannot be reassigned or copied as a regular value.",
                        target
                    ),
                ));
            }
            if matches!(
                target_ty,
                ValueType::Canvas
                    | ValueType::Image
                    | ValueType::Window
                    | ValueType::File
                    | ValueType::Interrupt
            ) {
                return Err(err_at_code(
                    stmt,
                    SEM_INVALID_CONTEXT,
                    format!(
                        "resource capability '{}' cannot be reassigned or copied; pass it with 'edit' instead.",
                        target
                    ),
                ));
            }
            let value_ty = infer_expression_type(
                value,
                scope,
                memory_state,
                functions,
                structs,
                fn_ctx.as_ref(),
            )?;
            validate_expression_for_target(
                &target_ty,
                value,
                scope,
                memory_state,
                functions,
                structs,
                fn_ctx.as_ref(),
            )?;
            if !can_assign_expression(&target_ty, &value_ty, value) {
                return Err(err_at_code(
                    stmt,
                    SEM_TYPE_MISMATCH,
                    format!(
                        "type mismatch in assignment to '{}': cannot assign {:?} to {:?}.",
                        target, value_ty, target_ty
                    ),
                ));
            }
            let source_memory = if matches!(
                target_ty,
                ValueType::List(_) | ValueType::Text | ValueType::Path | ValueType::Struct(_)
            ) {
                memory_state
                    .variable_memory
                    .get(target)
                    .cloned()
                    .unwrap_or_default()
            } else {
                infer_expression_memory_provenance(
                    value,
                    &target_ty,
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx.as_ref(),
                )?
            };
            ensure_memory_sink_compatible(
                stmt,
                memory_state,
                memory_state.variable_memory.get(target),
                &source_memory,
            )?;
            record_task_effects_in_expr(stmt, value, scope, memory_state)?;
            assign_memory_provenance(memory_state, target, &target_ty, source_memory, structs);
            Ok(())
        }
        Statement::IndexAssignment {
            target,
            prefix_indices,
            index,
            value,
            ..
        } => {
            let mut list_ty = infer_expression_type(
                &Expression::VariableReference(target.clone()),
                scope,
                memory_state,
                functions,
                structs,
                fn_ctx.as_ref(),
            )?;
            if let Some(kind) = read_only_binding_kind(memory_state, target) {
                return Err(err_at_code(
                    stmt,
                    SEM_INVALID_CONTEXT,
                    format!("{} '{}' cannot be modified.", kind, target),
                ));
            }
            for prefix in prefix_indices {
                let index_ty = infer_expression_type(
                    prefix,
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx.as_ref(),
                )?;
                if !is_integer_type(&index_ty) {
                    return Err(err_at_code(
                        stmt,
                        SEM_TYPE_MISMATCH,
                        format!(
                            "indexed assignment to '{}' requires integer index, got {:?}.",
                            target, index_ty
                        ),
                    ));
                }
                let ValueType::List(element) = list_ty else {
                    return Err(err_at_code(
                        stmt,
                        SEM_TYPE_MISMATCH,
                        format!(
                            "indexed assignment requires List at every indexed level of '{}'.",
                            target
                        ),
                    ));
                };
                list_ty = *element;
                record_task_effects_in_expr(stmt, prefix, scope, memory_state)?;
            }
            let ValueType::List(elem_ty) = list_ty else {
                return Err(err_at_code(
                    stmt,
                    SEM_TYPE_MISMATCH,
                    format!(
                        "indexed assignment requires List receiver '{}', got {:?}.",
                        target, list_ty
                    ),
                ));
            };
            let index_ty = infer_expression_type(
                index,
                scope,
                memory_state,
                functions,
                structs,
                fn_ctx.as_ref(),
            )?;
            if !is_integer_type(&index_ty) {
                return Err(err_at_code(
                    stmt,
                    SEM_TYPE_MISMATCH,
                    format!(
                        "indexed assignment to '{}' requires integer index, got {:?}.",
                        target, index_ty
                    ),
                ));
            }
            let value_ty = infer_expression_type(
                value,
                scope,
                memory_state,
                functions,
                structs,
                fn_ctx.as_ref(),
            )?;
            validate_expression_for_target(
                &elem_ty,
                value,
                scope,
                memory_state,
                functions,
                structs,
                fn_ctx.as_ref(),
            )?;
            if !can_assign_expression(&elem_ty, &value_ty, value) {
                return Err(err_at_code(
                    stmt,
                    SEM_TYPE_MISMATCH,
                    format!(
                        "type mismatch in indexed assignment to '{}': cannot assign {:?} to {:?}.",
                        target, value_ty, elem_ty
                    ),
                ));
            }
            // Indexed writes snapshot payload into the existing List allocator.
            record_task_effects_in_expr(stmt, index, scope, memory_state)?;
            record_task_effects_in_expr(stmt, value, scope, memory_state)?;
            Ok(())
        }
        Statement::IncDec { target, .. } => {
            places::require_binding_place(target, scope, structs, fn_ctx.as_ref())?;
            let target_ty = infer_expression_type(
                &places::expression(target),
                scope,
                memory_state,
                functions,
                structs,
                fn_ctx.as_ref(),
            )?;
            if let Some(kind) = read_only_binding_kind(memory_state, target) {
                return Err(err_at_code(
                    stmt,
                    SEM_INVALID_CONTEXT,
                    format!("{} '{}' cannot be modified.", kind, target),
                ));
            }
            if is_numeric_type(&target_ty) {
                Ok(())
            } else {
                Err(err_at_code(
                    stmt,
                    SEM_TYPE_MISMATCH,
                    format!(
                        "increment/decrement requires numeric variable, got {:?}.",
                        target_ty
                    ),
                ))
            }
        }
        Statement::FieldAssignment {
            object,
            field,
            value,
            ..
        } => {
            places::require_binding_place(
                &format!("{object}.{field}"),
                scope,
                structs,
                fn_ctx.as_ref(),
            )?;
            if object != "my"
                && let Some(kind) = read_only_binding_kind(memory_state, object)
            {
                return Err(err_at_code(
                    stmt,
                    SEM_INVALID_CONTEXT,
                    format!("{} '{}' cannot be modified.", kind, object),
                ));
            }
            let owner_ty = if object == "my" {
                let Some(ctx) = fn_ctx.as_ref() else {
                    return Err(err_at_code(
                        stmt,
                        SEM_INVALID_CONTEXT,
                        "my is only allowed inside struct methods.".to_string(),
                    ));
                };
                let Some(self_name) = ctx.self_struct.as_ref() else {
                    return Err(err_at_code(
                        stmt,
                        SEM_INVALID_CONTEXT,
                        "my is only allowed inside struct methods.".to_string(),
                    ));
                };
                ValueType::Struct(self_name.clone())
            } else if let Some(v) = scope.get(object).cloned() {
                v
            } else {
                return Err(err_at_code(
                    stmt,
                    SEM_USE_BEFORE_DEF,
                    format!(
                        "use-before-definition: '{}' is not defined in current scope.",
                        object
                    ),
                ));
            };
            if vector_dimension(&owner_ty).is_some() {
                let valid_field = match &owner_ty {
                    ValueType::Vec2 => matches!(field.as_str(), "x" | "y"),
                    ValueType::Vec3 => matches!(field.as_str(), "x" | "y" | "z"),
                    ValueType::Vec4 => matches!(field.as_str(), "x" | "y" | "z" | "w"),
                    _ => false,
                };
                if !valid_field {
                    return Err(err_at_code(
                        stmt,
                        SEM_TYPE_MISMATCH,
                        format!("unknown vector field '{:?}.{}'.", owner_ty, field),
                    ));
                }
                let value_ty = infer_expression_type(
                    value,
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx.as_ref(),
                )?;
                if !is_numeric_type(&value_ty) {
                    return Err(err_at_code(
                        stmt,
                        SEM_TYPE_MISMATCH,
                        format!(
                            "vector field assignment '{}.{}' expects Int or Float, got {:?}.",
                            object, field, value_ty
                        ),
                    ));
                }
                record_task_effects_in_expr(stmt, value, scope, memory_state)?;
                return Ok(());
            }
            let owner = match &owner_ty {
                ValueType::Struct(name) => name.clone(),
                _ => format!("{:?}", owner_ty),
            };
            let field_ty = places::field_type(owner_ty, field, object, structs)?;
            let value_ty = infer_expression_type(
                value,
                scope,
                memory_state,
                functions,
                structs,
                fn_ctx.as_ref(),
            )?;
            if !can_assign_expression(&field_ty, &value_ty, value) {
                return Err(err_at_code(
                    stmt,
                    SEM_TYPE_MISMATCH,
                    format!(
                        "type mismatch in field assignment '{}.{}': cannot assign {:?} to {:?}.",
                        owner, field, value_ty, field_ty
                    ),
                ));
            }
            let source_memory = if matches!(
                field_ty,
                ValueType::Text | ValueType::Path | ValueType::List(_) | ValueType::Struct(_)
            ) {
                memory_state
                    .variable_memory
                    .get(object)
                    .cloned()
                    .unwrap_or_default()
            } else {
                infer_expression_memory_provenance(
                    value,
                    &field_ty,
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx.as_ref(),
                )?
            };
            let sink_memory = if object == "my" {
                None
            } else {
                memory_state.variable_memory.get(object)
            };
            ensure_memory_sink_compatible(stmt, memory_state, sink_memory, &source_memory)?;
            Ok(())
        }
        Statement::FunctionDef {
            name,
            params,
            body,
            is_external,
            ..
        } => {
            let Some(sig) = functions.get(name) else {
                return Err(sem_err(
                    SEM_INTERNAL,
                    format!("internal error: missing function signature for '{}'.", name),
                ));
            };
            if *is_external {
                return Ok(());
            }
            let mut fn_scope = scope.clone();
            let mut fn_memory_state = MemoryState {
                labels: memory_state.labels.clone(),
                tags: memory_state.tags.clone(),
                error_code_values: memory_state.error_code_values.clone(),
                ..MemoryState::default()
            };
            for (index, p) in params.iter().enumerate() {
                let pty = sig
                    .param_types
                    .get(index)
                    .cloned()
                    .unwrap_or_else(|| param_type_or_default(p));
                fn_scope.insert(p.name.clone(), pty.clone());
                if p.borrow == BorrowMode::View {
                    fn_memory_state.views.insert(p.name.clone());
                }
                if p.borrow == BorrowMode::Move && is_movable_resource(&pty) {
                    fn_memory_state.ownership.insert(
                        p.name.clone(),
                        OwnershipBinding {
                            state: OwnershipState::Owned,
                            moved_to: None,
                        },
                    );
                    if matches!(
                        pty,
                        ValueType::Window | ValueType::File | ValueType::Channel(_)
                    ) {
                        fn_memory_state
                            .resource_lifecycles
                            .insert(p.name.clone(), ResourceLifecycle::Open);
                    }
                    if matches!(pty, ValueType::Channel(_)) {
                        fn_memory_state.channel_owners.insert(p.name.clone());
                    }
                    if pty == ValueType::Interrupt {
                        fn_memory_state.interrupt_owners.insert(p.name.clone());
                    }
                }
                if pty == ValueType::Memory {
                    fn_memory_state.memories.insert(
                        p.name.clone(),
                        MemoryBinding {
                            is_external: true,
                            is_cleared: false,
                            clear_generation: 0,
                            parent: None,
                        },
                    );
                }
                if let ValueType::Channel(elem_ty) = &pty {
                    fn_memory_state
                        .channels
                        .insert(p.name.clone(), (**elem_ty).clone());
                }
            }
            let local_ctx = FnContext {
                is_danger: sig.is_danger,
                return_type: sig.return_type.clone(),
                self_struct: None,
                is_task_context: task_context_functions.contains(name),
                is_timed_error_context: false,
                is_function_context: true,
            };
            analyze_block(
                body,
                &mut fn_scope,
                &mut fn_memory_state,
                functions,
                labels,
                structs,
                task_context_functions,
                Some(local_ctx),
                false,
            )?;
            ensure_external_resources_consumed(&fn_scope, &fn_memory_state, None)?;
            if sig.is_danger && !block_guarantees_termination(body) {
                return Err(err_at_code(
                    stmt,
                    SEM_RETURN_RULE,
                    format!(
                        "danger fn '{}' must end with explicit return/return error on all paths.",
                        name
                    ),
                ));
            }
            Ok(())
        }
        Statement::IfStatement {
            condition,
            then_block,
            else_block,
            ..
        } => {
            let cty = infer_expression_type(
                condition,
                scope,
                memory_state,
                functions,
                structs,
                fn_ctx.as_ref(),
            )?;
            if cty != ValueType::Bool {
                return Err(err_at_code(
                    stmt,
                    SEM_TYPE_MISMATCH,
                    "if condition must be bool.".to_string(),
                ));
            }
            let original_memory_state = memory_state.clone();
            let mut then_scope = scope.clone();
            let mut then_memory_state = original_memory_state.clone();
            analyze_block(
                then_block,
                &mut then_scope,
                &mut then_memory_state,
                functions,
                labels,
                structs,
                task_context_functions,
                fn_ctx.clone(),
                in_loop,
            )?;
            let then_terminates = block_guarantees_termination(then_block);
            if let Some(else_block) = else_block {
                let mut else_scope = scope.clone();
                let mut else_memory_state = memory_state.clone();
                analyze_block(
                    else_block,
                    &mut else_scope,
                    &mut else_memory_state,
                    functions,
                    labels,
                    structs,
                    task_context_functions,
                    fn_ctx.clone(),
                    in_loop,
                )?;
                let else_terminates = block_guarantees_termination(else_block);
                match (then_terminates, else_terminates) {
                    (false, false) => merge_resource_lifecycles(
                        memory_state,
                        &[&then_memory_state, &else_memory_state],
                        &original_memory_state,
                    ),
                    (false, true) => merge_resource_lifecycles(
                        memory_state,
                        &[&then_memory_state],
                        &original_memory_state,
                    ),
                    (true, false) => merge_resource_lifecycles(
                        memory_state,
                        &[&else_memory_state],
                        &original_memory_state,
                    ),
                    (true, true) => {}
                }
            } else if !then_terminates {
                merge_resource_lifecycles(
                    memory_state,
                    &[&then_memory_state, &original_memory_state],
                    &original_memory_state,
                );
            }
            Ok(())
        }
        Statement::ForLoop {
            initialization,
            condition,
            update,
            style,
            body,
            ..
        } => {
            if *style == ForLoopStyle::LegacyCStyle {
                return Err(err_at_code(
                    stmt,
                    SEM_INVALID_CONTEXT,
                    "unsupported context: legacy 'for (init; condition; update)' is parse/format compatibility syntax only; use 'iterate collection as item' or 'for item in collection'."
                        .to_string(),
                ));
            }
            let original_memory_state = memory_state.clone();
            let mut loop_scope = scope.clone();
            let mut loop_memory_state = original_memory_state.clone();
            let range_item_ty = if let Some(collection) = condition {
                ranges::item_type(
                    collection,
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx.as_ref(),
                )?
            } else {
                None
            };
            if let Some(init) = initialization {
                if let Expression::VariableReference(name) = init.as_ref() {
                    let inferred_item_ty = if let Some(ty) = &range_item_ty {
                        ty.clone()
                    } else if let Some(coll) = condition {
                        match infer_expression_type(
                            coll,
                            &loop_scope,
                            &loop_memory_state,
                            functions,
                            structs,
                            fn_ctx.as_ref(),
                        )? {
                            ValueType::List(elem_ty) => (*elem_ty).clone(),
                            ValueType::Text if unicode_sources::enabled() => ValueType::Symbol,
                            ValueType::Text | ValueType::Path => ValueType::Char,
                            other => {
                                return Err(err_at_code(
                                    stmt,
                                    SEM_TYPE_MISMATCH,
                                    format!(
                                        "for/iterate expects List or Text collection, got {:?}.",
                                        other
                                    ),
                                ));
                            }
                        }
                    } else {
                        ValueType::Unknown
                    };
                    loop_scope.insert(name.clone(), inferred_item_ty);
                } else {
                    let _ = infer_expression_type(
                        init,
                        &loop_scope,
                        &loop_memory_state,
                        functions,
                        structs,
                        fn_ctx.as_ref(),
                    )?;
                }
            }
            if let Some(cond) = condition
                && range_item_ty.is_none()
            {
                let _ = infer_expression_type(
                    cond,
                    &loop_scope,
                    &loop_memory_state,
                    functions,
                    structs,
                    fn_ctx.as_ref(),
                )?;
            }
            if let Some(upd) = update {
                let _ = infer_expression_type(
                    upd,
                    &loop_scope,
                    &loop_memory_state,
                    functions,
                    structs,
                    fn_ctx.as_ref(),
                )?;
            }
            analyze_block(
                body,
                &mut loop_scope,
                &mut loop_memory_state,
                functions,
                labels,
                structs,
                task_context_functions,
                fn_ctx,
                true,
            )?;
            memory_effects::check_loop(stmt, &original_memory_state, &loop_memory_state)?;
            if !block_guarantees_termination(body) {
                ensure_loop_preserves_ownership(stmt, &original_memory_state, &loop_memory_state)?;
            }
            merge_resource_lifecycles(
                memory_state,
                &[&original_memory_state, &loop_memory_state],
                &original_memory_state,
            );
            Ok(())
        }
        Statement::WhenBlock {
            when_expression,
            cases,
            else_block,
            ..
        } => {
            let original_memory_state = memory_state.clone();
            let when_ty = infer_expression_type(
                when_expression,
                scope,
                memory_state,
                functions,
                structs,
                fn_ctx.as_ref(),
            )?;
            let mut branch_states = Vec::new();
            for (case_exprs, block) in cases {
                for expr in case_exprs {
                    let case_ty = match (&when_ty, expr) {
                        (ValueType::ErrorReason, Expression::VariableReference(variant)) => {
                            error_details::reason_type(variant)?
                        }
                        (ValueType::Label(name), Expression::VariableReference(variant)) => {
                            if !memory_state
                                .labels
                                .get(name)
                                .map(|variants| variants.contains(variant))
                                .unwrap_or(false)
                            {
                                return Err(err_at_code(
                                    stmt,
                                    SEM_TYPE_MISMATCH,
                                    format!(
                                        "variant '{}' does not belong to label '{}'.",
                                        variant, name
                                    ),
                                ));
                            }
                            ValueType::Label(name.clone())
                        }
                        (ValueType::Tag(name), Expression::VariableReference(variant)) => {
                            if !memory_state
                                .tags
                                .get(name)
                                .map(|variants| variants.contains(variant))
                                .unwrap_or(false)
                            {
                                return Err(err_at_code(
                                    stmt,
                                    SEM_TYPE_MISMATCH,
                                    format!(
                                        "variant '{}' does not belong to tag '{}'.",
                                        variant, name
                                    ),
                                ));
                            }
                            ValueType::Tag(name.clone())
                        }
                        _ => infer_expression_type(
                            expr,
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx.as_ref(),
                        )?,
                    };
                    validate_expression_for_target(
                        &when_ty,
                        expr,
                        scope,
                        memory_state,
                        functions,
                        structs,
                        fn_ctx.as_ref(),
                    )?;
                    if !can_assign_expression(&when_ty, &case_ty, expr)
                        && !can_assign(&case_ty, &when_ty)
                    {
                        return Err(err_at_code(
                            stmt,
                            SEM_TYPE_MISMATCH,
                            format!(
                                "type mismatch in when-case: case type {:?} incompatible with when type {:?}.",
                                case_ty, when_ty
                            ),
                        ));
                    }
                }
                let mut case_scope = scope.clone();
                let mut case_memory_state = original_memory_state.clone();
                analyze_block(
                    block,
                    &mut case_scope,
                    &mut case_memory_state,
                    functions,
                    labels,
                    structs,
                    task_context_functions,
                    fn_ctx.clone(),
                    in_loop,
                )?;
                if !block_guarantees_termination(block) {
                    branch_states.push(case_memory_state);
                }
            }
            if let Some(else_block) = else_block {
                let mut else_scope = scope.clone();
                let mut else_memory_state = original_memory_state.clone();
                analyze_block(
                    else_block,
                    &mut else_scope,
                    &mut else_memory_state,
                    functions,
                    labels,
                    structs,
                    task_context_functions,
                    fn_ctx.clone(),
                    in_loop,
                )?;
                if !block_guarantees_termination(else_block) {
                    branch_states.push(else_memory_state);
                }
            } else {
                branch_states.push(original_memory_state.clone());
            }
            if !branch_states.is_empty() {
                let refs = branch_states.iter().collect::<Vec<_>>();
                merge_resource_lifecycles(memory_state, &refs, &original_memory_state);
            }
            Ok(())
        }
        Statement::WhileLoop {
            condition, body, ..
        } => {
            let cty = infer_expression_type(
                condition,
                scope,
                memory_state,
                functions,
                structs,
                fn_ctx.as_ref(),
            )?;
            if cty != ValueType::Bool {
                return Err(err_at_code(
                    stmt,
                    SEM_TYPE_MISMATCH,
                    "while condition must be bool.".to_string(),
                ));
            }
            let original_memory_state = memory_state.clone();
            let mut while_scope = scope.clone();
            let mut while_memory_state = original_memory_state.clone();
            analyze_block(
                body,
                &mut while_scope,
                &mut while_memory_state,
                functions,
                labels,
                structs,
                task_context_functions,
                fn_ctx,
                true,
            )?;
            memory_effects::check_loop(stmt, &original_memory_state, &while_memory_state)?;
            if !block_guarantees_termination(body) {
                ensure_loop_preserves_ownership(stmt, &original_memory_state, &while_memory_state)?;
            }
            merge_resource_lifecycles(
                memory_state,
                &[&original_memory_state, &while_memory_state],
                &original_memory_state,
            );
            Ok(())
        }
        Statement::LoopStatement { body, .. } => {
            let original_memory_state = memory_state.clone();
            let mut local_scope = scope.clone();
            let mut local_memory_state = original_memory_state.clone();
            analyze_block(
                body,
                &mut local_scope,
                &mut local_memory_state,
                functions,
                labels,
                structs,
                task_context_functions,
                fn_ctx,
                true,
            )?;
            memory_effects::check_loop(stmt, &original_memory_state, &local_memory_state)?;
            if !block_guarantees_termination(body) {
                ensure_loop_preserves_ownership(stmt, &original_memory_state, &local_memory_state)?;
            }
            merge_resource_lifecycles(
                memory_state,
                &[&original_memory_state, &local_memory_state],
                &original_memory_state,
            );
            Ok(())
        }
        Statement::BreakStatement { .. } | Statement::ContinueStatement { .. } => {
            if !in_loop {
                return Err(err_at_code(
                    stmt,
                    SEM_INVALID_CONTEXT,
                    "break/continue are allowed only inside loops.".to_string(),
                ));
            }
            Ok(())
        }
        Statement::PassStatement { .. } => Ok(()),
        Statement::OnErrorBlock { statements, .. }
        | Statement::BlockStatement { statements, .. } => {
            let original_memory_state = memory_state.clone();
            let mut local_scope = scope.clone();
            let mut local_memory_state = memory_state.clone();
            analyze_statements(
                statements,
                &mut local_scope,
                &mut local_memory_state,
                functions,
                labels,
                structs,
                task_context_functions,
                fn_ctx,
                in_loop,
            )?;
            merge_resource_lifecycles(memory_state, &[&local_memory_state], &original_memory_state);
            Ok(())
        }
        Statement::PlaceIn {
            memory_name,
            on_error,
            body,
            ..
        } => {
            let Some(memory_ty) = scope.get(memory_name).cloned() else {
                return Err(err_at_code(
                    stmt,
                    SEM_USE_BEFORE_DEF,
                    format!(
                        "use-before-definition: '{}' is not defined in current scope.",
                        memory_name
                    ),
                ));
            };
            if memory_ty != ValueType::Memory {
                return Err(err_at_code(
                    stmt,
                    SEM_MEMORY_RULE,
                    format!("place in expects Memory target, got {:?}.", memory_ty),
                ));
            }
            if !memory_state.memories.contains_key(memory_name) {
                return Err(err_at_code(
                    stmt,
                    SEM_MEMORY_RULE,
                    format!(
                        "memory '{}' is not available in current function context.",
                        memory_name
                    ),
                ));
            }
            if memory_state.active_memory.as_deref() == Some(memory_name.as_str()) {
                return Err(err_at_code(
                    stmt,
                    SEM_MEMORY_RULE,
                    format!(
                        "nested place in same Memory is forbidden: '{}'. Reuse the current placement block or switch to a different scratch region.",
                        memory_name
                    ),
                ));
            }
            let mut place_scope = scope.clone();
            let mut place_memory_state = memory_state.clone();
            place_memory_state.active_memory = Some(memory_name.clone());
            place_memory_state
                .active_placements
                .insert(memory_name.clone());
            analyze_block(
                body,
                &mut place_scope,
                &mut place_memory_state,
                functions,
                labels,
                structs,
                task_context_functions,
                fn_ctx.clone(),
                in_loop,
            )?;
            for name in scope.keys() {
                if let Some(memory_name) = place_memory_state.variable_memory.get(name).cloned() {
                    memory_state
                        .variable_memory
                        .insert(name.clone(), memory_name);
                } else {
                    memory_state.variable_memory.remove(name);
                }
            }
            memory_state.memories = place_memory_state.memories;
            for name in scope.keys() {
                if let Some(invalidated) = place_memory_state.invalidated_values.get(name) {
                    memory_state
                        .invalidated_values
                        .insert(name.clone(), invalidated.clone());
                } else {
                    memory_state.invalidated_values.remove(name);
                }
            }
            if let Some(on_error) = on_error {
                let mut on_error_scope = scope.clone();
                let mut on_error_memory = memory_state.clone();
                memory_effects::recovery(
                    on_error,
                    &mut on_error_scope,
                    &mut on_error_memory,
                    memory_state,
                    functions,
                    labels,
                    structs,
                    task_context_functions,
                    fn_ctx,
                    in_loop,
                )?;
            }
            Ok(())
        }
        Statement::MemoryClear { memory_name, .. } => {
            let Some(memory_ty) = scope.get(memory_name).cloned() else {
                return Err(err_at_code(
                    stmt,
                    SEM_USE_BEFORE_DEF,
                    format!(
                        "use-before-definition: '{}' is not defined in current scope.",
                        memory_name
                    ),
                ));
            };
            if memory_ty != ValueType::Memory {
                return Err(err_at_code(
                    stmt,
                    SEM_MEMORY_RULE,
                    format!(
                        "reset() is only allowed on Memory values, got {:?}.",
                        memory_ty
                    ),
                ));
            }
            let cleared = memory_effects::affected(memory_state, memory_name);
            if memory_state
                .active_placements
                .iter()
                .any(|active| cleared.contains(active))
            {
                return Err(err_at_code(
                    stmt,
                    SEM_MEMORY_RULE,
                    format!(
                        "forbidden in-block clear: '{}.reset()' is not allowed inside an active 'place in {} {{ ... }}' block. Reset the region after the block or in the trailing on error handler.",
                        memory_name, memory_name
                    ),
                ));
            }
            if !memory_state.memories.contains_key(memory_name) {
                return Err(err_at_code(
                    stmt,
                    SEM_MEMORY_RULE,
                    format!(
                        "memory '{}' is not available in current function context.",
                        memory_name
                    ),
                ));
            }
            memory_effects::invalidate(memory_state, &cleared);
            Ok(())
        }
        Statement::OnBlock {
            trigger,
            target,
            body,
            ..
        } => {
            if trigger == "error" {
                return Err(
                    err_at_code(
                        stmt,
                        SEM_INVALID_CONTEXT,
                        "unsupported context: 'on error { ... }' is not yet semantically bound to a danger call."
                            .to_string(),
                    ),
                );
            }
            if trigger == "interrupt" {
                if fn_ctx.is_some() || in_loop || memory_state.active_memory.is_some() {
                    return Err(err_at_code(
                        stmt,
                        SEM_INVALID_CONTEXT,
                        "on interrupt registration is allowed only at project top level in the host MVP."
                            .to_string(),
                    ));
                }
                let Some(target) = target.as_deref() else {
                    return Err(err_at_code(
                        stmt,
                        SEM_INVALID_CONTEXT,
                        "on interrupt requires an Interrupt capability identifier.".to_string(),
                    ));
                };
                if scope.get(target) != Some(&ValueType::Interrupt)
                    || !memory_state.interrupt_owners.contains(target)
                {
                    return Err(err_at_code(
                        stmt,
                        SEM_INVALID_CONTEXT,
                        format!(
                            "on interrupt target '{}' must be an owning Interrupt capability.",
                            target
                        ),
                    ));
                }
                validate_interrupt_block(body, memory_state, structs)?;
                let mut handler_scope = scope.clone();
                let mut handler_state = memory_state.clone();
                analyze_block(
                    body,
                    &mut handler_scope,
                    &mut handler_state,
                    functions,
                    labels,
                    structs,
                    task_context_functions,
                    fn_ctx,
                    false,
                )?;
                return Ok(());
            }
            Err(err_at_code(
                stmt,
                SEM_INVALID_CONTEXT,
                format!("unsupported on-block trigger '{}'.", trigger),
            ))
        }
        Statement::StopTask { task_name, .. } => {
            let Some(task_ty) = scope.get(task_name).cloned() else {
                return Err(err_at_code(
                    stmt,
                    SEM_USE_BEFORE_DEF,
                    format!(
                        "use-before-definition: '{}' is not defined in current scope.",
                        task_name
                    ),
                ));
            };
            if !matches!(task_ty, ValueType::Task(_)) {
                return Err(err_at_code(
                    stmt,
                    SEM_TASK_RULE,
                    format!("stop expects Task handle, got {:?}.", task_ty),
                ));
            }
            let Some(binding) = memory_state.tasks.get_mut(task_name) else {
                return Err(err_at_code(
                    stmt,
                    SEM_TASK_RULE,
                    format!(
                        "task handle '{}' is not available in current scope.",
                        task_name
                    ),
                ));
            };
            if binding.stopped {
                return Err(err_at_code(
                    stmt,
                    SEM_TASK_RULE,
                    format!("task handle '{}' was already stopped.", task_name),
                ));
            }
            if binding.waited {
                return Err(err_at_code(
                    stmt,
                    SEM_TASK_RULE,
                    format!("task handle '{}' was already waited.", task_name),
                ));
            }
            binding.stopped = true;
            Ok(())
        }
        Statement::DangerAssignOnError {
            target,
            call_name,
            args,
            on_error,
            ..
        } => {
            let resolved_target = places::target_type(
                target,
                scope,
                memory_state,
                functions,
                structs,
                fn_ctx.as_ref(),
            )?;
            if let Some(kind) = read_only_binding_kind(memory_state, target) {
                return Err(err_at_code(
                    stmt,
                    SEM_INVALID_CONTEXT,
                    format!("{kind} '{target}' cannot be reassigned."),
                ));
            }
            if let Some((file_name, "read_all")) = call_name.split_once('.')
                && scope.get(file_name) == Some(&ValueType::File)
            {
                let result_type = validate_file_method_call(
                    file_name,
                    "read_all",
                    args,
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx.as_ref(),
                )?;
                let target_type = &resolved_target;
                if let Some(kind) = read_only_binding_kind(memory_state, target) {
                    return Err(err_at_code(
                        stmt,
                        SEM_INVALID_CONTEXT,
                        format!("{} '{}' cannot be reassigned.", kind, target),
                    ));
                }
                if !can_assign(target_type, &result_type) {
                    return Err(err_at_code(
                        stmt,
                        SEM_TYPE_MISMATCH,
                        format!(
                            "File.read_all target mismatch: '{}' expects {:?}, method returns {:?}.",
                            target, target_type, result_type
                        ),
                    ));
                }
                let mut on_error_scope = scope.clone();
                let mut on_error_memory_state = memory_state.clone();
                return memory_effects::recovery(
                    on_error,
                    &mut on_error_scope,
                    &mut on_error_memory_state,
                    memory_state,
                    functions,
                    labels,
                    structs,
                    task_context_functions,
                    fn_ctx,
                    in_loop,
                );
            }
            if call_name == "__task_wait_for" {
                let (task_name, result_type) = validate_timed_task_wait(
                    stmt,
                    args,
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx.as_ref(),
                )?;
                let Some(result_type) = result_type else {
                    return Err(err_at_code(
                        stmt,
                        SEM_TASK_RULE,
                        format!(
                            "timed wait for void task '{}' cannot assign a result.",
                            task_name
                        ),
                    ));
                };
                let target_type = &resolved_target;
                if let Some(kind) = read_only_binding_kind(memory_state, target) {
                    return Err(err_at_code(
                        stmt,
                        SEM_INVALID_CONTEXT,
                        format!("{} '{}' cannot be reassigned.", kind, target),
                    ));
                }
                if !can_assign(target_type, &result_type) {
                    return Err(err_at_code(
                        stmt,
                        SEM_TYPE_MISMATCH,
                        format!(
                            "timed wait target mismatch: '{}' expects {:?}, task returns {:?}.",
                            target, target_type, result_type
                        ),
                    ));
                }
                let mut handler_state = memory_state.clone();
                memory_state
                    .tasks
                    .get_mut(&task_name)
                    .expect("validated timed task must exist")
                    .waited = true;
                let mut handler_scope = scope.clone();
                return analyze_block(
                    on_error,
                    &mut handler_scope,
                    &mut handler_state,
                    functions,
                    labels,
                    structs,
                    task_context_functions,
                    timed_error_context(fn_ctx, true),
                    in_loop,
                );
            }
            if let Some((element_ty, timed)) = channels::checked_receive(
                stmt,
                call_name,
                args,
                scope,
                memory_state,
                functions,
                structs,
                fn_ctx.as_ref(),
            )? {
                let target_ty = &resolved_target;
                if !can_assign(target_ty, &element_ty) {
                    return Err(err_at_code(
                        stmt,
                        SEM_CHANNEL_RULE,
                        format!(
                            "channel receive target mismatch: '{}' expects {:?}, channel carries {:?}.",
                            target, target_ty, element_ty
                        ),
                    ));
                }
                let mut on_error_scope = scope.clone();
                let mut on_error_memory_state = memory_state.clone();
                return memory_effects::recovery(
                    on_error,
                    &mut on_error_scope,
                    &mut on_error_memory_state,
                    memory_state,
                    functions,
                    labels,
                    structs,
                    task_context_functions,
                    timed_error_context(fn_ctx, timed),
                    in_loop,
                );
            }
            if let Some(builtin) = builtin_from_name(call_name)
                && let Some(converted_ty) = checked_numeric_conversion_target(builtin)
            {
                if args.len() != 1 {
                    return Err(err_at_code(
                        stmt,
                        SEM_ARG_COUNT,
                        format!(
                            "builtin '{}' expects 1 argument, got {}.",
                            call_name,
                            args.len()
                        ),
                    ));
                }
                let target_ty = &resolved_target;
                if let Some(kind) = read_only_binding_kind(memory_state, target) {
                    return Err(err_at_code(
                        stmt,
                        SEM_INVALID_CONTEXT,
                        format!("{} '{}' cannot be reassigned.", kind, target),
                    ));
                }
                if target_ty != &converted_ty {
                    return Err(err_at_code(
                        stmt,
                        SEM_TYPE_MISMATCH,
                        format!(
                            "conversion target mismatch: '{}' returns {:?}, but '{}' has type {:?}.",
                            call_name, converted_ty, target, target_ty
                        ),
                    ));
                }
                let source_ty = infer_expression_type(
                    &args[0],
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx.as_ref(),
                )?;
                if !is_numeric_type(&source_ty) {
                    return Err(err_at_code(
                        stmt,
                        SEM_TYPE_MISMATCH,
                        format!(
                            "builtin '{}' expects a numeric argument, got {:?}.",
                            call_name, source_ty
                        ),
                    ));
                }
                let mut on_error_scope = scope.clone();
                let mut on_error_memory_state = memory_state.clone();
                return memory_effects::recovery(
                    on_error,
                    &mut on_error_scope,
                    &mut on_error_memory_state,
                    memory_state,
                    functions,
                    labels,
                    structs,
                    task_context_functions,
                    fn_ctx,
                    in_loop,
                );
            }
            if let Some(builtin) = builtin_from_name(call_name)
                && unicode_sources::result(builtin).is_some()
            {
                let result = unicode_sources::validate(
                    builtin,
                    args,
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx.as_ref(),
                )?;
                let target_ty = &resolved_target;
                if result == ValueType::Unknown {
                    return Err(err_at_code(
                        stmt,
                        SEM_TYPE_MISMATCH,
                        format!(
                            "builtin '{call_name}' does not return a value; use '{call_name}(...) on error {{ ... }}' as a statement."
                        ),
                    ));
                }
                if let Some(kind) = read_only_binding_kind(memory_state, target) {
                    return Err(err_at_code(
                        stmt,
                        SEM_INVALID_CONTEXT,
                        format!("{kind} '{target}' cannot be reassigned."),
                    ));
                }
                if *target_ty != result {
                    return Err(err_at_code(
                        stmt,
                        SEM_TYPE_MISMATCH,
                        format!(
                            "builtin '{call_name}' returns {:?}, but '{target}' has type {:?}.",
                            result, target_ty
                        ),
                    ));
                }
                return memory_effects::recovery(
                    on_error,
                    &mut scope.clone(),
                    &mut memory_state.clone(),
                    memory_state,
                    functions,
                    labels,
                    structs,
                    task_context_functions,
                    fn_ctx,
                    in_loop,
                );
            }
            if builtin_from_name(call_name).is_some() {
                return Err(err_at_code(
                    stmt,
                    SEM_INVALID_CONTEXT,
                    format!(
                        "on error requires danger fn call: builtin '{}' is not danger in v1.",
                        call_name
                    ),
                ));
            }
            let Some((resolved_name, sig)) = resolve_callable(call_name, scope, functions, structs)
            else {
                return Err(err_at_code(
                    stmt,
                    SEM_UNKNOWN_FUNCTION,
                    format!("unknown function '{}' in on error call.", call_name),
                ));
            };
            if !sig.is_danger {
                return Err(err_at_code(
                    stmt,
                    SEM_INVALID_CONTEXT,
                    format!(
                        "on error requires danger fn call: '{}' is not declared as danger.",
                        call_name
                    ),
                ));
            }
            let target_type = &resolved_target;
            let Some(return_type) = sig.return_type.as_ref() else {
                return Err(err_at_code(
                    stmt,
                    SEM_TYPE_MISMATCH,
                    format!(
                        "danger fn '{}' does not return a value for assignment to '{}'.",
                        call_name, target
                    ),
                ));
            };
            if !can_assign(target_type, return_type) {
                return Err(err_at_code(
                    stmt,
                    SEM_TYPE_MISMATCH,
                    format!(
                        "danger call result type mismatch for '{}': target is {:?}, result is {:?}.",
                        target, target_type, return_type
                    ),
                ));
            }
            validate_call_args(
                resolved_name,
                args,
                sig,
                scope,
                memory_state,
                functions,
                structs,
                fn_ctx.as_ref(),
            )?;
            for arg in args {
                record_task_effects_in_expr(stmt, arg, scope, memory_state)?;
            }
            let mut on_error_scope = scope.clone();
            let mut on_error_memory_state = memory_state.clone();
            memory_effects::recovery(
                on_error,
                &mut on_error_scope,
                &mut on_error_memory_state,
                memory_state,
                functions,
                labels,
                structs,
                task_context_functions,
                fn_ctx,
                in_loop,
            )
        }
        Statement::DangerCallOnError {
            call_name,
            args,
            on_error,
            ..
        } => {
            if let Some((file_name, method @ ("write" | "close"))) = call_name.split_once('.')
                && scope.get(file_name) == Some(&ValueType::File)
            {
                validate_file_method_call(
                    file_name,
                    method,
                    args,
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx.as_ref(),
                )?;
                if method == "close" {
                    memory_state
                        .resource_lifecycles
                        .insert(file_name.to_string(), ResourceLifecycle::Closed);
                }
                let mut on_error_scope = scope.clone();
                let mut on_error_memory_state = memory_state.clone();
                return memory_effects::recovery(
                    on_error,
                    &mut on_error_scope,
                    &mut on_error_memory_state,
                    memory_state,
                    functions,
                    labels,
                    structs,
                    task_context_functions,
                    fn_ctx,
                    in_loop,
                );
            }
            if call_name == "__task_wait_for" {
                let (task_name, _) = validate_timed_task_wait(
                    stmt,
                    args,
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx.as_ref(),
                )?;
                let mut handler_state = memory_state.clone();
                memory_state
                    .tasks
                    .get_mut(&task_name)
                    .expect("validated timed task must exist")
                    .waited = true;
                let mut handler_scope = scope.clone();
                return analyze_block(
                    on_error,
                    &mut handler_scope,
                    &mut handler_state,
                    functions,
                    labels,
                    structs,
                    task_context_functions,
                    timed_error_context(fn_ctx, true),
                    in_loop,
                );
            }
            if call_name.rsplit_once('.').is_some_and(|(base, method)| {
                method == "publish" && scope.get(base) == Some(&ValueType::Window)
            }) {
                infer_expression_type(
                    &Expression::Call {
                        name: call_name.clone(),
                        args: args.clone(),
                    },
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx.as_ref(),
                )?;
                for arg in args {
                    record_task_effects_in_expr(stmt, arg, scope, memory_state)?;
                }
                let mut handler_scope = scope.clone();
                let mut handler_memory = memory_state.clone();
                return memory_effects::recovery(
                    on_error,
                    &mut handler_scope,
                    &mut handler_memory,
                    memory_state,
                    functions,
                    labels,
                    structs,
                    task_context_functions,
                    fn_ctx,
                    in_loop,
                );
            }
            if let Some((window, method @ ("present" | "show" | "close"))) =
                call_name.split_once('.')
                && matches!(scope.get(window), Some(ValueType::Window))
            {
                require_owned_resource(memory_state, window)?;
                if memory_state.views.contains(window) {
                    return Err(err_at_code(
                        stmt,
                        SEM_INVALID_CONTEXT,
                        format!(
                            "view parameter '{}' cannot call mutating method '{}'.",
                            window, method
                        ),
                    ));
                }
                if method == "close" {
                    if !args.is_empty() {
                        return Err(err_at_code(
                            stmt,
                            SEM_INVALID_CONTEXT,
                            "Window.close() does not accept arguments.".to_string(),
                        ));
                    }
                    if !memory_state.resource_lifecycles.contains_key(window) {
                        return Err(err_at_code(
                            stmt,
                            SEM_INVALID_CONTEXT,
                            format!(
                                "only owning Window binding may close '{}'; borrowed window parameters cannot close their owner.",
                                window
                            ),
                        ));
                    }
                    memory_state
                        .resource_lifecycles
                        .insert(window.to_string(), ResourceLifecycle::Closed);
                } else {
                    if !matches!(args.as_slice(), [Expression::EditBorrow(_)]) {
                        return Err(err_at_code(
                            stmt,
                            SEM_ARG_TYPE,
                            format!("Window.{method} requires explicit 'edit <Canvas>' borrow."),
                        ));
                    }
                    let actual_ty = infer_expression_type(
                        &args[0],
                        scope,
                        memory_state,
                        functions,
                        structs,
                        fn_ctx.as_ref(),
                    )?;
                    if actual_ty != ValueType::Canvas {
                        return Err(err_at_code(
                            stmt,
                            SEM_ARG_TYPE,
                            format!("Window.{method} expects Canvas, got {:?}.", actual_ty),
                        ));
                    }
                }
                let mut on_error_scope = scope.clone();
                let mut on_error_memory_state = memory_state.clone();
                return memory_effects::recovery(
                    on_error,
                    &mut on_error_scope,
                    &mut on_error_memory_state,
                    memory_state,
                    functions,
                    labels,
                    structs,
                    task_context_functions,
                    fn_ctx,
                    in_loop,
                );
            }
            if let Some((channel, "close")) = call_name.split_once('.')
                && memory_state.channels.contains_key(channel)
            {
                require_owned_resource(memory_state, channel)?;
                if !args.is_empty() {
                    return Err(err_at_code(
                        stmt,
                        SEM_CHANNEL_RULE,
                        "Channel.close() does not accept arguments.".to_string(),
                    ));
                }
                if !memory_state.channel_owners.contains(channel) {
                    return Err(err_at_code(
                        stmt,
                        SEM_CHANNEL_RULE,
                        format!(
                            "only owning Channel binding may close '{}'; borrowed channel parameters cannot close their owner.",
                            channel
                        ),
                    ));
                }
                memory_state
                    .resource_lifecycles
                    .insert(channel.to_string(), ResourceLifecycle::Closed);
                let mut on_error_scope = scope.clone();
                let mut on_error_memory_state = memory_state.clone();
                return memory_effects::recovery(
                    on_error,
                    &mut on_error_scope,
                    &mut on_error_memory_state,
                    memory_state,
                    functions,
                    labels,
                    structs,
                    task_context_functions,
                    fn_ctx,
                    in_loop,
                );
            }
            if let Some((channel, method @ ("send" | "send_for"))) = call_name.split_once('.')
                && let Some(element_ty) = memory_state.channels.get(channel).cloned()
            {
                require_owned_resource(memory_state, channel)?;
                let expected_args = if method == "send_for" { 2 } else { 1 };
                if args.len() != expected_args {
                    return Err(err_at_code(
                        stmt,
                        SEM_CHANNEL_RULE,
                        format!(
                            "Channel.{method} expects {expected_args} argument(s), got {}.",
                            args.len()
                        ),
                    ));
                }
                let actual_ty = infer_expression_type(
                    &args[0],
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx.as_ref(),
                )?;
                if !can_assign_expression(&element_ty, &actual_ty, &args[0]) {
                    return Err(err_at_code(
                        stmt,
                        SEM_CHANNEL_RULE,
                        format!(
                            "channel send type mismatch: expected {:?}, got {:?}.",
                            element_ty, actual_ty
                        ),
                    ));
                }
                if method == "send_for" {
                    let timeout_ty = infer_expression_type(
                        &args[1],
                        scope,
                        memory_state,
                        functions,
                        structs,
                        fn_ctx.as_ref(),
                    )?;
                    if timeout_ty != ValueType::Duration {
                        return Err(err_at_code(
                            stmt,
                            SEM_CHANNEL_RULE,
                            format!("Channel.send_for expects Duration, got {:?}.", timeout_ty),
                        ));
                    }
                }
                let mut on_error_scope = scope.clone();
                let mut on_error_memory_state = memory_state.clone();
                return memory_effects::recovery(
                    on_error,
                    &mut on_error_scope,
                    &mut on_error_memory_state,
                    memory_state,
                    functions,
                    labels,
                    structs,
                    task_context_functions,
                    timed_error_context(fn_ctx, method == "send_for"),
                    in_loop,
                );
            }
            if let Some(builtin) = builtin_from_name(call_name)
                && unicode_sources::result(builtin).is_some()
            {
                unicode_sources::validate(
                    builtin,
                    args,
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx.as_ref(),
                )?;
                return analyze_block(
                    on_error,
                    &mut scope.clone(),
                    &mut memory_state.clone(),
                    functions,
                    labels,
                    structs,
                    task_context_functions,
                    fn_ctx,
                    in_loop,
                );
            }
            if builtin_from_name(call_name).is_some() {
                return Err(err_at_code(
                    stmt,
                    SEM_INVALID_CONTEXT,
                    format!(
                        "on error requires danger fn call: builtin '{}' is not danger in v1.",
                        call_name
                    ),
                ));
            }
            let Some((resolved_name, sig)) = resolve_callable(call_name, scope, functions, structs)
            else {
                return Err(err_at_code(
                    stmt,
                    SEM_UNKNOWN_FUNCTION,
                    format!("unknown function '{}' in on error call.", call_name),
                ));
            };
            if !sig.is_danger {
                return Err(err_at_code(
                    stmt,
                    SEM_INVALID_CONTEXT,
                    format!(
                        "on error requires danger fn call: '{}' is not declared as danger.",
                        call_name
                    ),
                ));
            }
            validate_call_args(
                resolved_name,
                args,
                sig,
                scope,
                memory_state,
                functions,
                structs,
                fn_ctx.as_ref(),
            )?;
            for arg in args {
                record_task_effects_in_expr(stmt, arg, scope, memory_state)?;
            }
            let mut on_error_scope = scope.clone();
            let mut on_error_memory_state = memory_state.clone();
            memory_effects::recovery(
                on_error,
                &mut on_error_scope,
                &mut on_error_memory_state,
                memory_state,
                functions,
                labels,
                structs,
                task_context_functions,
                fn_ctx,
                in_loop,
            )
        }
        Statement::ListPush {
            list_name, value, ..
        } => {
            let list_ty = infer_expression_type(
                &places::expression(list_name),
                scope,
                memory_state,
                functions,
                structs,
                fn_ctx.as_ref(),
            )?;
            if let Some(kind) = read_only_binding_kind(memory_state, list_name) {
                return Err(err_at_code(
                    stmt,
                    SEM_INVALID_CONTEXT,
                    format!("{kind} '{}' cannot be modified.", list_name),
                ));
            }
            let value_ty = infer_expression_type(
                value,
                scope,
                memory_state,
                functions,
                structs,
                fn_ctx.as_ref(),
            )?;
            match list_ty {
                ValueType::List(elem_ty) => {
                    validate_expression_for_target(
                        &elem_ty,
                        value,
                        scope,
                        memory_state,
                        functions,
                        structs,
                        fn_ctx.as_ref(),
                    )?;
                    if !can_assign_expression(&elem_ty, &value_ty, value) {
                        return Err(err_at_code(
                            stmt,
                            SEM_TYPE_MISMATCH,
                            format!(
                                "type mismatch in list push '{}': cannot push {:?} into {:?}.",
                                list_name, value_ty, elem_ty
                            ),
                        ));
                    }
                    // Push snapshots payload into the existing List allocator.
                    Ok(())
                }
                other => Err(err_at_code(
                    stmt,
                    SEM_TYPE_MISMATCH,
                    format!("push is supported only for List, got {:?}.", other),
                )),
            }
        }
        Statement::ListPopOnError {
            target,
            list_name,
            on_error,
            ..
        } => {
            let target_ty = places::target_type(
                target,
                scope,
                memory_state,
                functions,
                structs,
                fn_ctx.as_ref(),
            )?;
            if let Some(kind) = read_only_binding_kind(memory_state, target) {
                return Err(err_at_code(
                    stmt,
                    SEM_INVALID_CONTEXT,
                    format!("{kind} '{}' cannot be modified.", target),
                ));
            }
            let list_ty = infer_expression_type(
                &places::expression(list_name),
                scope,
                memory_state,
                functions,
                structs,
                fn_ctx.as_ref(),
            )?;
            if let Some(kind) = read_only_binding_kind(memory_state, list_name) {
                return Err(err_at_code(
                    stmt,
                    SEM_INVALID_CONTEXT,
                    format!("{kind} '{}' cannot be modified.", list_name),
                ));
            }
            let elem_ty = match list_ty {
                ValueType::List(elem_ty) => (*elem_ty).clone(),
                other => {
                    return Err(err_at_code(
                        stmt,
                        SEM_TYPE_MISMATCH,
                        format!("pop is supported only for List, got {:?}.", other),
                    ));
                }
            };
            if !can_assign(&target_ty, &elem_ty) {
                return Err(err_at_code(
                    stmt,
                    SEM_TYPE_MISMATCH,
                    format!(
                        "type mismatch in list pop '{}': cannot assign {:?} to {:?}.",
                        list_name, elem_ty, target_ty
                    ),
                ));
            }
            if target_ty != elem_ty {
                return Err(err_at_code(
                    stmt,
                    SEM_TYPE_MISMATCH,
                    format!(
                        "type mismatch in list pop '{}': cannot assign {:?} to {:?}; use the list element type.",
                        list_name, elem_ty, target_ty
                    ),
                ));
            }
            let dependencies = memory_state
                .variable_memory
                .get(if is_legacy_byte_string(&target_ty) {
                    places::root(target)
                } else {
                    places::root(list_name)
                })
                .cloned()
                .unwrap_or_default();
            ensure_memory_sink_compatible(
                stmt,
                memory_state,
                memory_state.variable_memory.get(places::root(target)),
                &dependencies,
            )?;
            assign_memory_provenance(memory_state, target, &target_ty, dependencies, structs);
            let mut on_error_scope = scope.clone();
            let mut on_error_memory_state = memory_state.clone();
            memory_effects::recovery(
                on_error,
                &mut on_error_scope,
                &mut on_error_memory_state,
                memory_state,
                functions,
                labels,
                structs,
                task_context_functions,
                fn_ctx,
                in_loop,
            )
        }
        Statement::ReturnError { code, .. } => {
            if fn_ctx.map(|c| c.is_danger) != Some(true) {
                return Err(err_at_code(
                    stmt,
                    SEM_INVALID_CONTEXT,
                    "return error is allowed only inside danger fn.".to_string(),
                ));
            }
            let Some(error_codes) = labels.get("ErrorCode") else {
                return Err(err_at_code(
                    stmt,
                    SEM_ERRORCODE_RULE,
                    "return error requires label ErrorCode declaration.".to_string(),
                ));
            };
            let variant = code.split('.').next_back().unwrap_or(code.as_str());
            if !error_codes.iter().any(|v| v == variant) {
                return Err(err_at_code(
                    stmt,
                    SEM_ERRORCODE_RULE,
                    format!("unknown ErrorCode variant: '{}'.", code),
                ));
            }
            if memory_state.error_code_values.get(variant).copied() == Some(0) {
                return Err(err_at_code(
                    stmt,
                    SEM_ERRORCODE_RULE,
                    format!(
                        "return error '{}' is not allowed: ErrorCode value 0 is the success status; return a value instead.",
                        variant
                    ),
                ));
            }
            Ok(())
        }
        Statement::ReturnStatement { value, .. } => {
            if let Some(ref ctx) = fn_ctx {
                if let Some(expr) = value {
                    let actual = infer_expression_type(
                        expr,
                        scope,
                        memory_state,
                        functions,
                        structs,
                        fn_ctx.as_ref(),
                    )?;
                    if ctx.is_function_context && ctx.return_type.is_none() && !ctx.is_danger {
                        return Err(err_at_code(
                            stmt,
                            SEM_RETURN_RULE,
                            "function without 'returns' does not produce a value; use 'return' without a value.".to_string(),
                        ));
                    }
                    let source_memory = infer_expression_memory_provenance(
                        expr,
                        &actual,
                        scope,
                        memory_state,
                        functions,
                        structs,
                        fn_ctx.as_ref(),
                    )?;
                    if actual == ValueType::Memory {
                        return Err(err_at_code(
                            stmt,
                            SEM_MEMORY_CAPABILITY,
                            "illegal Memory value usage: Memory handles cannot be returned from functions."
                                .to_string(),
                        ));
                    }
                    if matches!(actual, ValueType::Task(_)) {
                        return Err(err_at_code(
                            stmt,
                            SEM_TASK_CAPABILITY,
                            "illegal Task value usage: Task handles cannot be returned from functions."
                                .to_string(),
                        ));
                    }
                    if is_movable_resource(&actual) && !matches!(expr.as_ref(), Expression::Move(_))
                    {
                        return Err(err_at_code(
                            stmt,
                            SEM_INVALID_CONTEXT,
                            "returning an owning resource requires explicit 'return move <identifier>'."
                                .to_string(),
                        ));
                    }
                    if let Some(memory_name) = source_memory
                        .iter()
                        .filter(|name| !memory_is_external(memory_state, name))
                        .min()
                    {
                        return Err(err_at_code(
                            stmt,
                            SEM_MEMORY_LIFETIME,
                            format!(
                                "cannot return region-owned value from local Memory '{}'. Pass Memory into the function to return values allocated in it.",
                                memory_name
                            ),
                        ));
                    }
                    if let Some(expected) = ctx.return_type.as_ref() {
                        validate_expression_for_target(
                            expected,
                            expr,
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx.as_ref(),
                        )?;
                        if !can_assign_expression(expected, &actual, expr) {
                            return Err(err_at_code(
                                stmt,
                                SEM_TYPE_MISMATCH,
                                format!(
                                    "type mismatch in return: cannot return {:?} where {:?} expected.",
                                    actual, expected
                                ),
                            ));
                        }
                    }
                    record_task_effects_in_expr(stmt, expr, scope, memory_state)?;
                } else if !ctx.is_danger
                    && let Some(expected) = ctx.return_type.as_ref()
                {
                    return Err(err_at_code(
                        stmt,
                        SEM_RETURN_RULE,
                        format!("function returns {:?} and must return a value.", expected),
                    ));
                }
            } else if let Some(expr) = value {
                let _ = infer_expression_type(
                    expr,
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx.as_ref(),
                )?;
                record_task_effects_in_expr(stmt, expr, scope, memory_state)?;
            }
            Ok(())
        }
        Statement::ExpressionStatement { expr, .. } => {
            if matches!(expr.as_ref(), Expression::RunTask { .. }) {
                return Err(err_at_code(
                    stmt,
                    SEM_TASK_RULE,
                    "task handle ignored: assign the result of 'run' to a Task handle and wait it on all paths."
                        .to_string(),
                ));
            }
            let expression_type = infer_expression_type(
                expr,
                scope,
                memory_state,
                functions,
                structs,
                fn_ctx.as_ref(),
            )?;
            if matches!(
                expression_type,
                ValueType::File | ValueType::ExternalResource(_)
            ) {
                return Err(err_at_code(
                    stmt,
                    SEM_INVALID_CONTEXT,
                    "owning external resource result cannot be ignored; bind it to a typed variable and eventually pass it with 'move'."
                        .to_string(),
                ));
            }
            if let Expression::Call { name, .. } = expr.as_ref()
                && let Some((resource, "close")) = name.split_once('.')
                && memory_state.resource_lifecycles.contains_key(resource)
            {
                memory_state
                    .resource_lifecycles
                    .insert(resource.to_string(), ResourceLifecycle::Closed);
            }
            record_task_effects_in_expr(stmt, expr, scope, memory_state)?;
            Ok(())
        }
        Statement::StructDecl { name, methods, .. } => {
            for m in methods {
                let method_sig = structs.get(name).and_then(|info| info.methods.get(&m.name));
                let mut method_scope = scope.clone();
                let mut method_memory_state = MemoryState {
                    labels: memory_state.labels.clone(),
                    tags: memory_state.tags.clone(),
                    error_code_values: memory_state.error_code_values.clone(),
                    ..MemoryState::default()
                };
                method_scope.insert("my".to_string(), ValueType::Struct(name.clone()));
                if structs
                    .get(name)
                    .is_some_and(|info| info.read_only_methods.contains(&m.name))
                {
                    method_memory_state.views.insert("my".to_string());
                }
                for (index, p) in m.params.iter().enumerate() {
                    let pty = method_sig
                        .and_then(|sig| sig.param_types.get(index))
                        .cloned()
                        .unwrap_or_else(|| param_type_or_default(p));
                    method_scope.insert(p.name.clone(), pty.clone());
                    if p.borrow == BorrowMode::View {
                        method_memory_state.views.insert(p.name.clone());
                    }
                    if p.borrow == BorrowMode::Move && is_movable_resource(&pty) {
                        method_memory_state.ownership.insert(
                            p.name.clone(),
                            OwnershipBinding {
                                state: OwnershipState::Owned,
                                moved_to: None,
                            },
                        );
                        if matches!(
                            pty,
                            ValueType::Window | ValueType::File | ValueType::Channel(_)
                        ) {
                            method_memory_state
                                .resource_lifecycles
                                .insert(p.name.clone(), ResourceLifecycle::Open);
                        }
                    }
                    if pty == ValueType::Memory {
                        method_memory_state.memories.insert(
                            p.name.clone(),
                            MemoryBinding {
                                is_external: true,
                                is_cleared: false,
                                clear_generation: 0,
                                parent: None,
                            },
                        );
                    }
                    if let ValueType::Channel(elem_ty) = &pty {
                        method_memory_state
                            .channels
                            .insert(p.name.clone(), (**elem_ty).clone());
                    }
                }
                let method_ctx = FnContext {
                    is_danger: m.is_danger,
                    return_type: method_sig.and_then(|sig| sig.return_type.clone()),
                    self_struct: Some(name.clone()),
                    is_task_context: false,
                    is_timed_error_context: false,
                    is_function_context: true,
                };
                analyze_block(
                    &m.body,
                    &mut method_scope,
                    &mut method_memory_state,
                    functions,
                    labels,
                    structs,
                    task_context_functions,
                    Some(method_ctx),
                    false,
                )?;
                ensure_external_resources_consumed(&method_scope, &method_memory_state, None)?;
            }
            Ok(())
        }
        Statement::LabelDecl { .. } | Statement::TagDecl { .. } => Ok(()),
    }
}

#[allow(clippy::too_many_arguments)]
fn analyze_block(
    block: &BlockStatement,
    scope: &mut HashMap<String, ValueType>,
    memory_state: &mut MemoryState,
    functions: &HashMap<String, FunctionSig>,
    labels: &HashMap<String, Vec<String>>,
    structs: &HashMap<String, StructInfo>,
    task_context_functions: &HashSet<String>,
    fn_ctx: Option<FnContext>,
    in_loop: bool,
) -> Result<(), String> {
    if let Some(name) = &block.error_binding {
        if !unicode_sources::enabled() {
            return Err(sem_err(
                SEM_INVALID_CONTEXT,
                "named 'on error' handlers require the Unicode backend.".into(),
            ));
        }
        if scope.contains_key(name) || name == "ErrorInfo" || name == "ErrorReason" {
            return Err(sem_err(
                SEM_REDECLARATION,
                format!("error binding '{name}' conflicts with an existing name."),
            ));
        }
        scope.insert(name.clone(), ValueType::ErrorInfo);
        memory_state.constants.insert(name.clone());
    }
    let existing_owners = memory_state
        .ownership
        .keys()
        .cloned()
        .collect::<HashSet<_>>();
    analyze_statements(
        &block.statements,
        scope,
        memory_state,
        functions,
        labels,
        structs,
        task_context_functions,
        fn_ctx,
        in_loop,
    )?;
    if let Some(name) = &block.error_binding {
        scope.remove(name);
        memory_state.constants.remove(name);
    }
    ensure_external_resources_consumed(scope, memory_state, Some(&existing_owners))
}

fn timed_error_context(fn_ctx: Option<FnContext>, enabled: bool) -> Option<FnContext> {
    if !enabled {
        return fn_ctx;
    }
    let mut context = fn_ctx.unwrap_or(FnContext {
        is_danger: false,
        return_type: None,
        self_struct: None,
        is_task_context: false,
        is_timed_error_context: false,
        is_function_context: false,
    });
    context.is_timed_error_context = true;
    Some(context)
}

#[allow(clippy::too_many_arguments)]
fn validate_timed_task_wait(
    stmt: &Statement,
    args: &[Expression],
    scope: &HashMap<String, ValueType>,
    memory_state: &MemoryState,
    functions: &HashMap<String, FunctionSig>,
    structs: &HashMap<String, StructInfo>,
    fn_ctx: Option<&FnContext>,
) -> Result<(String, Option<ValueType>), String> {
    let [Expression::VariableReference(task_name), timeout] = args else {
        return Err(err_at_code(
            stmt,
            SEM_TASK_RULE,
            "internal timed wait shape is invalid.".to_string(),
        ));
    };
    let Some(task_ty) = scope.get(task_name) else {
        return Err(err_at_code(
            stmt,
            SEM_USE_BEFORE_DEF,
            format!(
                "use-before-definition: '{}' is not defined in current scope.",
                task_name
            ),
        ));
    };
    if !matches!(task_ty, ValueType::Task(_)) {
        return Err(err_at_code(
            stmt,
            SEM_TASK_RULE,
            format!("timed wait expects Task handle, got {:?}.", task_ty),
        ));
    }
    let Some(binding) = memory_state.tasks.get(task_name) else {
        return Err(err_at_code(
            stmt,
            SEM_TASK_RULE,
            format!(
                "task handle '{}' is not available in current scope.",
                task_name
            ),
        ));
    };
    if binding.waited {
        return Err(err_at_code(
            stmt,
            SEM_TASK_RULE,
            format!("task handle '{}' was already waited.", task_name),
        ));
    }
    let timeout_ty =
        infer_expression_type(timeout, scope, memory_state, functions, structs, fn_ctx)?;
    if timeout_ty != ValueType::Duration {
        return Err(err_at_code(
            stmt,
            SEM_TASK_RULE,
            format!("timed wait expects Duration, got {:?}.", timeout_ty),
        ));
    }
    Ok((task_name.clone(), binding.result_type.clone()))
}

fn param_type_or_default(param: &FunctionParam) -> ValueType {
    param
        .param_type
        .as_deref()
        .map(parse_type_name)
        .unwrap_or(ValueType::Int)
}

fn record_task_effects_in_expr(
    stmt: &Statement,
    expr: &Expression,
    scope: &HashMap<String, ValueType>,
    memory_state: &mut MemoryState,
) -> Result<(), String> {
    match expr {
        Expression::FieldAccess { base, .. } => {
            record_task_effects_in_expr(stmt, base, scope, memory_state)
        }
        Expression::WaitTask { task_name, .. } => {
            let Some(task_ty) = scope.get(task_name) else {
                return Err(err_at_code(
                    stmt,
                    SEM_USE_BEFORE_DEF,
                    format!(
                        "use-before-definition: '{}' is not defined in current scope.",
                        task_name
                    ),
                ));
            };
            if !matches!(task_ty, ValueType::Task(_)) {
                return Err(err_at_code(
                    stmt,
                    SEM_TASK_RULE,
                    format!("wait expects Task handle, got {:?}.", task_ty),
                ));
            }
            let Some(binding) = memory_state.tasks.get_mut(task_name) else {
                return Err(err_at_code(
                    stmt,
                    SEM_TASK_RULE,
                    format!(
                        "task handle '{}' is not available in current scope.",
                        task_name
                    ),
                ));
            };
            if binding.waited {
                return Err(err_at_code(
                    stmt,
                    SEM_TASK_RULE,
                    format!("task handle '{}' was already waited.", task_name),
                ));
            }
            binding.waited = true;
            Ok(())
        }
        Expression::Call { name, args } => {
            for arg in args {
                if let Expression::Move(resource) = arg {
                    mark_resource_moved(memory_state, resource, name.clone())?;
                } else {
                    record_task_effects_in_expr(stmt, arg, scope, memory_state)?;
                }
            }
            Ok(())
        }
        Expression::RunTask { call_name, args } => {
            for arg in args {
                if let Expression::Move(resource) = arg {
                    mark_resource_moved(memory_state, resource, format!("task '{}'", call_name))?;
                } else {
                    record_task_effects_in_expr(stmt, arg, scope, memory_state)?;
                }
            }
            Ok(())
        }
        Expression::Move(name) => mark_resource_moved(memory_state, name, "new owner"),
        Expression::BinaryOp { left, right, .. } => {
            record_task_effects_in_expr(stmt, left, scope, memory_state)?;
            if let Some(right) = right {
                record_task_effects_in_expr(stmt, right, scope, memory_state)?;
            }
            Ok(())
        }
        Expression::Index { base, index } => {
            record_task_effects_in_expr(stmt, base, scope, memory_state)?;
            record_task_effects_in_expr(stmt, index, scope, memory_state)
        }
        Expression::ListLiteral(items) => {
            for item in items {
                record_task_effects_in_expr(stmt, item, scope, memory_state)?;
            }
            Ok(())
        }
        Expression::StructConstruction { fields } => {
            for value in fields.values() {
                record_task_effects_in_expr(stmt, value, scope, memory_state)?;
            }
            Ok(())
        }
        Expression::VariableReference(_)
        | Expression::EditBorrow(_)
        | Expression::ViewBorrow(_)
        | Expression::MemberAccess { .. }
        | Expression::Stopping
        | Expression::TimedOut
        | Expression::LiteralInt(_)
        | Expression::LiteralFloat(_)
        | Expression::LiteralBool(_)
        | Expression::LiteralChar(_)
        | Expression::LiteralString(_)
        | Expression::LiteralDuration { .. }
        | Expression::LiteralByteSize { .. }
        | Expression::LiteralAngle { .. } => Ok(()),
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct TaskFlowBinding {
    stopped: bool,
    line: u32,
    column: u32,
}

type TaskFlowState = HashMap<String, TaskFlowBinding>;

fn open_task_error(name: &str, binding: &TaskFlowBinding) -> String {
    format_diagnostic(
        DiagnosticKind::Semantic,
        Some(SEM_TASK_RULE),
        format!(
            "task handle '{}' must be waited on all paths before leaving its owning scope.",
            name
        ),
        Some(binding.line),
        Some(binding.column),
        None,
    )
}

fn ensure_no_new_task_bindings(
    initial: &TaskFlowState,
    outputs: &[TaskFlowState],
) -> Result<(), String> {
    for output in outputs {
        for (name, binding) in output {
            if !initial.contains_key(name) {
                return Err(open_task_error(name, binding));
            }
        }
    }
    Ok(())
}

fn apply_task_flow_expression(
    stmt: &Statement,
    expr: &Expression,
    state: &mut TaskFlowState,
) -> Result<(), String> {
    match expr {
        Expression::FieldAccess { base, .. } => apply_task_flow_expression(stmt, base, state),
        Expression::RunTask { .. } => Err(err_at_code(
            stmt,
            SEM_TASK_RULE,
            "task handle ignored: 'run' is only allowed as the initializer of an owning Task declaration."
                .to_string(),
        )),
        Expression::WaitTask { task_name, .. } => {
            if state.remove(task_name).is_none() {
                return Err(err_at_code(
                    stmt,
                    SEM_TASK_RULE,
                    format!(
                        "task handle '{}' is not live on every path at this wait.",
                        task_name
                    ),
                ));
            }
            Ok(())
        }
        Expression::Call { args, .. } | Expression::ListLiteral(args) => {
            for arg in args {
                apply_task_flow_expression(stmt, arg, state)?;
            }
            Ok(())
        }
        Expression::Index { base, index } => {
            apply_task_flow_expression(stmt, base, state)?;
            apply_task_flow_expression(stmt, index, state)
        }
        Expression::BinaryOp { left, right, .. } => {
            apply_task_flow_expression(stmt, left, state)?;
            if let Some(right) = right {
                apply_task_flow_expression(stmt, right, state)?;
            }
            Ok(())
        }
        Expression::StructConstruction { fields } => {
            for value in fields.values() {
                apply_task_flow_expression(stmt, value, state)?;
            }
            Ok(())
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
        | Expression::EditBorrow(_)
        | Expression::ViewBorrow(_)
        | Expression::Move(_)
        | Expression::MemberAccess { .. }
        | Expression::Stopping
        | Expression::TimedOut => Ok(()),
    }
}

fn apply_task_flow_expressions(
    stmt: &Statement,
    expressions: &[Expression],
    state: &mut TaskFlowState,
) -> Result<(), String> {
    for expression in expressions {
        apply_task_flow_expression(stmt, expression, state)?;
    }
    Ok(())
}

fn expression_uses_task_handle(expr: &Expression, names: &HashSet<String>) -> bool {
    match expr {
        Expression::WaitTask { task_name, timeout } => {
            names.contains(task_name)
                || timeout
                    .as_deref()
                    .map(|timeout| expression_uses_task_handle(timeout, names))
                    .unwrap_or(false)
        }
        Expression::Call { args, .. }
        | Expression::RunTask { args, .. }
        | Expression::ListLiteral(args) => args
            .iter()
            .any(|arg| expression_uses_task_handle(arg, names)),
        Expression::Index { base, index } => {
            expression_uses_task_handle(base, names) || expression_uses_task_handle(index, names)
        }
        Expression::BinaryOp { left, right, .. } => {
            expression_uses_task_handle(left, names)
                || right
                    .as_deref()
                    .map(|expr| expression_uses_task_handle(expr, names))
                    .unwrap_or(false)
        }
        Expression::StructConstruction { fields } => fields
            .values()
            .any(|value| expression_uses_task_handle(value, names)),
        _ => false,
    }
}

fn statements_use_task_handle(statements: &[Statement], names: &HashSet<String>) -> bool {
    statements.iter().any(|stmt| match stmt {
        Statement::StopTask { task_name, .. } => names.contains(task_name),
        Statement::VarDecl {
            value, on_error, ..
        } => {
            expression_uses_task_handle(value, names)
                || on_error
                    .as_deref()
                    .is_some_and(|block| statements_use_task_handle(&block.statements, names))
        }
        Statement::IndexAssignment {
            prefix_indices,
            index,
            value,
            ..
        } => {
            prefix_indices
                .iter()
                .any(|prefix| expression_uses_task_handle(prefix, names))
                || expression_uses_task_handle(index, names)
                || expression_uses_task_handle(value, names)
        }
        Statement::Assignment { value, .. }
        | Statement::FieldAssignment { value, .. }
        | Statement::ListPush { value, .. }
        | Statement::ExpressionStatement { expr: value, .. } => {
            expression_uses_task_handle(value, names)
        }
        Statement::ReturnStatement {
            value: Some(value), ..
        } => expression_uses_task_handle(value, names),
        Statement::IfStatement {
            condition,
            then_block,
            else_block,
            ..
        } => {
            expression_uses_task_handle(condition, names)
                || statements_use_task_handle(&then_block.statements, names)
                || else_block
                    .as_deref()
                    .map(|block| statements_use_task_handle(&block.statements, names))
                    .unwrap_or(false)
        }
        Statement::ForLoop { body, .. }
        | Statement::WhileLoop { body, .. }
        | Statement::LoopStatement { body, .. }
        | Statement::OnBlock { body, .. } => statements_use_task_handle(&body.statements, names),
        Statement::WhenBlock {
            when_expression,
            cases,
            else_block,
            ..
        } => {
            expression_uses_task_handle(when_expression, names)
                || cases
                    .iter()
                    .any(|(_, block)| statements_use_task_handle(&block.statements, names))
                || else_block
                    .as_deref()
                    .map(|block| statements_use_task_handle(&block.statements, names))
                    .unwrap_or(false)
        }
        Statement::PlaceIn { body, on_error, .. } => {
            statements_use_task_handle(&body.statements, names)
                || on_error
                    .as_deref()
                    .map(|block| statements_use_task_handle(&block.statements, names))
                    .unwrap_or(false)
        }
        Statement::MemoryDecl { on_error, .. } => on_error
            .as_deref()
            .map(|block| statements_use_task_handle(&block.statements, names))
            .unwrap_or(false),
        Statement::DangerAssignOnError { args, on_error, .. }
        | Statement::DangerCallOnError { args, on_error, .. } => {
            args.iter()
                .any(|arg| expression_uses_task_handle(arg, names))
                || statements_use_task_handle(&on_error.statements, names)
        }
        Statement::ListPopOnError { on_error, .. } => {
            statements_use_task_handle(&on_error.statements, names)
        }
        Statement::BlockStatement { statements, .. }
        | Statement::OnErrorBlock { statements, .. } => {
            statements_use_task_handle(statements, names)
        }
        Statement::StructDecl { methods, .. } => methods
            .iter()
            .any(|method| statements_use_task_handle(&method.body.statements, names)),
        _ => false,
    })
}

fn validate_loop_task_flow(
    stmt: &Statement,
    body: &BlockStatement,
    states: Vec<TaskFlowState>,
) -> Result<Vec<TaskFlowState>, String> {
    let mut outputs = Vec::new();
    for state in states {
        let outer_names = state.keys().cloned().collect::<HashSet<_>>();
        if statements_use_task_handle(&body.statements, &outer_names) {
            return Err(err_at_code(
                stmt,
                SEM_TASK_RULE,
                "task lifecycle cannot depend on a loop iteration; create, stop and wait the task outside the loop, or complete its full lifecycle inside one iteration."
                    .to_string(),
            ));
        }
        let body_outputs = process_task_flow_statements(&body.statements, vec![state.clone()])?;
        ensure_no_new_task_bindings(&state, &body_outputs)?;
        if body_outputs.iter().any(|output| output != &state) {
            return Err(err_at_code(
                stmt,
                SEM_TASK_RULE,
                "task lifecycle cannot depend on a loop iteration; create, stop and wait the task outside the loop, or complete its full lifecycle inside one iteration."
                    .to_string(),
            ));
        }
        outputs.push(state);
    }
    Ok(outputs)
}

fn process_task_flow_statement(
    stmt: &Statement,
    states: Vec<TaskFlowState>,
) -> Result<Vec<TaskFlowState>, String> {
    match stmt {
        Statement::VarDecl {
            name,
            value,
            on_error,
            loc,
            ..
        } => {
            let mut outputs = Vec::new();
            for mut state in states {
                if let Some(on_error) = on_error {
                    let _ =
                        process_task_flow_statements(&on_error.statements, vec![state.clone()])?;
                }
                if let Expression::RunTask { args, .. } = value.as_ref() {
                    apply_task_flow_expressions(stmt, args, &mut state)?;
                    if state.contains_key(name) {
                        return Err(err_at_code(
                            stmt,
                            SEM_TASK_RULE,
                            format!("task handle '{}' already has an active owner.", name),
                        ));
                    }
                    state.insert(
                        name.clone(),
                        TaskFlowBinding {
                            stopped: false,
                            line: loc.line,
                            column: loc.column,
                        },
                    );
                } else {
                    apply_task_flow_expression(stmt, value, &mut state)?;
                }
                outputs.push(state);
            }
            Ok(outputs)
        }
        Statement::StopTask { task_name, .. } => {
            let mut outputs = Vec::new();
            for mut state in states {
                let Some(binding) = state.get_mut(task_name) else {
                    return Err(err_at_code(
                        stmt,
                        SEM_TASK_RULE,
                        format!(
                            "task handle '{}' is not live on every path at this stop.",
                            task_name
                        ),
                    ));
                };
                if binding.stopped {
                    return Err(err_at_code(
                        stmt,
                        SEM_TASK_RULE,
                        format!("task handle '{}' was already stopped.", task_name),
                    ));
                }
                binding.stopped = true;
                outputs.push(state);
            }
            Ok(outputs)
        }
        Statement::ExpressionStatement { expr, .. } => {
            let mut outputs = Vec::new();
            for mut state in states {
                apply_task_flow_expression(stmt, expr, &mut state)?;
                outputs.push(state);
            }
            Ok(outputs)
        }
        Statement::IndexAssignment {
            prefix_indices,
            index,
            value,
            ..
        } => {
            let mut outputs = Vec::new();
            for mut state in states {
                for prefix in prefix_indices {
                    apply_task_flow_expression(stmt, prefix, &mut state)?;
                }
                apply_task_flow_expression(stmt, index, &mut state)?;
                apply_task_flow_expression(stmt, value, &mut state)?;
                outputs.push(state);
            }
            Ok(outputs)
        }
        Statement::Assignment { value, .. }
        | Statement::FieldAssignment { value, .. }
        | Statement::ListPush { value, .. } => {
            let mut outputs = Vec::new();
            for mut state in states {
                apply_task_flow_expression(stmt, value, &mut state)?;
                outputs.push(state);
            }
            Ok(outputs)
        }
        Statement::ReturnStatement { value, .. } => {
            for mut state in states {
                if let Some(value) = value {
                    apply_task_flow_expression(stmt, value, &mut state)?;
                }
                if let Some((name, binding)) = state.iter().next() {
                    return Err(open_task_error(name, binding));
                }
            }
            Ok(Vec::new())
        }
        Statement::ReturnError { .. } => {
            for state in states {
                if let Some((name, binding)) = state.iter().next() {
                    return Err(open_task_error(name, binding));
                }
            }
            Ok(Vec::new())
        }
        Statement::IfStatement {
            condition,
            then_block,
            else_block,
            ..
        } => {
            let mut outputs = Vec::new();
            for mut state in states {
                apply_task_flow_expression(stmt, condition, &mut state)?;
                let then_outputs =
                    process_task_flow_statements(&then_block.statements, vec![state.clone()])?;
                ensure_no_new_task_bindings(&state, &then_outputs)?;
                outputs.extend(then_outputs);
                if let Some(else_block) = else_block {
                    let else_outputs =
                        process_task_flow_statements(&else_block.statements, vec![state.clone()])?;
                    ensure_no_new_task_bindings(&state, &else_outputs)?;
                    outputs.extend(else_outputs);
                } else {
                    outputs.push(state);
                }
            }
            Ok(outputs)
        }
        Statement::WhenBlock {
            when_expression,
            cases,
            else_block,
            ..
        } => {
            let mut outputs = Vec::new();
            for mut state in states {
                apply_task_flow_expression(stmt, when_expression, &mut state)?;
                for (_, block) in cases {
                    let case_outputs =
                        process_task_flow_statements(&block.statements, vec![state.clone()])?;
                    ensure_no_new_task_bindings(&state, &case_outputs)?;
                    outputs.extend(case_outputs);
                }
                if let Some(else_block) = else_block {
                    let else_outputs =
                        process_task_flow_statements(&else_block.statements, vec![state.clone()])?;
                    ensure_no_new_task_bindings(&state, &else_outputs)?;
                    outputs.extend(else_outputs);
                } else {
                    outputs.push(state);
                }
            }
            Ok(outputs)
        }
        Statement::ForLoop { body, .. }
        | Statement::WhileLoop { body, .. }
        | Statement::LoopStatement { body, .. } => validate_loop_task_flow(stmt, body, states),
        Statement::BlockStatement { statements, .. }
        | Statement::OnErrorBlock { statements, .. } => {
            let mut outputs = Vec::new();
            for state in states {
                let block_outputs = process_task_flow_statements(statements, vec![state.clone()])?;
                ensure_no_new_task_bindings(&state, &block_outputs)?;
                outputs.extend(block_outputs);
            }
            Ok(outputs)
        }
        Statement::OnBlock { body, .. } => process_task_flow_statements(&body.statements, states),
        Statement::PlaceIn { body, on_error, .. } => {
            let mut outputs = Vec::new();
            for state in states {
                let body_outputs =
                    process_task_flow_statements(&body.statements, vec![state.clone()])?;
                ensure_no_new_task_bindings(&state, &body_outputs)?;
                outputs.extend(body_outputs);
                if let Some(on_error) = on_error {
                    let error_outputs =
                        process_task_flow_statements(&on_error.statements, vec![state.clone()])?;
                    ensure_no_new_task_bindings(&state, &error_outputs)?;
                    outputs.extend(error_outputs);
                }
            }
            Ok(outputs)
        }
        Statement::MemoryDecl { on_error, .. } => {
            if let Some(on_error) = on_error {
                let mut outputs = Vec::new();
                for state in states {
                    outputs.push(state.clone());
                    let error_outputs =
                        process_task_flow_statements(&on_error.statements, vec![state.clone()])?;
                    ensure_no_new_task_bindings(&state, &error_outputs)?;
                    outputs.extend(error_outputs);
                }
                Ok(outputs)
            } else {
                Ok(states)
            }
        }
        Statement::DangerAssignOnError {
            call_name,
            args,
            on_error,
            ..
        }
        | Statement::DangerCallOnError {
            call_name,
            args,
            on_error,
            ..
        } => {
            let mut outputs = Vec::new();
            for mut state in states {
                if call_name == "__task_wait_for" {
                    let [Expression::VariableReference(task_name), timeout] = args.as_slice()
                    else {
                        return Err(err_at_code(
                            stmt,
                            SEM_TASK_RULE,
                            "internal timed wait shape is invalid.".to_string(),
                        ));
                    };
                    apply_task_flow_expression(stmt, timeout, &mut state)?;
                    if !state.contains_key(task_name) {
                        return Err(err_at_code(
                            stmt,
                            SEM_TASK_RULE,
                            format!(
                                "task handle '{}' is not live on every path at this timed wait.",
                                task_name
                            ),
                        ));
                    }

                    let mut success_state = state.clone();
                    success_state.remove(task_name);
                    outputs.push(success_state);

                    let error_outputs =
                        process_task_flow_statements(&on_error.statements, vec![state.clone()])?;
                    ensure_no_new_task_bindings(&state, &error_outputs)?;
                    outputs.extend(error_outputs);
                    continue;
                }
                apply_task_flow_expressions(stmt, args, &mut state)?;
                outputs.push(state.clone());
                let error_outputs =
                    process_task_flow_statements(&on_error.statements, vec![state.clone()])?;
                ensure_no_new_task_bindings(&state, &error_outputs)?;
                outputs.extend(error_outputs);
            }
            Ok(outputs)
        }
        Statement::ListPopOnError { on_error, .. } => {
            let mut outputs = states.clone();
            for state in states {
                let error_outputs =
                    process_task_flow_statements(&on_error.statements, vec![state.clone()])?;
                ensure_no_new_task_bindings(&state, &error_outputs)?;
                outputs.extend(error_outputs);
            }
            Ok(outputs)
        }
        Statement::BreakStatement { .. } | Statement::ContinueStatement { .. } => {
            for state in &states {
                if let Some((name, binding)) = state.iter().next() {
                    return Err(open_task_error(name, binding));
                }
            }
            Ok(Vec::new())
        }
        Statement::FunctionDef { .. }
        | Statement::StructDecl { .. }
        | Statement::MemoryClear { .. }
        | Statement::IncDec { .. }
        | Statement::PassStatement { .. }
        | Statement::LabelDecl { .. }
        | Statement::TagDecl { .. } => Ok(states),
    }
}

fn process_task_flow_statements(
    statements: &[Statement],
    mut states: Vec<TaskFlowState>,
) -> Result<Vec<TaskFlowState>, String> {
    for stmt in statements {
        if states.is_empty() {
            break;
        }
        states = process_task_flow_statement(stmt, states)?;
        // Equivalent task states need only one continuation, not one per branch history.
        let mut seen = HashSet::new();
        states.retain(|state| {
            let mut key = state.iter().collect::<Vec<_>>();
            key.sort_unstable_by_key(|(name, _)| *name);
            seen.insert(
                key.into_iter()
                    .map(|(name, binding)| (name.clone(), binding.clone()))
                    .collect::<Vec<_>>(),
            )
        });
    }
    Ok(states)
}

fn ensure_task_flow_finished(states: &[TaskFlowState]) -> Result<(), String> {
    for state in states {
        if let Some((name, binding)) = state.iter().next() {
            return Err(open_task_error(name, binding));
        }
    }
    Ok(())
}

fn validate_task_lifecycle(program: &Program) -> Result<(), String> {
    let top_level =
        process_task_flow_statements(&program.statements, vec![TaskFlowState::default()])?;
    ensure_task_flow_finished(&top_level)?;

    for stmt in &program.statements {
        match stmt {
            Statement::FunctionDef { body, .. } => {
                let states =
                    process_task_flow_statements(&body.statements, vec![TaskFlowState::default()])?;
                ensure_task_flow_finished(&states)?;
            }
            Statement::StructDecl { methods, .. } => {
                for method in methods {
                    let states = process_task_flow_statements(
                        &method.body.statements,
                        vec![TaskFlowState::default()],
                    )?;
                    ensure_task_flow_finished(&states)?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn infer_expression_type(
    expr: &Expression,
    scope: &HashMap<String, ValueType>,
    memory_state: &MemoryState,
    functions: &HashMap<String, FunctionSig>,
    structs: &HashMap<String, StructInfo>,
    fn_ctx: Option<&FnContext>,
) -> Result<ValueType, String> {
    if constant_integer_value(expr).is_some_and(|value| value < i128::from(i64::MIN)) {
        return Err(sem_err(
            SEM_TYPE_MISMATCH,
            "negative integer literal exceeds i64 range.".to_string(),
        ));
    }
    match expr {
        Expression::LiteralInt(_) => Ok(ValueType::Int),
        Expression::LiteralFloat(_) => Ok(ValueType::Float),
        Expression::LiteralBool(_) => Ok(ValueType::Bool),
        Expression::LiteralChar(_) => Ok(ValueType::Char),
        Expression::LiteralString(_) => Ok(ValueType::Text),
        Expression::LiteralDuration { .. } => Ok(ValueType::Duration),
        Expression::LiteralByteSize { .. } => Ok(ValueType::ByteSize),
        Expression::LiteralAngle { .. } => Ok(ValueType::Angle),
        Expression::ListLiteral(items) => {
            if items.is_empty() {
                return Ok(ValueType::List(Box::new(ValueType::Unknown)));
            }
            let item_types = items
                .iter()
                .map(|item| {
                    infer_expression_type(item, scope, memory_state, functions, structs, fn_ctx)
                })
                .collect::<Result<Vec<_>, _>>()?;
            if item_types.contains(&ValueType::Symbol) {
                for (item, ty) in items.iter().zip(&item_types) {
                    validate_expression_for_target(
                        &ValueType::Symbol,
                        item,
                        scope,
                        memory_state,
                        functions,
                        structs,
                        fn_ctx,
                    )?;
                    if !can_assign_expression(&ValueType::Symbol, ty, item) {
                        return Err(sem_err(
                            SEM_TYPE_MISMATCH,
                            "Symbol list literal cannot mix Text/Char/numeric values.".to_string(),
                        ));
                    }
                }
                return Ok(ValueType::List(Box::new(ValueType::Symbol)));
            }
            let mut elem_ty = item_types[0].clone();
            for item_ty in &item_types[1..] {
                if can_assign(&elem_ty, item_ty) {
                    continue;
                }
                if can_assign(item_ty, &elem_ty) {
                    elem_ty = item_ty.clone();
                    continue;
                }
                return Err(sem_err(
                    SEM_TYPE_MISMATCH,
                    format!(
                        "type mismatch in list literal: cannot mix {:?} and {:?}.",
                        elem_ty, item_ty
                    ),
                ));
            }
            Ok(ValueType::List(Box::new(elem_ty)))
        }
        Expression::VariableReference(name) => {
            if name.contains('.') {
                return infer_expression_type(
                    &places::expression(name),
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx,
                );
            }
            if let Some(ty) = builtin_constant_type(name) {
                Ok(ty)
            } else {
                require_owned_resource(memory_state, name)?;
                if let Some(memory_name) = cleared_value_memory(memory_state, name) {
                    return Err(sem_err(
                        SEM_MEMORY_LIFETIME,
                        format!(
                            "use-after-clear: '{}' refers to memory '{}' that was cleared.",
                            name, memory_name
                        ),
                    ));
                }
                scope.get(name).cloned().ok_or_else(|| {
                    sem_err(
                        SEM_USE_BEFORE_DEF,
                        format!(
                            "use-before-definition: '{}' is not defined in current scope.",
                            name
                        ),
                    )
                })
            }
        }
        Expression::EditBorrow(name) => {
            places::require_binding_place(name, scope, structs, fn_ctx)?;
            require_owned_resource(memory_state, name)?;
            if let Some(region) = cleared_value_memory(memory_state, name) {
                return Err(sem_err(
                    SEM_MEMORY_LIFETIME,
                    format!(
                        "use-after-clear: '{}' refers to memory '{}' that was cleared.",
                        name, region
                    ),
                ));
            }
            if let Some(kind) = read_only_binding_kind(memory_state, name) {
                return Err(sem_err(
                    SEM_INVALID_CONTEXT,
                    format!(
                        "{} '{}' cannot be borrowed with 'edit'; use 'view' or an editable binding.",
                        kind, name
                    ),
                ));
            }
            if name.contains('.') {
                return infer_expression_type(
                    &places::expression(name),
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx,
                );
            }
            scope.get(name).cloned().ok_or_else(|| {
                sem_err(
                    SEM_USE_BEFORE_DEF,
                    format!(
                        "use-before-definition: '{}' is not defined for edit borrow.",
                        name
                    ),
                )
            })
        }
        Expression::ViewBorrow(name) => {
            places::require_binding_place(name, scope, structs, fn_ctx)?;
            require_owned_resource(memory_state, name)?;
            if let Some(region) = cleared_value_memory(memory_state, name) {
                return Err(sem_err(
                    SEM_MEMORY_LIFETIME,
                    format!(
                        "use-after-clear: '{}' refers to memory '{}' that was cleared.",
                        name, region
                    ),
                ));
            }
            if name.contains('.') {
                return infer_expression_type(
                    &places::expression(name),
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx,
                );
            }
            scope.get(name).cloned().ok_or_else(|| {
                sem_err(
                    SEM_USE_BEFORE_DEF,
                    format!(
                        "use-before-definition: '{}' is not defined for view borrow.",
                        name
                    ),
                )
            })
        }
        Expression::Move(name) => {
            require_owned_resource(memory_state, name)?;
            let ty = scope.get(name).cloned().ok_or_else(|| {
                sem_err(
                    SEM_USE_BEFORE_DEF,
                    format!("use-before-definition: '{}' is not defined for move.", name),
                )
            })?;
            if !is_movable_resource(&ty) {
                return Err(sem_err(
                    SEM_INVALID_CONTEXT,
                    format!(
                        "'move {}' requires an owning resource, got {:?}; ordinary values are copied.",
                        name, ty
                    ),
                ));
            }
            Ok(ty)
        }
        Expression::MemberAccess { base, field } => {
            if base == "ErrorReason" {
                return error_details::reason_type(field);
            }
            if let Expression::MemberAccess { field, .. } = expr {
                if base == "Color" && is_color_constant(field) {
                    return Ok(ValueType::Color);
                }
                if base == "ImageFilter" && matches!(field.as_str(), "Nearest" | "Linear") {
                    return Ok(ValueType::ImageFilter);
                }
                if base == "FileMode" && is_file_mode_variant(field) {
                    return Ok(ValueType::FileMode);
                }
                if base == "Key" && is_key_variant(field) {
                    return Ok(ValueType::Key);
                }
                if base == "MouseButton" && is_mouse_button_variant(field) {
                    return Ok(ValueType::MouseButton);
                }
                if memory_state
                    .labels
                    .get(base)
                    .map(|variants| variants.contains(field))
                    .unwrap_or(false)
                {
                    return Ok(ValueType::Label(base.clone()));
                }
                if memory_state
                    .tags
                    .get(base)
                    .map(|variants| variants.contains(field))
                    .unwrap_or(false)
                {
                    return Ok(ValueType::Tag(base.clone()));
                }
            }
            let owner_ty = if base == "my" {
                if let Some(ctx) = fn_ctx {
                    if let Some(self_name) = ctx.self_struct.as_ref() {
                        ValueType::Struct(self_name.clone())
                    } else {
                        return Err(sem_err(
                            SEM_INVALID_CONTEXT,
                            "my is only allowed inside struct methods.".to_string(),
                        ));
                    }
                } else {
                    return Err(sem_err(
                        SEM_INVALID_CONTEXT,
                        "my is only allowed inside struct methods.".to_string(),
                    ));
                }
            } else {
                require_owned_resource(memory_state, base)?;
                if let Some(memory_name) = cleared_value_memory(memory_state, base) {
                    return Err(sem_err(
                        SEM_MEMORY_LIFETIME,
                        format!(
                            "use-after-clear: '{}' refers to memory '{}' that was cleared.",
                            base, memory_name
                        ),
                    ));
                }
                scope.get(base).cloned().ok_or_else(|| {
                    sem_err(
                        SEM_USE_BEFORE_DEF,
                        format!(
                            "use-before-definition: '{}' is not defined in current scope.",
                            base
                        ),
                    )
                })?
            };
            places::field_type(owner_ty, field, base, structs)
        }
        Expression::FieldAccess { base, field } => {
            let owner_ty =
                infer_expression_type(base, scope, memory_state, functions, structs, fn_ctx)?;
            if is_owned_value_type(&owner_ty, structs, &mut Vec::new()) {
                return Err(sem_err(
                    SEM_INVALID_CONTEXT,
                    "field access on a temporary result is read-only and limited to value-only types; bind the result to a named value for owning fields."
                        .to_string(),
                ));
            }
            places::field_type(owner_ty, field, "<temporary>", structs)
        }
        Expression::Index { base, index } => {
            let base_ty =
                infer_expression_type(base, scope, memory_state, functions, structs, fn_ctx)?;
            let idx_ty =
                infer_expression_type(index, scope, memory_state, functions, structs, fn_ctx)?;
            if !is_integer_type(&idx_ty) {
                return Err(sem_err(
                    SEM_TYPE_MISMATCH,
                    format!("index access requires Int index, got {:?}.", idx_ty),
                ));
            }
            match base_ty {
                ValueType::List(elem_ty) => Ok((*elem_ty).clone()),
                ValueType::Text if unicode_sources::enabled() => Ok(ValueType::Symbol),
                ValueType::Text | ValueType::Path => Ok(ValueType::Char),
                other => Err(sem_err(
                    SEM_TYPE_MISMATCH,
                    format!(
                        "index access is supported only for List/Text, got {:?}.",
                        other
                    ),
                )),
            }
        }
        Expression::Call { name, args } => {
            if let Some((receiver, _)) = name.split_once('.')
                && scope.contains_key(receiver)
            {
                require_owned_resource(memory_state, receiver)?;
            }
            if let Some((receiver, method)) = name.rsplit_once('.')
                && matches!(method, "clear" | "reset")
                && places::lookup(receiver, scope, structs) == Some(ValueType::Memory)
            {
                return Err(sem_err(
                    SEM_INVALID_CONTEXT,
                    if method == "clear" {
                        "Memory.clear() was replaced by Memory.reset(); use 'reset()' to reset the region.".into()
                    } else {
                        "Memory.reset() requires a standalone statement with no arguments.".into()
                    },
                ));
            }
            if let Some((receiver, method)) = name.rsplit_once('.')
                && method == "matches"
                && places::lookup(receiver, scope, structs) == Some(ValueType::ErrorInfo)
            {
                if args.len() != 1 {
                    return Err(sem_err(
                        SEM_ARG_COUNT,
                        format!(
                            "error method '{name}' expects 1 argument, got {}.",
                            args.len()
                        ),
                    ));
                }
                let ty = infer_expression_type(
                    &args[0],
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx,
                )?;
                if ty != ValueType::Label("ErrorCode".into()) {
                    return Err(sem_err(
                        SEM_ARG_TYPE,
                        format!("error method '{name}' expects an ErrorCode, got {ty:?}."),
                    ));
                }
                return Ok(ValueType::Bool);
            }
            if let Some((receiver, method)) = name.rsplit_once('.')
                && matches!(method, "key" | "button")
                && (receiver == "my"
                    || receiver.starts_with("my.")
                    || scope.contains_key(places::root(receiver)))
            {
                let receiver_ty = infer_expression_type(
                    &places::expression(receiver),
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx,
                )?;
                let expected = match (&receiver_ty, method) {
                    (ValueType::Input, "key") => Some(ValueType::Key),
                    (ValueType::MouseInput, "button") => Some(ValueType::MouseButton),
                    _ => None,
                };
                if let Some(expected) = expected {
                    if args.len() != 1 {
                        return Err(sem_err(
                            SEM_ARG_COUNT,
                            format!(
                                "visual method '{name}' expects 1 argument, got {}.",
                                args.len()
                            ),
                        ));
                    }
                    let actual = infer_expression_type(
                        &args[0],
                        scope,
                        memory_state,
                        functions,
                        structs,
                        fn_ctx,
                    )?;
                    if actual != expected {
                        return Err(sem_err(
                            SEM_ARG_TYPE,
                            format!("visual method '{name}' expects {expected:?}, got {actual:?}."),
                        ));
                    }
                    return Ok(ValueType::ButtonState);
                }
            }
            if name == "images.load_rgba8" || name == "images.load_png" {
                return Err(sem_err(
                    SEM_INVALID_CONTEXT,
                    format!("{name} requires a typed Image declaration with 'on error'."),
                ));
            }
            if name == "fs.open" {
                validate_file_open_call(args, scope, memory_state, functions, structs, fn_ctx)?;
                return Err(sem_err(
                    SEM_INVALID_CONTEXT,
                    "fs.open is fallible and requires a typed declaration with 'on error'."
                        .to_string(),
                ));
            }
            if name == "window.run" {
                if args.len() != 4 {
                    return Err(sem_err(
                        SEM_ARG_COUNT,
                        "window.run expects title, width, height and drawing function.".into(),
                    ));
                }
                let expected = [ValueType::Text, ValueType::Int, ValueType::Int];
                for (arg, ty) in args[..3].iter().zip(expected) {
                    let actual = infer_expression_type(
                        arg,
                        scope,
                        memory_state,
                        functions,
                        structs,
                        fn_ctx,
                    )?;
                    if actual != ty {
                        return Err(sem_err(
                            SEM_ARG_TYPE,
                            "invalid window.run argument type.".into(),
                        ));
                    }
                }
                let Expression::VariableReference(callback) = &args[3] else {
                    return Err(sem_err(
                        SEM_ARG_TYPE,
                        "window.run requires a named drawing function.".into(),
                    ));
                };
                let valid = functions.get(callback).is_some_and(|function| {
                    !function.is_external
                        && !function.is_danger
                        && function.param_types == [ValueType::Window]
                        && function.param_borrows == [BorrowMode::Move]
                        && function.return_type == Some(ValueType::Int)
                });
                if !valid {
                    return Err(sem_err(
                        SEM_ARG_TYPE,
                        "window.run drawing function must accept move Window and return Int."
                            .into(),
                    ));
                }
                return Ok(ValueType::Int);
            }
            if matches!(name.as_str(), "color" | "color_hex" | "rect" | "canvas")
                || matches!(name.as_str(), "windows.open" | "window.open")
            {
                let (expected, result) = match name.as_str() {
                    "color" => (
                        vec![
                            ValueType::Int,
                            ValueType::Int,
                            ValueType::Int,
                            ValueType::Int,
                        ],
                        ValueType::Color,
                    ),
                    "color_hex" => (vec![ValueType::Text, ValueType::Int], ValueType::Color),
                    "rect" => (
                        vec![
                            ValueType::Float,
                            ValueType::Float,
                            ValueType::Float,
                            ValueType::Float,
                        ],
                        ValueType::Rect,
                    ),
                    "canvas" => (vec![ValueType::Int, ValueType::Int], ValueType::Canvas),
                    _ => (
                        vec![ValueType::Text, ValueType::Int, ValueType::Int],
                        ValueType::Window,
                    ),
                };
                if args.len() != expected.len() {
                    return Err(sem_err(
                        SEM_ARG_COUNT,
                        format!(
                            "visual builtin '{}' expects {} arguments, got {}.",
                            name,
                            expected.len(),
                            args.len()
                        ),
                    ));
                }
                for (index, (arg, expected_ty)) in args.iter().zip(expected).enumerate() {
                    let actual = infer_expression_type(
                        arg,
                        scope,
                        memory_state,
                        functions,
                        structs,
                        fn_ctx,
                    )?;
                    if !can_assign_expression(&expected_ty, &actual, arg) {
                        return Err(sem_err(
                            SEM_ARG_TYPE,
                            format!(
                                "visual builtin '{}' argument {} expects {:?}, got {:?}.",
                                name,
                                index + 1,
                                expected_ty,
                                actual
                            ),
                        ));
                    }
                }
                return Ok(result);
            }
            if name == "interrupts.periodic" {
                if args.len() != 1 {
                    return Err(sem_err(
                        SEM_ARG_COUNT,
                        format!(
                            "interrupts.periodic expects one Duration argument, got {}.",
                            args.len()
                        ),
                    ));
                }
                let duration_ty = infer_expression_type(
                    &args[0],
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx,
                )?;
                if duration_ty != ValueType::Duration {
                    return Err(sem_err(
                        SEM_ARG_TYPE,
                        format!(
                            "interrupts.periodic expects Duration, got {:?}.",
                            duration_ty
                        ),
                    ));
                }
                return Ok(ValueType::Interrupt);
            }
            if name == "interrupts.gpio" {
                if args.len() != 3 {
                    return Err(sem_err(
                        SEM_ARG_COUNT,
                        format!(
                            "interrupts.gpio expects pin, InterruptEdge, and GpioPull arguments, got {}.",
                            args.len()
                        ),
                    ));
                }
                let pin_ty = infer_expression_type(
                    &args[0],
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx,
                )?;
                if pin_ty != ValueType::Int {
                    return Err(sem_err(
                        SEM_ARG_TYPE,
                        format!("interrupts.gpio pin expects Int, got {:?}.", pin_ty),
                    ));
                }
                if !is_interrupt_edge_expression(&args[1]) {
                    return Err(sem_err(
                        SEM_ARG_TYPE,
                        "interrupts.gpio edge expects InterruptEdge.Rising, Falling, Change, Low, or High."
                            .to_string(),
                    ));
                }
                if !is_gpio_pull_expression(&args[2]) {
                    return Err(sem_err(
                        SEM_ARG_TYPE,
                        "interrupts.gpio pull expects GpioPull.None, Up, or Down.".to_string(),
                    ));
                }
                return Ok(ValueType::Interrupt);
            }
            if name == "channel" {
                if args.len() != 1 {
                    return Err(sem_err(
                        SEM_CHANNEL_RULE,
                        format!(
                            "channel(N) expects one capacity argument, got {}.",
                            args.len()
                        ),
                    ));
                }
                let capacity_ty = infer_expression_type(
                    &args[0],
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx,
                )?;
                if !is_integer_type(&capacity_ty) {
                    return Err(sem_err(
                        SEM_CHANNEL_RULE,
                        format!("channel(N) expects Int capacity, got {:?}.", capacity_ty),
                    ));
                }
                return Ok(ValueType::Channel(Box::new(ValueType::Unknown)));
            }
            if let Some((base, method)) = name.split_once('.') {
                if let Some(receiver_ty) = scope.get(base) {
                    if *receiver_ty == ValueType::File {
                        require_open_resource(memory_state, base, method)?;
                        let _ = validate_file_method_call(
                            base,
                            method,
                            args,
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        return Err(sem_err(
                            SEM_INVALID_CONTEXT,
                            format!(
                                "File method '{}.{}' is fallible and requires 'on error'.",
                                base, method
                            ),
                        ));
                    }
                    if memory_state.views.contains(base)
                        && (matches!(receiver_ty, ValueType::Canvas)
                            && !matches!(method, "checksum" | "measure_text")
                            || matches!(receiver_ty, ValueType::Window))
                    {
                        return Err(sem_err(
                            SEM_INVALID_CONTEXT,
                            format!(
                                "view parameter '{}' cannot call mutating method '{}'.",
                                base, method
                            ),
                        ));
                    }
                    if matches!(receiver_ty, ValueType::Window)
                        && matches!(method, "present" | "show" | "close")
                    {
                        if method == "close" && !memory_state.resource_lifecycles.contains_key(base)
                        {
                            return Err(sem_err(
                                SEM_INVALID_CONTEXT,
                                format!(
                                    "only owning Window binding may close '{}'; borrowed window parameters cannot close their owner.",
                                    base
                                ),
                            ));
                        }
                        require_open_resource(memory_state, base, method)?;
                    }
                    let expected = match (receiver_ty, method) {
                        (ValueType::Canvas, "clear") => {
                            Some((vec![ValueType::Color], ValueType::Int))
                        }
                        (ValueType::Canvas, "pixel") => {
                            Some((vec![ValueType::Vec2, ValueType::Color], ValueType::Int))
                        }
                        (ValueType::Canvas, "line") => Some((
                            vec![ValueType::Vec2, ValueType::Vec2, ValueType::Color],
                            ValueType::Int,
                        )),
                        (ValueType::Canvas, "rect" | "fill_rect") => {
                            Some((vec![ValueType::Rect, ValueType::Color], ValueType::Int))
                        }
                        (ValueType::Canvas, "circle" | "fill_circle") => Some((
                            vec![ValueType::Vec2, ValueType::Float, ValueType::Color],
                            ValueType::Int,
                        )),
                        (ValueType::Canvas, "checksum") => Some((vec![], ValueType::Int)),
                        (ValueType::Canvas, "draw_image") => {
                            if !matches!(args.len(), 2..=6) {
                                return Err(sem_err(
                                    SEM_ARG_COUNT,
                                    "Canvas.draw_image expects 2 to 6 arguments.".to_string(),
                                ));
                            }
                            let Some(Expression::ViewBorrow(image)) = args.first() else {
                                return Err(sem_err(
                                    SEM_ARG_TYPE,
                                    "Canvas.draw_image requires explicit 'view <Image>' borrow."
                                        .to_string(),
                                ));
                            };
                            if args[1..].iter().any(|arg| {
                                expression_moves_owner(arg, image)
                                    || expression_moves_owner(arg, base)
                            }) {
                                return Err(sem_err(SEM_INVALID_CONTEXT,
                                    "Canvas.draw_image cannot move its Image or Canvas in another argument.".to_string()));
                            }
                            let mut types = vec![ValueType::Image, ValueType::Rect];
                            if args.len() == 6 {
                                types.push(ValueType::Rect);
                            }
                            if args.len() >= 4 {
                                types.extend([ValueType::Angle, ValueType::Vec2]);
                            }
                            if matches!(args.len(), 3 | 5 | 6) {
                                types.push(ValueType::ImageFilter);
                            }
                            Some((types, ValueType::Int))
                        }
                        (ValueType::Canvas, "text") => {
                            let mut parameters =
                                vec![ValueType::Vec2, ValueType::Text, ValueType::Color];
                            if args.len() == 4 {
                                parameters.push(ValueType::Int);
                            }
                            Some((parameters, ValueType::Int))
                        }
                        (ValueType::Canvas, "measure_text") => {
                            let mut parameters = vec![ValueType::Text];
                            if args.len() == 2 {
                                parameters.push(ValueType::Int);
                            }
                            Some((parameters, ValueType::Vec2))
                        }
                        (ValueType::Window, "present" | "show") => {
                            if !matches!(args.as_slice(), [Expression::EditBorrow(_)]) {
                                return Err(sem_err(
                                    SEM_ARG_TYPE,
                                    format!(
                                        "Window.{method} requires explicit 'edit <Canvas>' borrow."
                                    ),
                                ));
                            }
                            Some((vec![ValueType::Canvas], ValueType::Int))
                        }
                        (ValueType::Window, "get_framebuffer") => Some((vec![], ValueType::Canvas)),
                        (ValueType::Window, "presented_frames") => Some((vec![], ValueType::I64)),
                        (ValueType::Window, "publish") => {
                            if !matches!(args.as_slice(), [Expression::Move(_)]) {
                                return Err(sem_err(
                                    SEM_ARG_TYPE,
                                    "Window.publish requires explicit 'move <Canvas>'.".into(),
                                ));
                            }
                            Some((vec![ValueType::Canvas], ValueType::Int))
                        }
                        (ValueType::Window, "is_open") => Some((vec![], ValueType::Bool)),
                        (ValueType::Window, "close") => Some((vec![], ValueType::Int)),
                        (ValueType::Input, "key") => {
                            Some((vec![ValueType::Key], ValueType::ButtonState))
                        }
                        (ValueType::MouseInput, "button") => {
                            Some((vec![ValueType::MouseButton], ValueType::ButtonState))
                        }
                        _ => None,
                    };
                    if let Some((expected, result)) = expected {
                        if args.len() != expected.len() {
                            return Err(sem_err(
                                SEM_ARG_COUNT,
                                format!(
                                    "visual method '{}.{}' expects {} arguments, got {}.",
                                    base,
                                    method,
                                    expected.len(),
                                    args.len()
                                ),
                            ));
                        }
                        for (index, (arg, expected_ty)) in args.iter().zip(expected).enumerate() {
                            let actual = infer_expression_type(
                                arg,
                                scope,
                                memory_state,
                                functions,
                                structs,
                                fn_ctx,
                            )?;
                            if !can_assign_expression(&expected_ty, &actual, arg) {
                                return Err(sem_err(
                                    SEM_ARG_TYPE,
                                    format!(
                                        "visual method '{}.{}' argument {} expects {:?}, got {:?}.",
                                        base,
                                        method,
                                        index + 1,
                                        expected_ty,
                                        actual
                                    ),
                                ));
                            }
                        }
                        return Ok(result);
                    }
                    if matches!(
                        receiver_ty,
                        ValueType::Canvas
                            | ValueType::Window
                            | ValueType::Input
                            | ValueType::MouseInput
                    ) {
                        return Err(sem_err(
                            SEM_UNKNOWN_FUNCTION,
                            format!("unknown visual method '{}.{}'.", base, method),
                        ));
                    }
                }
                if matches!(
                    method,
                    "send" | "receive" | "send_for" | "receive_for" | "try_send" | "close"
                ) && !memory_state.channels.contains_key(base)
                {
                    let receiver_ty = scope.get(base).cloned().unwrap_or(ValueType::Unknown);
                    if !matches!(receiver_ty, ValueType::Unknown) {
                        return Err(sem_err(
                            SEM_CHANNEL_RULE,
                            format!(
                                "channel operation '{}.{}' expects Channel receiver, got {:?}.",
                                base, method, receiver_ty
                            ),
                        ));
                    }
                }
                if let Some(channel_elem_ty) = memory_state.channels.get(base).cloned() {
                    if matches!(
                        method,
                        "send" | "receive" | "send_for" | "receive_for" | "close"
                    ) {
                        if method == "close" && !memory_state.channel_owners.contains(base) {
                            return Err(sem_err(
                                SEM_CHANNEL_RULE,
                                format!(
                                    "only owning Channel binding may close '{}'; borrowed channel parameters cannot close their owner.",
                                    base
                                ),
                            ));
                        }
                        require_open_resource(memory_state, base, method)?;
                    }
                    return match method {
                        "send" | "send_for" | "try_send" => {
                            let expected_args = if method == "send_for" { 2 } else { 1 };
                            if args.len() != expected_args {
                                return Err(sem_err(
                                    SEM_CHANNEL_RULE,
                                    format!(
                                        "{} expects {} argument(s), got {}.",
                                        method,
                                        expected_args,
                                        args.len()
                                    ),
                                ));
                            }
                            let actual_ty = infer_expression_type(
                                &args[0],
                                scope,
                                memory_state,
                                functions,
                                structs,
                                fn_ctx,
                            )?;
                            if !can_assign_expression(&channel_elem_ty, &actual_ty, &args[0]) {
                                return Err(sem_err(
                                    SEM_CHANNEL_RULE,
                                    format!(
                                        "channel send type mismatch: expected {:?}, got {:?}.",
                                        channel_elem_ty, actual_ty
                                    ),
                                ));
                            }
                            if let Some(source_memory) = infer_expression_memory_provenance(
                                &args[0],
                                &actual_ty,
                                scope,
                                memory_state,
                                functions,
                                structs,
                                fn_ctx,
                            )?
                            .iter()
                            .filter(|name| !memory_is_external(memory_state, name))
                            .min()
                            {
                                return Err(sem_err(
                                    SEM_CHANNEL_RULE,
                                    format!(
                                        "channel messages must be value-safe: cannot send region-owned value from local Memory '{}'.",
                                        source_memory
                                    ),
                                ));
                            }
                            if method == "send_for" {
                                let timeout_ty = infer_expression_type(
                                    &args[1],
                                    scope,
                                    memory_state,
                                    functions,
                                    structs,
                                    fn_ctx,
                                )?;
                                if timeout_ty != ValueType::Duration {
                                    return Err(sem_err(
                                        SEM_CHANNEL_RULE,
                                        format!(
                                            "Channel.send_for expects Duration, got {:?}.",
                                            timeout_ty
                                        ),
                                    ));
                                }
                                return Err(sem_err(
                                    SEM_INVALID_CONTEXT,
                                    "Channel.send_for requires an 'on error' handler.".to_string(),
                                ));
                            }
                            if method == "try_send" {
                                Ok(ValueType::Bool)
                            } else {
                                Ok(ValueType::Int)
                            }
                        }
                        "receive" | "receive_for" => {
                            let expected_args = usize::from(method == "receive_for");
                            if args.len() != expected_args {
                                return Err(sem_err(
                                    SEM_CHANNEL_RULE,
                                    format!(
                                        "{} expects {} argument(s), got {}.",
                                        method,
                                        expected_args,
                                        args.len()
                                    ),
                                ));
                            }
                            if method == "receive_for" {
                                let timeout_ty = infer_expression_type(
                                    &args[0],
                                    scope,
                                    memory_state,
                                    functions,
                                    structs,
                                    fn_ctx,
                                )?;
                                if timeout_ty != ValueType::Duration {
                                    return Err(sem_err(
                                        SEM_CHANNEL_RULE,
                                        format!(
                                            "Channel.receive_for expects Duration, got {:?}.",
                                            timeout_ty
                                        ),
                                    ));
                                }
                                return Err(sem_err(
                                    SEM_INVALID_CONTEXT,
                                    "Channel.receive_for requires an 'on error' handler."
                                        .to_string(),
                                ));
                            }
                            Ok(channel_elem_ty)
                        }
                        "close" => {
                            if !args.is_empty() {
                                return Err(sem_err(
                                    SEM_CHANNEL_RULE,
                                    format!("close expects no arguments, got {}.", args.len()),
                                ));
                            }
                            Ok(ValueType::Int)
                        }
                        _ => Err(sem_err(
                            SEM_CHANNEL_RULE,
                            format!("unsupported Channel operation '{}.{}'.", base, method),
                        )),
                    };
                }
            }
            if let Some(builtin) = builtin_from_name(name) {
                if unicode_sources::result(builtin).is_some() {
                    unicode_sources::validate(
                        builtin,
                        args,
                        scope,
                        memory_state,
                        functions,
                        structs,
                        fn_ctx,
                    )?;
                    return Err(sem_err(
                        SEM_INVALID_CONTEXT,
                        format!(
                            "builtin '{name}' requires an 'on error' handler in Unicode Text mode."
                        ),
                    ));
                }
                if !builtin_accepts_arity(builtin, args.len()) {
                    return Err(sem_err(
                        SEM_BUILTIN_ARG,
                        format!(
                            "builtin '{}' expects {}, got {}.",
                            name,
                            builtin_arity_description(builtin),
                            args.len()
                        ),
                    ));
                }
                return match builtin {
                    Builtin::Range => Err(sem_err(
                        SEM_INVALID_CONTEXT,
                        "builtin 'range' is only available as a direct for/iterate loop source; it does not create a List.".into(),
                    )),
                    Builtin::ToText if unicode_sources::enabled() => {
                        let ty = infer_expression_type(
                            &args[0], scope, memory_state, functions, structs, fn_ctx,
                        )?;
                        if is_numeric_type(&ty)
                            || matches!(ty, ValueType::Bool | ValueType::Symbol | ValueType::Text
                                | ValueType::Angle | ValueType::Duration | ValueType::ByteSize
                                | ValueType::Vec2 | ValueType::Vec3 | ValueType::Vec4)
                        {
                            Ok(ValueType::Text)
                        } else {
                            Err(sem_err(SEM_TYPE_MISMATCH, format!("builtin 'to_text' expects a numeric, Bool, Symbol, Text, Angle, Duration, ByteSize or vector value, got {:?}.", ty)))
                        }
                    }
                    Builtin::Join | Builtin::Replace | Builtin::TextBytes | Builtin::SymbolText | Builtin::SymbolCode
                        if unicode_sources::enabled() =>
                    {
                        unicode_sources::validate(
                            builtin, args, scope, memory_state, functions, structs, fn_ctx,
                        )
                    }
                    Builtin::Split
                    | Builtin::Join
                    | Builtin::Replace
                    | Builtin::TextBytes
                    | Builtin::TextFromUtf8
                    | Builtin::SymbolText
                    | Builtin::SymbolCode
                    | Builtin::SymbolFromText
                    | Builtin::SymbolFromCode
                    | Builtin::ToText => Err(sem_err(
                        SEM_INVALID_CONTEXT,
                        format!(
                            "builtin '{name}' requires the Unicode Text backend{}.",
                            if matches!(builtin, Builtin::Split | Builtin::TextFromUtf8 | Builtin::SymbolFromText | Builtin::SymbolFromCode) {
                                " and an 'on error' handler"
                            } else {
                                ""
                            }
                        ),
                    )),
                    Builtin::Len | Builtin::ByteLen => {
                        let arg_ty = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        match arg_ty {
                            ValueType::Text | ValueType::Path => Ok(ValueType::Int),
                            ValueType::List(_) if builtin == Builtin::Len => Ok(ValueType::Int),
                            _ => Err(sem_err(
                                SEM_TYPE_MISMATCH,
                                format!(
                                    "builtin '{name}' expects {}, got {:?}.",
                                    if builtin == Builtin::Len {
                                        "List or Text/Path"
                                    } else {
                                        "Text or Path"
                                    },
                                    arg_ty
                                ),
                            )),
                        }
                    }
                    Builtin::Contains => {
                        let hay_ty = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        let needle_ty = infer_expression_type(
                            &args[1],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        if !is_text_operation_operand(&hay_ty)
                            || !is_text_operation_operand(&needle_ty)
                        {
                            return Err(sem_err(
                                SEM_TYPE_MISMATCH,
                                format!(
                                    "builtin 'contains' expects (Text, Text), got ({:?}, {:?}).",
                                    hay_ty, needle_ty
                                ),
                            ));
                        }
                        Ok(ValueType::Bool)
                    }
                    Builtin::Find => {
                        let hay_ty = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        let needle_ty = infer_expression_type(
                            &args[1],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        if !is_text_operation_operand(&hay_ty)
                            || !is_text_operation_operand(&needle_ty)
                        {
                            return Err(sem_err(
                                SEM_TYPE_MISMATCH,
                                format!(
                                    "builtin 'find' expects (Text, Text), got ({:?}, {:?}).",
                                    hay_ty, needle_ty
                                ),
                            ));
                        }
                        Ok(ValueType::Int)
                    }
                    Builtin::Slice => {
                        let text_ty = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        let start_ty = infer_expression_type(
                            &args[1],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        let end_ty = infer_expression_type(
                            &args[2],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        if !is_text_operation_operand(&text_ty)
                            || !is_integer_type(&start_ty)
                            || !is_integer_type(&end_ty)
                        {
                            return Err(sem_err(
                                SEM_TYPE_MISMATCH,
                                format!(
                                    "builtin 'slice' expects (Text, Int, Int), got ({:?}, {:?}, {:?}).",
                                    text_ty, start_ty, end_ty
                                ),
                            ));
                        }
                        Ok(ValueType::Text)
                    }
                    Builtin::Concat => {
                        let a = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        let b = infer_expression_type(
                            &args[1],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        if !is_text_operation_operand(&a) || !is_text_operation_operand(&b) {
                            return Err(sem_err(
                                SEM_TYPE_MISMATCH,
                                format!(
                                    "builtin 'concat' expects (Text, Text), got ({:?}, {:?}).",
                                    a, b
                                ),
                            ));
                        }
                        Ok(ValueType::Text)
                    }
                    Builtin::FsList => {
                        let path_ty = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        if !is_legacy_byte_string(&path_ty) {
                            return Err(sem_err(
                                SEM_TYPE_MISMATCH,
                                format!("builtin 'fs.list' expects (Text), got ({:?}).", path_ty),
                            ));
                        }
                        Ok(ValueType::List(Box::new(ValueType::Text)))
                    }
                    Builtin::FsIsDir => {
                        let path_ty = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        if !is_legacy_byte_string(&path_ty) {
                            return Err(sem_err(
                                SEM_TYPE_MISMATCH,
                                format!("builtin 'fs.is_dir' expects (Text), got ({:?}).", path_ty),
                            ));
                        }
                        Ok(ValueType::Bool)
                    }
                    Builtin::FsJoin => {
                        let a = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        let b = infer_expression_type(
                            &args[1],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        if !is_legacy_byte_string(&a) || !is_legacy_byte_string(&b) {
                            return Err(sem_err(
                                SEM_TYPE_MISMATCH,
                                format!(
                                    "builtin 'fs.join' expects (Text, Text), got ({:?}, {:?}).",
                                    a, b
                                ),
                            ));
                        }
                        Ok(if unicode_sources::enabled() {
                            ValueType::Path
                        } else {
                            ValueType::Text
                        })
                    }
                    Builtin::Args => Ok(ValueType::List(Box::new(ValueType::Text))),
                    Builtin::Output => {
                        for (index, arg) in args.iter().enumerate() {
                            let ty = infer_expression_type(
                                arg,
                                scope,
                                memory_state,
                                functions,
                                structs,
                                fn_ctx,
                            )?;
                            if !(is_numeric_type(&ty)
                                || matches!(
                                    ty,
                                    ValueType::Bool
                                        | ValueType::Char
                                        | ValueType::Symbol
                                        | ValueType::Text
                                        | ValueType::Path
                                )
                                || (unicode_sources::enabled()
                                    && (matches!(ty, ValueType::Angle | ValueType::Duration | ValueType::ByteSize
                                        | ValueType::Vec2 | ValueType::Vec3 | ValueType::Vec4)
                                        || ty == ValueType::ErrorInfo
                                        || display::printable_list(&ty))))
                            {
                                return Err(sem_err(
                                    SEM_TYPE_MISMATCH,
                                    format!(
                                        "builtin 'output' argument {} has unsupported type {:?}.",
                                        index + 1,
                                        ty
                                    ),
                                ));
                            }
                        }
                        Ok(ValueType::Int)
                    }
                    Builtin::Input => {
                        let ty = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        if !is_legacy_byte_string(&ty) {
                            return Err(sem_err(
                                SEM_TYPE_MISMATCH,
                                format!("builtin 'input' expects (Text), got ({:?}).", ty),
                            ));
                        }
                        Ok(ValueType::Text)
                    }
                    Builtin::Read => {
                        let ty = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        if !is_legacy_byte_string(&ty) {
                            return Err(sem_err(
                                SEM_TYPE_MISMATCH,
                                format!("builtin 'read' expects (Text), got ({:?}).", ty),
                            ));
                        }
                        Ok(ValueType::Text)
                    }
                    Builtin::Write => {
                        let p = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        let d = infer_expression_type(
                            &args[1],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        if !is_legacy_byte_string(&p)
                            || !is_legacy_byte_string(&d)
                            || (unicode_sources::enabled() && d != ValueType::Text)
                        {
                            return Err(sem_err(
                                SEM_TYPE_MISMATCH,
                                format!(
                                    "builtin 'write' expects (Text, Text), got ({:?}, {:?}).",
                                    p, d
                                ),
                            ));
                        }
                        Ok(ValueType::Int)
                    }
                    Builtin::Now => Ok(ValueType::Time),
                    Builtin::Elapsed => {
                        let ty = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        if ty != ValueType::Time {
                            return Err(sem_err(
                                SEM_TYPE_MISMATCH,
                                format!("builtin 'elapsed' expects (Time), got ({:?}).", ty),
                            ));
                        }
                        Ok(ValueType::Duration)
                    }
                    Builtin::Sleep | Builtin::Delay => {
                        let ty = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        if ty != ValueType::Duration {
                            return Err(sem_err(
                                SEM_TYPE_MISMATCH,
                                format!("builtin '{}' expects (Duration), got ({:?}).", name, ty),
                            ));
                        }
                        Ok(ValueType::Int)
                    }
                    Builtin::AsNanoseconds => {
                        let ty = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        if ty != ValueType::Duration {
                            return Err(sem_err(
                                SEM_TYPE_MISMATCH,
                                format!("builtin '{}' expects Duration, got {:?}.", name, ty),
                            ));
                        }
                        Ok(ValueType::I64)
                    }
                    Builtin::AsBytes => {
                        let ty = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        if ty != ValueType::ByteSize {
                            return Err(sem_err(
                                SEM_TYPE_MISMATCH,
                                format!("builtin '{}' expects ByteSize, got {:?}.", name, ty),
                            ));
                        }
                        Ok(ValueType::I64)
                    }
                    Builtin::AsI8
                    | Builtin::AsI16
                    | Builtin::AsI32
                    | Builtin::AsI64
                    | Builtin::AsU8
                    | Builtin::AsU16
                    | Builtin::AsU32
                    | Builtin::AsU64
                    | Builtin::AsInt
                    | Builtin::AsF32 | Builtin::DurationFromSeconds => Err(sem_err(
                        SEM_INVALID_CONTEXT,
                        format!(
                            "checked numeric conversion '{}' requires assignment with 'on error'.",
                            name
                        ),
                    )),
                    Builtin::AsF64 => {
                        let ty = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        ensure_numeric_args(name, std::slice::from_ref(&ty))?;
                        Ok(ValueType::F64)
                    }
                    Builtin::WrappingAdd | Builtin::WrappingSub | Builtin::WrappingMul => {
                        let left = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        let right = infer_expression_type(
                            &args[1],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        bit_binary_result_type(name, args, left, right)
                    }
                    Builtin::WrappingNeg => {
                        let ty = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        if !is_fixed_integer_type(&ty) {
                            return Err(sem_err(
                                SEM_TYPE_MISMATCH,
                                format!(
                                    "builtin '{}' expects a fixed-width integer, got {:?}.",
                                    name, ty
                                ),
                            ));
                        }
                        Ok(ty)
                    }
                    Builtin::BitAnd | Builtin::BitOr | Builtin::BitXor => {
                        let left = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        let right = infer_expression_type(
                            &args[1],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        bit_binary_result_type(name, args, left, right)
                    }
                    Builtin::BitNot => {
                        let ty = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        if !is_fixed_integer_type(&ty) {
                            return Err(sem_err(
                                SEM_TYPE_MISMATCH,
                                format!(
                                    "builtin '{}' expects a fixed-width integer, got {:?}.",
                                    name, ty
                                ),
                            ));
                        }
                        Ok(ty)
                    }
                    Builtin::BitShiftLeft
                    | Builtin::BitShiftRight
                    | Builtin::BitIsSet
                    | Builtin::BitSet
                    | Builtin::BitClear
                    | Builtin::BitToggle => {
                        let value_ty = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        let index_ty = infer_expression_type(
                            &args[1],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        if !is_fixed_integer_type(&value_ty) || !is_integer_type(&index_ty) {
                            return Err(sem_err(
                                SEM_TYPE_MISMATCH,
                                format!(
                                    "builtin '{}' expects (fixed-width integer, integer), got ({:?}, {:?}).",
                                    name, value_ty, index_ty
                                ),
                            ));
                        }
                        validate_bit_index(name, &value_ty, &args[1])?;
                        if builtin == Builtin::BitIsSet {
                            Ok(ValueType::Bool)
                        } else {
                            Ok(value_ty)
                        }
                    }
                    Builtin::BitWrite => {
                        let value_ty = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        let index_ty = infer_expression_type(
                            &args[1],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        let enabled_ty = infer_expression_type(
                            &args[2],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        if !is_fixed_integer_type(&value_ty)
                            || !is_integer_type(&index_ty)
                            || enabled_ty != ValueType::Bool
                        {
                            return Err(sem_err(
                                SEM_TYPE_MISMATCH,
                                format!(
                                    "builtin '{}' expects (fixed-width integer, integer, Bool), got ({:?}, {:?}, {:?}).",
                                    name, value_ty, index_ty, enabled_ty
                                ),
                            ));
                        }
                        validate_bit_index(name, &value_ty, &args[1])?;
                        Ok(value_ty)
                    }
                    Builtin::Abs => {
                        let ty = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        ensure_numeric_args(name, std::slice::from_ref(&ty))?;
                        Ok(numeric_result_type(&[ty], true))
                    }
                    Builtin::Min | Builtin::Max => {
                        let a = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        let b = infer_expression_type(
                            &args[1],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        ensure_numeric_args(name, &[a.clone(), b.clone()])?;
                        Ok(numeric_result_type(&[a, b], true))
                    }
                    Builtin::Clamp => {
                        let x = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        let lo = infer_expression_type(
                            &args[1],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        let hi = infer_expression_type(
                            &args[2],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        ensure_numeric_args(name, &[x.clone(), lo.clone(), hi.clone()])?;
                        Ok(numeric_result_type(&[x, lo, hi], true))
                    }
                    Builtin::Sign => {
                        let ty = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        ensure_numeric_args(name, std::slice::from_ref(&ty))?;
                        Ok(numeric_result_type(&[ty], true))
                    }
                    Builtin::Floor
                    | Builtin::Ceil
                    | Builtin::Round
                    | Builtin::Trunc
                    | Builtin::Fract
                    | Builtin::Sqrt => {
                        let ty = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        if !is_numeric_type(&ty) {
                            return Err(sem_err(
                                SEM_TYPE_MISMATCH,
                                format!(
                                    "builtin '{}' expects numeric argument, got {:?}.",
                                    name, ty
                                ),
                            ));
                        }
                        Ok(numeric_result_type(&[ty], false))
                    }
                    Builtin::Lerp | Builtin::InverseLerp | Builtin::Smoothstep
                    | Builtin::Rotate | Builtin::AngleDelta | Builtin::LerpAngle => {
                        let arg_tys = args
                            .iter()
                            .map(|arg| {
                                infer_expression_type(
                                    arg,
                                    scope,
                                    memory_state,
                                    functions,
                                    structs,
                                    fn_ctx,
                                )
                            })
                            .collect::<Result<Vec<_>, _>>()?;
                        if matches!(builtin, Builtin::Rotate | Builtin::AngleDelta | Builtin::LerpAngle)
                            || (builtin == Builtin::Lerp && matches!(arg_tys[0], ValueType::Vec2 | ValueType::Vec3 | ValueType::Vec4))
                        {
                            return applied_math::result(name, builtin, &arg_tys);
                        }
                        ensure_numeric_args(name, &arg_tys)?;
                        Ok(numeric_result_type(&arg_tys, false))
                    }
                    Builtin::Remap => {
                        let arg_tys = args
                            .iter()
                            .map(|arg| {
                                infer_expression_type(
                                    arg,
                                    scope,
                                    memory_state,
                                    functions,
                                    structs,
                                    fn_ctx,
                                )
                            })
                            .collect::<Result<Vec<_>, _>>()?;
                        ensure_numeric_args(name, &arg_tys)?;
                        Ok(numeric_result_type(&arg_tys, false))
                    }
                    Builtin::Sin | Builtin::Cos | Builtin::Tan => {
                        let ty = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        if ty != ValueType::Angle {
                            return Err(sem_err(
                                SEM_TYPE_MISMATCH,
                                format!("builtin '{}' expects Angle, got {:?}.", name, ty),
                            ));
                        }
                        Ok(ValueType::Float)
                    }
                    Builtin::Asin | Builtin::Acos | Builtin::Atan => {
                        let ty = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        ensure_numeric_args(name, std::slice::from_ref(&ty))?;
                        Ok(ValueType::Angle)
                    }
                    Builtin::NormalizeAngle => {
                        let ty = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        if ty != ValueType::Angle {
                            return Err(sem_err(
                                SEM_TYPE_MISMATCH,
                                format!("builtin '{}' expects Angle, got {:?}.", name, ty),
                            ));
                        }
                        Ok(ValueType::Angle)
                    }
                    Builtin::DegToRad => {
                        let ty = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        if !is_numeric_type(&ty) {
                            return Err(sem_err(
                                SEM_TYPE_MISMATCH,
                                format!(
                                    "builtin '{}' expects numeric degrees, got {:?}.",
                                    name, ty
                                ),
                            ));
                        }
                        Ok(ValueType::Angle)
                    }
                    Builtin::RadToDeg | Builtin::AsRadians | Builtin::AsDegrees => {
                        let ty = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        if ty != ValueType::Angle {
                            return Err(sem_err(
                                SEM_TYPE_MISMATCH,
                                format!("builtin '{}' expects Angle, got {:?}.", name, ty),
                            ));
                        }
                        Ok(ValueType::Float)
                    }
                    Builtin::Atan2 => {
                        let a = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        let b = infer_expression_type(
                            &args[1],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        if !is_numeric_type(&a) || !is_numeric_type(&b) {
                            return Err(sem_err(
                                SEM_TYPE_MISMATCH,
                                format!(
                                    "builtin '{}' expects numeric arguments, got ({:?}, {:?}).",
                                    name, a, b
                                ),
                            ));
                        }
                        Ok(ValueType::Angle)
                    }
                    Builtin::Root => {
                        let a = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        let b = infer_expression_type(
                            &args[1],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        if !is_numeric_type(&a) || !is_numeric_type(&b) {
                            return Err(sem_err(
                                SEM_TYPE_MISMATCH,
                                format!(
                                    "builtin '{}' expects numeric arguments, got ({:?}, {:?}).",
                                    name, a, b
                                ),
                            ));
                        }
                        Ok(numeric_result_type(&[a, b], false))
                    }
                    Builtin::IsNan | Builtin::IsFinite | Builtin::IsInfinite => {
                        let ty = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        if ty != ValueType::Angle && !is_numeric_type(&ty) {
                            return Err(sem_err(
                                SEM_TYPE_MISMATCH,
                                format!(
                                    "builtin '{}' expects numeric or Angle argument, got {:?}.",
                                    name, ty
                                ),
                            ));
                        }
                        Ok(ValueType::Bool)
                    }
                    Builtin::Dot | Builtin::Distance | Builtin::DistanceSq => {
                        let a = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        let b = infer_expression_type(
                            &args[1],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        if vector_dimension(&a).is_none() || a != b {
                            return Err(sem_err(
                                SEM_TYPE_MISMATCH,
                                format!(
                                    "builtin '{}' expects two vectors of the same dimension, got ({:?}, {:?}).",
                                    name, a, b
                                ),
                            ));
                        }
                        Ok(ValueType::Float)
                    }
                    Builtin::Length | Builtin::LengthSq => {
                        let ty = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        if vector_dimension(&ty).is_none() {
                            return Err(sem_err(
                                SEM_TYPE_MISMATCH,
                                format!(
                                    "builtin '{}' expects Vec2, Vec3, or Vec4, got {:?}.",
                                    name, ty
                                ),
                            ));
                        }
                        Ok(ValueType::Float)
                    }
                    Builtin::Normalize => {
                        let ty = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        if vector_dimension(&ty).is_none() {
                            return Err(sem_err(
                                SEM_TYPE_MISMATCH,
                                format!(
                                    "builtin 'normalize' expects Vec2, Vec3, or Vec4, got {:?}.",
                                    ty
                                ),
                            ));
                        }
                        Ok(ty)
                    }
                    Builtin::Cross => {
                        let a = infer_expression_type(
                            &args[0],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        let b = infer_expression_type(
                            &args[1],
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        if a != ValueType::Vec3 || b != ValueType::Vec3 {
                            return Err(sem_err(
                                SEM_TYPE_MISMATCH,
                                format!(
                                    "builtin 'cross' expects (Vec3, Vec3), got ({:?}, {:?}).",
                                    a, b
                                ),
                            ));
                        }
                        Ok(ValueType::Vec3)
                    }
                    Builtin::FsOpen => {
                        validate_file_open_call(
                            args,
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        Err(sem_err(
                            SEM_INVALID_CONTEXT,
                            "fs.open requires a typed File declaration with an 'on error' handler."
                                .to_string(),
                        ))
                    }
                    Builtin::FsWorkingDirectory | Builtin::FsExecutableDirectory => {
                        Err(sem_err(
                            SEM_INVALID_CONTEXT,
                            format!(
                                "builtin '{name}' requires the Unicode backend and an 'on error' handler."
                            ),
                        ))
                    }
                    Builtin::Color | Builtin::ColorHex => Ok(ValueType::Color),
                    Builtin::Rect => Ok(ValueType::Rect),
                    Builtin::Canvas => Ok(ValueType::Canvas),
                    Builtin::ImageLoadRgba8 => Err(sem_err(SEM_INVALID_CONTEXT,
                        "images.load_rgba8 requires a typed Image declaration with 'on error'.".to_string())),
                    Builtin::ImageLoadPng => Err(sem_err(SEM_INVALID_CONTEXT,
                        "images.load_png requires a typed Image declaration with 'on error'.".to_string())),
                };
            }
            if let Some((base, method)) = name.rsplit_once('.') {
                // Distinguish struct method calls (`obj.method`) from qualified function
                // calls (`module.symbol`). For now module-qualified calls resolve to
                // plain function names during semantic/codegen fallback.
                let base_is_receiver = base == "my" || scope.contains_key(places::root(base));
                if base_is_receiver {
                    let owner_ty = if base == "my" {
                        if let Some(ctx) = fn_ctx {
                            if let Some(self_name) = ctx.self_struct.as_ref() {
                                ValueType::Struct(self_name.clone())
                            } else {
                                return Err(sem_err(
                                    SEM_INVALID_CONTEXT,
                                    "my is only allowed inside struct methods.".to_string(),
                                ));
                            }
                        } else {
                            return Err(sem_err(
                                SEM_INVALID_CONTEXT,
                                "my is only allowed inside struct methods.".to_string(),
                            ));
                        }
                    } else {
                        if let Some(memory_name) = cleared_value_memory(memory_state, base) {
                            return Err(sem_err(
                                SEM_MEMORY_LIFETIME,
                                format!(
                                    "use-after-clear: '{}' refers to memory '{}' that was cleared.",
                                    base, memory_name
                                ),
                            ));
                        }
                        infer_expression_type(
                            &places::expression(base),
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?
                    };
                    let ValueType::Struct(owner) = owner_ty else {
                        return Err(sem_err(
                            SEM_TYPE_MISMATCH,
                            format!("method call requires struct receiver, got {:?}.", owner_ty),
                        ));
                    };
                    let Some(info) = structs.get(&owner) else {
                        return Err(sem_err(
                            SEM_TYPE_MISMATCH,
                            format!("unknown struct type '{}'.", owner),
                        ));
                    };
                    let Some(sig) = info.methods.get(method) else {
                        return Err(sem_err(
                            SEM_UNKNOWN_FUNCTION,
                            format!("unknown method '{}.{}'.", owner, method),
                        ));
                    };
                    if sig.is_danger {
                        return Err(sem_err(
                            SEM_INVALID_CONTEXT,
                            format!(
                                "danger fn call '{name}' requires 'on error'; it cannot be used as an ordinary expression."
                            ),
                        ));
                    }
                    validate_method_receiver(name, scope, memory_state, structs)?;
                    if args.len() != sig.param_types.len() {
                        return Err(sem_err(
                            SEM_ARG_COUNT,
                            format!(
                                "argument count mismatch for '{}.{}': expected {}, got {}.",
                                owner,
                                method,
                                sig.param_types.len(),
                                args.len()
                            ),
                        ));
                    }
                    for (arg, expected_ty) in args.iter().zip(sig.param_types.iter()) {
                        let actual_ty = infer_expression_type(
                            arg,
                            scope,
                            memory_state,
                            functions,
                            structs,
                            fn_ctx,
                        )?;
                        if !can_assign_expression(expected_ty, &actual_ty, arg) {
                            return Err(sem_err(
                                SEM_ARG_TYPE,
                                format!(
                                    "argument type mismatch for '{}.{}': expected {:?}, got {:?}.",
                                    owner, method, expected_ty, actual_ty
                                ),
                            ));
                        }
                    }
                    return Ok(sig.return_type.clone().unwrap_or(ValueType::NoValue));
                }

                // `base` isn't a local receiver: treat dotted name as module qualification.
                let qualified = format!("{}.{}", base, method);
                if let Some(resolved_name) = resolve_function_name(&qualified, scope, functions) {
                    let sig = functions
                        .get(resolved_name)
                        .expect("resolved function must exist");
                    validate_call_args(
                        resolved_name,
                        args,
                        sig,
                        scope,
                        memory_state,
                        functions,
                        structs,
                        fn_ctx,
                    )?;
                    return Ok(sig.return_type.clone().unwrap_or(ValueType::NoValue));
                }
                return Err(sem_err(
                    SEM_UNKNOWN_FUNCTION,
                    format!("unknown function '{}' in expression call.", name),
                ));
            }
            let Some(resolved_name) = resolve_function_name(name, scope, functions) else {
                return Err(sem_err(
                    SEM_UNKNOWN_FUNCTION,
                    format!("unknown function '{}' in expression call.", name),
                ));
            };
            let sig = functions
                .get(resolved_name)
                .expect("resolved function must exist");
            if sig.is_danger {
                return Err(sem_err(
                    SEM_INVALID_CONTEXT,
                    format!(
                        "danger fn call '{}' requires 'on error'; it cannot be used as an ordinary expression.",
                        name
                    ),
                ));
            }
            validate_call_args(
                resolved_name,
                args,
                sig,
                scope,
                memory_state,
                functions,
                structs,
                fn_ctx,
            )?;
            Ok(sig.return_type.clone().unwrap_or(ValueType::NoValue))
        }
        Expression::RunTask { call_name, args } => {
            let Some(sig) = functions.get(call_name) else {
                return Err(sem_err(
                    SEM_UNKNOWN_FUNCTION,
                    format!("unknown function '{}' in run task expression.", call_name),
                ));
            };
            if sig.is_danger {
                return Err(sem_err(
                    SEM_TASK_RULE,
                    format!(
                        "danger fn '{}' cannot be used as task entry in the current runtime MVP.",
                        call_name
                    ),
                ));
            }
            if sig.is_external {
                return Err(sem_err(
                    SEM_TASK_RULE,
                    format!(
                        "external fn '{}' cannot be used as a task entry; wrap it in a Skadi function first.",
                        call_name
                    ),
                ));
            }
            if args
                .iter()
                .any(|arg| matches!(arg, Expression::EditBorrow(_) | Expression::ViewBorrow(_)))
            {
                return Err(sem_err(
                    SEM_TASK_RULE,
                    format!(
                        "call-scoped borrow cannot cross the task boundary in run '{}'.",
                        call_name
                    ),
                ));
            }
            validate_call_args(
                call_name,
                args,
                sig,
                scope,
                memory_state,
                functions,
                structs,
                fn_ctx,
            )?;
            for (index, (arg, param_ty)) in args.iter().zip(&sig.param_types).enumerate() {
                let actual_ty =
                    infer_expression_type(arg, scope, memory_state, functions, structs, fn_ctx)?;
                if !is_task_safe_boundary_type(param_ty, structs, true)
                    || !is_task_safe_boundary_type(&actual_ty, structs, true)
                {
                    return Err(sem_err(
                        SEM_TASK_RULE,
                        format!(
                            "task-unsafe argument {} in run '{}': type {:?} cannot cross a task boundary.",
                            index + 1,
                            call_name,
                            actual_ty
                        ),
                    ));
                }
                if let Some(memory_name) = infer_expression_memory_provenance(
                    arg,
                    &actual_ty,
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx,
                )?
                .into_iter()
                .min()
                {
                    return Err(sem_err(
                        SEM_TASK_RULE,
                        format!(
                            "task-unsafe argument {} in run '{}': region-owned value from Memory '{}' cannot cross a task boundary.",
                            index + 1,
                            call_name,
                            memory_name
                        ),
                    ));
                }
            }
            if let Some(result_ty) = sig.return_type.as_ref()
                && sig.has_explicit_return
                && !is_task_safe_boundary_type(result_ty, structs, false)
            {
                return Err(sem_err(
                    SEM_TASK_RULE,
                    format!(
                        "task-unsafe result from '{}': type {:?} cannot cross a task boundary.",
                        call_name, result_ty
                    ),
                ));
            }
            let result_type = if sig.has_explicit_return {
                sig.return_type.clone().map(Box::new)
            } else {
                None
            };
            Ok(ValueType::Task(result_type))
        }
        Expression::WaitTask { task_name, timeout } => {
            let Some(task_ty) = scope.get(task_name).cloned() else {
                return Err(sem_err(
                    SEM_USE_BEFORE_DEF,
                    format!(
                        "use-before-definition: '{}' is not defined in current scope.",
                        task_name
                    ),
                ));
            };
            if !matches!(task_ty, ValueType::Task(_)) {
                return Err(sem_err(
                    SEM_TASK_RULE,
                    format!("wait expects Task handle, got {:?}.", task_ty),
                ));
            }
            let Some(binding) = memory_state.tasks.get(task_name) else {
                return Err(sem_err(
                    SEM_TASK_RULE,
                    format!(
                        "task handle '{}' is not available in current scope.",
                        task_name
                    ),
                ));
            };
            if binding.waited {
                return Err(sem_err(
                    SEM_TASK_RULE,
                    format!("task handle '{}' was already waited.", task_name),
                ));
            }
            if let Some(timeout) = timeout {
                let timeout_ty = infer_expression_type(
                    timeout,
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx,
                )?;
                if timeout_ty != ValueType::Duration {
                    return Err(sem_err(
                        SEM_TASK_RULE,
                        format!("timed wait expects Duration, got {:?}.", timeout_ty),
                    ));
                }
                return Err(sem_err(
                    SEM_TASK_RULE,
                    "timed wait requires an 'on error' handler.".to_string(),
                ));
            }
            Ok(binding.result_type.clone().unwrap_or(ValueType::Unknown))
        }
        Expression::Stopping => {
            if fn_ctx.map(|ctx| ctx.is_task_context) != Some(true) {
                return Err(sem_err(
                    SEM_TASK_RULE,
                    "stopping is only available inside a function launched with run.".to_string(),
                ));
            }
            Ok(ValueType::Bool)
        }
        Expression::TimedOut => {
            if fn_ctx.map(|ctx| ctx.is_timed_error_context) != Some(true) {
                return Err(sem_err(
                    SEM_CHANNEL_RULE,
                    "timed_out is only available inside the 'on error' handler of a timed Channel operation or timed Task wait."
                        .to_string(),
                ));
            }
            Ok(ValueType::Bool)
        }
        Expression::BinaryOp {
            op,
            left,
            right,
            line,
            col,
        } => {
            let op_err = |code: &'static str, msg: String| sem_err_at(*line, *col, code, msg);
            if op == "neg" {
                let operand = right.as_deref().unwrap_or(left);
                let lt = infer_expression_type(
                    operand,
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx,
                )?;
                if is_unsigned_fixed_integer_type(&lt) {
                    return Err(op_err(
                        SEM_TYPE_MISMATCH,
                        format!(
                            "unary '-' is not defined for {:?}; use 'wrapping_neg' for intentional modulo arithmetic.",
                            lt
                        ),
                    ));
                }
                if is_numeric_type(&lt)
                    || matches!(
                        lt,
                        ValueType::Angle | ValueType::Duration | ValueType::ByteSize
                    )
                    || vector_dimension(&lt).is_some()
                {
                    return Ok(lt);
                }
                return Err(op_err(
                    SEM_TYPE_MISMATCH,
                    "unary '-' requires numeric operand.".to_string(),
                ));
            }
            if op == "not" {
                let operand = right.as_deref().unwrap_or(left);
                let lt = infer_expression_type(
                    operand,
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx,
                )?;
                if lt == ValueType::Bool || is_integer_type(&lt) {
                    return Ok(ValueType::Bool);
                }
                return Err(op_err(
                    SEM_TYPE_MISMATCH,
                    "unary 'not' requires bool/int operand.".to_string(),
                ));
            }
            let lt = infer_expression_type(left, scope, memory_state, functions, structs, fn_ctx)?;
            let rt = if let Some(r) = right {
                infer_expression_type(r, scope, memory_state, functions, structs, fn_ctx)?
            } else {
                ValueType::Unknown
            };
            if matches!(lt, ValueType::ErrorInfo | ValueType::ErrorReason)
                || matches!(rt, ValueType::ErrorInfo | ValueType::ErrorReason)
            {
                if lt == ValueType::ErrorReason
                    && rt == ValueType::ErrorReason
                    && matches!(op.as_str(), "==" | "!=")
                {
                    return Ok(ValueType::Bool);
                }
                return Err(op_err(SEM_TYPE_MISMATCH, "ErrorInfo must be inspected through 'reason' or 'matches'; ErrorReason supports only same-type equality.".into()));
            }
            if lt == ValueType::Symbol || rt == ValueType::Symbol {
                let Some(rhs) = right.as_deref() else {
                    return Err(op_err(
                        SEM_TYPE_MISMATCH,
                        "Symbol operator requires two operands.".to_string(),
                    ));
                };
                if !matches!(op.as_str(), "==" | "!=" | "<" | ">" | "<=" | ">=") {
                    return Err(op_err(
                        SEM_TYPE_MISMATCH,
                        format!(
                            "operator '{}' is not defined for Symbol; use explicit code conversion for numeric operations.",
                            op
                        ),
                    ));
                }
                validate_expression_for_target(
                    &ValueType::Symbol,
                    left,
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx,
                )?;
                validate_expression_for_target(
                    &ValueType::Symbol,
                    rhs,
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx,
                )?;
                if !can_assign_expression(&ValueType::Symbol, &lt, left)
                    || !can_assign_expression(&ValueType::Symbol, &rt, rhs)
                {
                    return Err(op_err(SEM_TYPE_MISMATCH, "Symbol comparisons require Symbol values or one-scalar literals; Text/Char/numbers are not implicitly converted.".to_string()));
                }
                return Ok(ValueType::Bool);
            }
            if op == "%" {
                return Err(op_err(
                    SEM_TYPE_MISMATCH,
                    "operator '%' is not supported; use 'mod' for the remainder.".to_string(),
                ));
            }
            if matches!(op.as_str(), "/" | "div" | "mod")
                && is_integer_type(&lt)
                && is_integer_type(&rt)
                && right
                    .as_deref()
                    .and_then(constant_integer_value)
                    .is_some_and(|value| value == 0)
            {
                return Err(op_err(
                    SEM_TYPE_MISMATCH,
                    format!("integer operator '{}' has a zero divisor.", op),
                ));
            }
            if op == "^"
                && is_integer_type(&lt)
                && is_integer_type(&rt)
                && right
                    .as_deref()
                    .and_then(constant_integer_value)
                    .is_some_and(|value| value < 0)
            {
                return Err(op_err(
                    SEM_TYPE_MISMATCH,
                    "integer power requires a non-negative exponent.".to_string(),
                ));
            }
            if matches!(lt, ValueType::Time | ValueType::Duration)
                || matches!(rt, ValueType::Time | ValueType::Duration)
            {
                let result = match (op.as_str(), &lt, &rt) {
                    ("+", ValueType::Duration, ValueType::Duration) => Some(ValueType::Duration),
                    ("+", ValueType::Time, ValueType::Duration)
                    | ("+", ValueType::Duration, ValueType::Time) => Some(ValueType::Time),
                    ("-", ValueType::Duration, ValueType::Duration)
                    | ("-", ValueType::Time, ValueType::Time) => Some(ValueType::Duration),
                    ("-", ValueType::Time, ValueType::Duration) => Some(ValueType::Time),
                    ("*", ValueType::Duration, ty) if is_integer_type(ty) => {
                        Some(ValueType::Duration)
                    }
                    ("*", ty, ValueType::Duration) if is_integer_type(ty) => {
                        Some(ValueType::Duration)
                    }
                    ("/", ValueType::Duration, ty) if is_integer_type(ty) => {
                        Some(ValueType::Duration)
                    }
                    ("/", ValueType::Duration, ValueType::Duration) => Some(ValueType::Float),
                    (
                        "==" | "!=" | "<" | ">" | "<=" | ">=",
                        ValueType::Duration,
                        ValueType::Duration,
                    )
                    | ("==" | "!=" | "<" | ">" | "<=" | ">=", ValueType::Time, ValueType::Time) => {
                        Some(ValueType::Bool)
                    }
                    _ => None,
                };
                return result.ok_or_else(|| {
                    op_err(
                        SEM_TYPE_MISMATCH,
                        format!(
                            "operator '{}' is not defined for {:?} and {:?}.",
                            op, lt, rt
                        ),
                    )
                });
            }
            if lt == ValueType::ByteSize || rt == ValueType::ByteSize {
                let result = match (op.as_str(), &lt, &rt) {
                    ("+" | "-", ValueType::ByteSize, ValueType::ByteSize) => {
                        Some(ValueType::ByteSize)
                    }
                    ("*", ValueType::ByteSize, ty) if is_integer_type(ty) => {
                        Some(ValueType::ByteSize)
                    }
                    ("*", ty, ValueType::ByteSize) if is_integer_type(ty) => {
                        Some(ValueType::ByteSize)
                    }
                    ("/", ValueType::ByteSize, ty) if is_integer_type(ty) => {
                        Some(ValueType::ByteSize)
                    }
                    ("/", ValueType::ByteSize, ValueType::ByteSize) => Some(ValueType::Float),
                    (
                        "==" | "!=" | "<" | ">" | "<=" | ">=",
                        ValueType::ByteSize,
                        ValueType::ByteSize,
                    ) => Some(ValueType::Bool),
                    _ => None,
                };
                return result.ok_or_else(|| {
                    op_err(
                        SEM_TYPE_MISMATCH,
                        format!(
                            "operator '{}' is not defined for {:?} and {:?}.",
                            op, lt, rt
                        ),
                    )
                });
            }
            if lt == ValueType::Angle || rt == ValueType::Angle {
                let scalar = is_numeric_type;
                let result = match (op.as_str(), &lt, &rt) {
                    ("+" | "-", ValueType::Angle, ValueType::Angle) => Some(ValueType::Angle),
                    ("*", ValueType::Angle, ty) if scalar(ty) => Some(ValueType::Angle),
                    ("*", ty, ValueType::Angle) if scalar(ty) => Some(ValueType::Angle),
                    ("/", ValueType::Angle, ty) if scalar(ty) => Some(ValueType::Angle),
                    ("/", ValueType::Angle, ValueType::Angle) => Some(ValueType::Float),
                    ("==" | "!=" | "<" | ">" | "<=" | ">=", ValueType::Angle, ValueType::Angle) => {
                        Some(ValueType::Bool)
                    }
                    _ => None,
                };
                return result.ok_or_else(|| {
                    op_err(
                        SEM_TYPE_MISMATCH,
                        format!(
                            "operator '{}' is not defined for {:?} and {:?}.",
                            op, lt, rt
                        ),
                    )
                });
            }
            if vector_dimension(&lt).is_some() || vector_dimension(&rt).is_some() {
                let scalar = is_numeric_type;
                let result = match (op.as_str(), &lt, &rt) {
                    ("+" | "-", left, right)
                        if vector_dimension(left).is_some() && left == right =>
                    {
                        Some(left.clone())
                    }
                    ("*", vector, value) if vector_dimension(vector).is_some() && scalar(value) => {
                        Some(vector.clone())
                    }
                    ("*", value, vector) if scalar(value) && vector_dimension(vector).is_some() => {
                        Some(vector.clone())
                    }
                    ("/", vector, value) if vector_dimension(vector).is_some() && scalar(value) => {
                        Some(vector.clone())
                    }
                    _ => None,
                };
                return result.ok_or_else(|| {
                    op_err(
                        SEM_TYPE_MISMATCH,
                        format!(
                            "operator '{}' is not defined for {:?} and {:?}.",
                            op, lt, rt
                        ),
                    )
                });
            }
            match op.as_str() {
                "+" | "-" | "*" | "/" | "div" | "mod" | "^" => {
                    if is_numeric_type(&lt) && is_numeric_type(&rt) {
                        if is_float_type(&lt) || is_float_type(&rt) {
                            if lt == ValueType::F64 || rt == ValueType::F64 {
                                Ok(ValueType::F64)
                            } else {
                                Ok(ValueType::Float)
                            }
                        } else if lt == rt
                            || (is_fixed_integer_type(&lt)
                                && right
                                    .as_deref()
                                    .and_then(constant_integer_value)
                                    .is_some_and(|value| integer_literal_fits(value, &lt)))
                        {
                            Ok(lt)
                        } else if is_fixed_integer_type(&rt)
                            && constant_integer_value(left)
                                .is_some_and(|value| integer_literal_fits(value, &rt))
                        {
                            Ok(rt)
                        } else {
                            Err(op_err(
                                SEM_TYPE_MISMATCH,
                                format!(
                                    "operator '{}' cannot mix integer types {:?} and {:?}; use an explicit checked conversion.",
                                    op, lt, rt
                                ),
                            ))
                        }
                    } else {
                        Err(op_err(
                            SEM_TYPE_MISMATCH,
                            format!("operator '{}' requires numeric operands.", op),
                        ))
                    }
                }
                "==" | "!=" | "<" | ">" | "<=" | ">=" => Ok(ValueType::Bool),
                "and" | "or" | "xor" => {
                    if (lt == ValueType::Bool || is_integer_type(&lt))
                        && (rt == ValueType::Bool || is_integer_type(&rt))
                    {
                        Ok(ValueType::Bool)
                    } else {
                        Err(op_err(
                            SEM_TYPE_MISMATCH,
                            format!("operator '{}' requires bool/int operands.", op),
                        ))
                    }
                }
                _ => Ok(ValueType::Unknown),
            }
        }
        Expression::StructConstruction { fields } => {
            for value in fields.values() {
                let _ =
                    infer_expression_type(value, scope, memory_state, functions, structs, fn_ctx)?;
            }
            Ok(ValueType::Unknown)
        }
    }
}

fn infer_expression_memory_provenance(
    expr: &Expression,
    result_ty: &ValueType,
    scope: &HashMap<String, ValueType>,
    memory_state: &MemoryState,
    functions: &HashMap<String, FunctionSig>,
    structs: &HashMap<String, StructInfo>,
    fn_ctx: Option<&FnContext>,
) -> Result<HashSet<String>, String> {
    if !region_relevant(result_ty, structs) {
        return Ok(HashSet::new());
    }

    match expr {
        Expression::FieldAccess { .. } => Ok(HashSet::new()),
        Expression::VariableReference(name)
        | Expression::EditBorrow(name)
        | Expression::ViewBorrow(name)
        | Expression::Move(name) => Ok(memory_state
            .variable_memory
            .get(places::root(name))
            .cloned()
            .unwrap_or_default()),
        Expression::MemberAccess { base, .. } => Ok(memory_state
            .variable_memory
            .get(base)
            .cloned()
            .unwrap_or_default()),
        Expression::Index { base, .. } => {
            let base_ty =
                infer_expression_type(base, scope, memory_state, functions, structs, fn_ctx)?;
            if region_relevant(&base_ty, structs) {
                infer_expression_memory_provenance(
                    base,
                    &base_ty,
                    scope,
                    memory_state,
                    functions,
                    structs,
                    fn_ctx,
                )
            } else {
                Ok(HashSet::new())
            }
        }
        Expression::Call { name, args } => {
            if let Some((_, sig)) = resolve_callable(name, scope, functions, structs) {
                let mut dependencies = HashSet::new();
                for origin in &sig.return_origins {
                    match origin {
                        Origin::Caller => dependencies.extend(memory_state.active_memory.clone()),
                        Origin::Argument(index) => {
                            if let Some(arg) = args.get(*index) {
                                if sig.param_types.get(*index) == Some(&ValueType::Memory) {
                                    if let Expression::VariableReference(region) = arg {
                                        dependencies.insert(region.clone());
                                    }
                                } else if let Some(ty) = sig.param_types.get(*index) {
                                    dependencies.extend(infer_expression_memory_provenance(
                                        arg,
                                        ty,
                                        scope,
                                        memory_state,
                                        functions,
                                        structs,
                                        fn_ctx,
                                    )?);
                                }
                            }
                        }
                        Origin::Receiver => {
                            if let Some((receiver, _)) = name.split_once('.') {
                                dependencies.extend(
                                    memory_state
                                        .variable_memory
                                        .get(receiver)
                                        .cloned()
                                        .unwrap_or_default(),
                                );
                            }
                        }
                        Origin::Local(region) => {
                            dependencies.insert(region.clone());
                        }
                    }
                }
                return Ok(dependencies);
            }
            Ok(memory_state.active_memory.clone().into_iter().collect())
        }
        Expression::WaitTask { .. } => Ok(HashSet::new()),
        Expression::RunTask { .. } | Expression::Stopping | Expression::TimedOut => {
            Ok(HashSet::new())
        }
        Expression::LiteralString(_)
        | Expression::ListLiteral(_)
        | Expression::StructConstruction { .. } => {
            Ok(memory_state.active_memory.clone().into_iter().collect())
        }
        Expression::BinaryOp { .. } => Ok(HashSet::new()),
        Expression::LiteralInt(_)
        | Expression::LiteralFloat(_)
        | Expression::LiteralBool(_)
        | Expression::LiteralChar(_)
        | Expression::LiteralDuration { .. }
        | Expression::LiteralByteSize { .. }
        | Expression::LiteralAngle { .. } => Ok(HashSet::new()),
    }
}

fn block_guarantees_termination(block: &BlockStatement) -> bool {
    block_guarantees_exit(block, false)
}

fn block_guarantees_handler_exit(block: &BlockStatement) -> bool {
    block_guarantees_exit(block, true)
}

fn statement_guarantees_termination(stmt: &Statement) -> bool {
    statement_guarantees_exit(stmt, false)
}

fn block_guarantees_exit(block: &BlockStatement, allow_loop_control: bool) -> bool {
    let Some(last) = block.statements.last() else {
        return false;
    };
    statement_guarantees_exit(last, allow_loop_control)
}

fn statement_guarantees_exit(stmt: &Statement, allow_loop_control: bool) -> bool {
    match stmt {
        Statement::ReturnStatement { .. } | Statement::ReturnError { .. } => true,
        Statement::BreakStatement { .. } | Statement::ContinueStatement { .. } => {
            allow_loop_control
        }
        Statement::IfStatement {
            then_block,
            else_block,
            ..
        } => {
            let Some(else_block) = else_block else {
                return false;
            };
            block_guarantees_exit(then_block, allow_loop_control)
                && block_guarantees_exit(else_block, allow_loop_control)
        }
        Statement::WhenBlock {
            cases,
            else_block: Some(else_block),
            ..
        } => {
            block_guarantees_exit(else_block, allow_loop_control)
                && cases
                    .iter()
                    .all(|(_, block)| block_guarantees_exit(block, allow_loop_control))
        }
        Statement::BlockStatement { statements, .. }
        | Statement::OnErrorBlock { statements, .. } => {
            let Some(last) = statements.last() else {
                return false;
            };
            statement_guarantees_exit(last, allow_loop_control)
        }
        _ => false,
    }
}

pub(crate) fn list_pop_receiver(expr: &Expression) -> Option<&str> {
    let Expression::Call { name, args } = expr else {
        return None;
    };
    if !args.is_empty() {
        return None;
    }
    name.strip_suffix(".pop")
        .filter(|receiver| !receiver.is_empty())
}

fn contains_variable(expr: &Expression, name: &str) -> bool {
    match expr {
        Expression::VariableReference(v) => v == name,
        Expression::MemberAccess { base, .. } => base == name,
        Expression::BinaryOp { left, right, .. } => {
            contains_variable(left, name)
                || right
                    .as_deref()
                    .map(|r| contains_variable(r, name))
                    .unwrap_or(false)
        }
        Expression::StructConstruction { fields } => {
            fields.values().any(|v| contains_variable(v, name))
        }
        Expression::Call { args, .. } | Expression::RunTask { args, .. } => {
            args.iter().any(|a| contains_variable(a, name))
        }
        Expression::WaitTask { task_name, timeout } => {
            task_name == name
                || timeout
                    .as_deref()
                    .map(|timeout| contains_variable(timeout, name))
                    .unwrap_or(false)
        }
        Expression::Index { base, index } => {
            contains_variable(base, name) || contains_variable(index, name)
        }
        Expression::ListLiteral(items) => items.iter().any(|a| contains_variable(a, name)),
        Expression::LiteralString(_) => false,
        _ => false,
    }
}
