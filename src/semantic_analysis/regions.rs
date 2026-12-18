use super::*;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum Origin {
    Caller,
    Argument(usize),
    Receiver,
    Local(String),
}

#[derive(Clone)]
struct Flow {
    cleared: HashSet<usize>,
    active: HashSet<Origin>,
    capabilities: HashMap<String, HashSet<Origin>>,
    values: HashMap<String, HashSet<Origin>>,
    types: HashMap<String, ValueType>,
    owned_text: HashSet<String>,
    borrowed_text: HashSet<String>,
    text_allocators: HashMap<String, HashSet<Origin>>,
}

struct Contracts<'a> {
    functions: &'a HashMap<String, FunctionSig>,
    structs: &'a HashMap<String, StructInfo>,
    nominal: &'a HashMap<String, ValueType>,
}

impl Flow {
    fn new(params: &[FunctionParam], sig: &FunctionSig, receiver: Option<&str>) -> Self {
        let active = HashSet::from([Origin::Caller]);
        let mut flow = Self {
            cleared: HashSet::new(),
            active: active.clone(),
            capabilities: HashMap::new(),
            values: HashMap::new(),
            types: HashMap::new(),
            owned_text: HashSet::new(),
            borrowed_text: HashSet::new(),
            text_allocators: HashMap::new(),
        };
        if let Some(ty) = receiver {
            flow.borrowed_text.insert("my".to_string());
            flow.types
                .insert("my".to_string(), ValueType::Struct(ty.to_string()));
            flow.values
                .insert("my".to_string(), HashSet::from([Origin::Receiver]));
        }
        for (index, param) in params.iter().enumerate() {
            let ty = sig
                .param_types
                .get(index)
                .cloned()
                .unwrap_or(ValueType::Int);
            flow.types.insert(param.name.clone(), ty.clone());
            let origins = HashSet::from([Origin::Argument(index)]);
            if is_legacy_byte_string(&ty) {
                flow.text_allocators.insert(
                    param.name.clone(),
                    if param.borrow == BorrowMode::Value {
                        active.clone()
                    } else {
                        origins.clone()
                    },
                );
            }
            if matches!(ty, ValueType::Text | ValueType::Path | ValueType::Struct(_))
                && matches!(param.borrow, BorrowMode::View | BorrowMode::EditMutable)
            {
                flow.borrowed_text.insert(param.name.clone());
            }
            if ty == ValueType::Memory {
                flow.capabilities.insert(param.name.clone(), origins);
            } else if matches!(ty, ValueType::List(_) | ValueType::Struct(_))
                && param.borrow == BorrowMode::Value
            {
                flow.values.insert(param.name.clone(), active.clone());
            } else {
                flow.values.insert(param.name.clone(), origins);
            }
        }
        flow
    }
}

impl Contracts<'_> {
    fn clear_target(&self, name: &str, flow: &Flow) -> HashSet<usize> {
        if let Some(origins) = flow.capabilities.get(name) {
            origins
                .iter()
                .filter_map(|origin| match origin {
                    Origin::Argument(index) => Some(*index),
                    _ => None,
                })
                .collect()
        } else {
            HashSet::new()
        }
    }

    fn clear_effects(&self, stmt: &Statement, flow: &mut Flow) {
        let mut cleared = HashSet::new();
        if let Statement::MemoryClear { memory_name, .. } = stmt {
            cleared.extend(self.clear_target(memory_name, flow));
        }
        memory_effects::expressions(stmt, &mut |expr| {
            memory_effects::calls(expr, &mut |name, args| {
                if let Some((_, sig)) =
                    resolve_callable(name, &flow.types, self.functions, self.structs)
                {
                    for index in &sig.cleared_memory_params {
                        if let Some(Expression::VariableReference(name)) = args.get(*index) {
                            cleared.extend(self.clear_target(name, flow));
                        }
                    }
                }
            })
        });
        flow.cleared.extend(cleared);
    }

    fn expr_type(&self, expr: &Expression, flow: &Flow) -> ValueType {
        match expr {
            Expression::VariableReference(name) => {
                places::lookup(name, &flow.types, self.structs).unwrap_or(ValueType::Unknown)
            }
            Expression::LiteralString(_) => ValueType::Text,
            Expression::Call { name, .. } => {
                resolve_callable(name, &flow.types, self.functions, self.structs)
                    .and_then(|(_, sig)| sig.return_type.clone())
                    .unwrap_or(ValueType::Unknown)
            }
            Expression::MemberAccess { base, field } => {
                places::lookup(&format!("{base}.{field}"), &flow.types, self.structs)
                    .unwrap_or(ValueType::Unknown)
            }
            Expression::Index { base, .. } => match self.expr_type(base, flow) {
                ValueType::List(inner) => *inner,
                _ => ValueType::Unknown,
            },
            _ => ValueType::Unknown,
        }
    }

    fn expr(&self, expr: &Expression, flow: &Flow) -> HashSet<Origin> {
        match expr {
            Expression::VariableReference(name)
            | Expression::ViewBorrow(name)
            | Expression::EditBorrow(name)
            | Expression::Move(name) => flow
                .capabilities
                .get(places::root(name))
                .or_else(|| flow.values.get(places::root(name)))
                .cloned()
                .unwrap_or_default(),
            Expression::MemberAccess { base, .. } => {
                flow.values.get(base).cloned().unwrap_or_default()
            }
            Expression::Index { base, .. } => self.expr(base, flow),
            Expression::ListLiteral(_) => flow.active.clone(),
            Expression::StructConstruction { fields } => {
                let mut result = flow.active.clone();
                for value in fields.values() {
                    result.extend(self.expr(value, flow));
                }
                result
            }
            Expression::Call { name, args } => {
                if let Some((_, sig)) =
                    resolve_callable(name, &flow.types, self.functions, self.structs)
                {
                    let mut result = HashSet::new();
                    for origin in &sig.return_origins {
                        match origin {
                            Origin::Caller => result.extend(flow.active.clone()),
                            Origin::Argument(index) => {
                                if let Some(arg) = args.get(*index) {
                                    result.extend(self.expr(arg, flow));
                                }
                            }
                            Origin::Receiver => {
                                if let Some((base, _)) = name.split_once('.') {
                                    result
                                        .extend(flow.values.get(base).cloned().unwrap_or_default());
                                }
                            }
                            Origin::Local(name) => {
                                result.insert(Origin::Local(name.clone()));
                            }
                        }
                    }
                    result
                } else {
                    flow.active.clone()
                }
            }
            _ => HashSet::new(),
        }
    }

    fn returned(&self, expr: &Expression, ty: &ValueType, flow: &Flow) -> HashSet<Origin> {
        if matches!(ty, ValueType::Struct(_))
            && (matches!(
                expr,
                Expression::MemberAccess { .. }
                    | Expression::Index { .. }
                    | Expression::StructConstruction { .. }
            ) || matches!(expr, Expression::VariableReference(name) if flow.borrowed_text.contains(name)))
        {
            return flow.active.clone();
        }
        if is_legacy_byte_string(ty) {
            match expr {
                Expression::VariableReference(name)
                    if flow.owned_text.contains(name) && !flow.borrowed_text.contains(name) =>
                {
                    self.expr(expr, flow)
                }
                Expression::Call { .. } => self.expr(expr, flow),
                _ => flow.active.clone(),
            }
        } else {
            self.expr(expr, flow)
        }
    }

    fn merge(&self, flow: &mut Flow, branches: &[Flow]) {
        for branch in branches {
            flow.cleared.extend(branch.cleared.iter().cloned());
            flow.owned_text.extend(branch.owned_text.iter().cloned());
        }
        for name in flow.values.keys().cloned().collect::<Vec<_>>() {
            let mut origins = HashSet::new();
            for branch in branches {
                origins.extend(branch.values.get(&name).cloned().unwrap_or_default());
            }
            flow.values.insert(name, origins);
        }
    }

    fn walk(
        &self,
        statements: &[Statement],
        flow: &mut Flow,
        ty: &ValueType,
        results: &mut HashSet<Origin>,
    ) {
        for statement in statements {
            self.clear_effects(statement, flow);
            match statement {
                Statement::MemoryDecl { name, .. } => {
                    flow.capabilities
                        .insert(name.clone(), HashSet::from([Origin::Local(name.clone())]));
                    flow.types.insert(name.clone(), ValueType::Memory);
                }
                Statement::VarDecl {
                    name,
                    declared_type,
                    value,
                    ..
                } => {
                    let value_ty = declared_type
                        .as_deref()
                        .map(|ty| parse_declared_type_name(ty, self.structs, self.nominal))
                        .unwrap_or_else(|| self.expr_type(value, flow));
                    let mut origins = if let Some(list_name) = list_pop_receiver(value) {
                        flow.values.get(list_name).cloned().unwrap_or_default()
                    } else {
                        self.expr(value, flow)
                    };
                    if matches!(value_ty, ValueType::List(_) | ValueType::Struct(_))
                        && !matches!(value.as_ref(), Expression::Call { .. })
                    {
                        origins = flow.active.clone();
                    }
                    if is_legacy_byte_string(&value_ty)
                        && !matches!(value.as_ref(), Expression::LiteralString(_))
                    {
                        flow.owned_text.insert(name.clone());
                        if !matches!(value.as_ref(), Expression::Call { .. }) {
                            origins = flow.active.clone();
                        }
                    }
                    if is_legacy_byte_string(&value_ty) {
                        flow.text_allocators.insert(
                            name.clone(),
                            if matches!(value.as_ref(), Expression::LiteralString(_)) {
                                flow.active.clone()
                            } else {
                                origins.clone()
                            },
                        );
                    }
                    flow.values.insert(name.clone(), origins);
                    flow.types.insert(name.clone(), value_ty);
                }
                Statement::Assignment { target, value, .. } => {
                    if let Some(allocator) = flow.text_allocators.get(target) {
                        flow.values.insert(target.clone(), allocator.clone());
                        if !matches!(value.as_ref(), Expression::LiteralString(_)) {
                            flow.owned_text.insert(target.clone());
                        } else {
                            flow.owned_text.remove(target);
                        }
                    } else if !matches!(
                        flow.types.get(target),
                        Some(ValueType::List(_) | ValueType::Struct(_))
                    ) {
                        flow.values.insert(target.clone(), self.expr(value, flow));
                    }
                }
                Statement::FieldAssignment { object, value, .. } => {
                    // A field snapshot uses the existing struct's allocator.
                    let _ = (object, value);
                }
                Statement::ReturnStatement {
                    value: Some(value), ..
                } => results.extend(self.returned(value, ty, flow)),
                Statement::PlaceIn {
                    memory_name,
                    body,
                    on_error,
                    ..
                } => {
                    let mut inner = flow.clone();
                    inner.active = flow
                        .capabilities
                        .get(memory_name)
                        .cloned()
                        .unwrap_or_default();
                    self.walk(&body.statements, &mut inner, ty, results);
                    self.merge(flow, &[inner]);
                    if let Some(handler) = on_error {
                        let mut recovery = flow.clone();
                        self.walk(&handler.statements, &mut recovery, ty, results);
                        self.merge(flow, &[flow.clone(), recovery]);
                    }
                }
                Statement::IfStatement {
                    then_block,
                    else_block,
                    ..
                } => {
                    let mut first = flow.clone();
                    let mut second = flow.clone();
                    self.walk(&then_block.statements, &mut first, ty, results);
                    if let Some(block) = else_block {
                        self.walk(&block.statements, &mut second, ty, results);
                    }
                    self.merge(flow, &[first, second]);
                }
                Statement::WhenBlock {
                    cases, else_block, ..
                } => {
                    let mut branches = Vec::new();
                    for (_, block) in cases {
                        let mut branch = flow.clone();
                        self.walk(&block.statements, &mut branch, ty, results);
                        branches.push(branch);
                    }
                    let mut branch = flow.clone();
                    if let Some(block) = else_block {
                        self.walk(&block.statements, &mut branch, ty, results);
                    }
                    branches.push(branch);
                    self.merge(flow, &branches);
                }
                Statement::WhileLoop { body, .. }
                | Statement::LoopStatement { body, .. }
                | Statement::ForLoop { body, .. } => {
                    let mut inner = flow.clone();
                    self.walk(&body.statements, &mut inner, ty, results);
                    self.merge(flow, &[flow.clone(), inner]);
                }
                Statement::BlockStatement { statements, .. }
                | Statement::OnErrorBlock { statements, .. } => {
                    self.walk(statements, flow, ty, results)
                }
                Statement::DangerAssignOnError {
                    target,
                    call_name,
                    args,
                    on_error,
                    ..
                } => {
                    if let Some(allocator) = flow.text_allocators.get(target) {
                        flow.values.insert(target.clone(), allocator.clone());
                        flow.owned_text.insert(target.clone());
                    } else if !matches!(
                        flow.types.get(target),
                        Some(ValueType::List(_) | ValueType::Struct(_))
                    ) {
                        flow.values.insert(
                            target.clone(),
                            self.expr(
                                &Expression::Call {
                                    name: call_name.clone(),
                                    args: args.clone(),
                                },
                                flow,
                            ),
                        );
                    }
                    let mut recovery = flow.clone();
                    self.walk(&on_error.statements, &mut recovery, ty, results);
                    self.merge(flow, &[flow.clone(), recovery]);
                }
                Statement::ListPopOnError {
                    target,
                    list_name,
                    on_error,
                    ..
                } => {
                    flow.values.insert(
                        target.clone(),
                        flow.text_allocators
                            .get(target)
                            .or_else(|| flow.values.get(list_name))
                            .cloned()
                            .unwrap_or_default(),
                    );
                    if flow.text_allocators.contains_key(target) {
                        flow.owned_text.insert(target.clone());
                    }
                    let mut recovery = flow.clone();
                    self.walk(&on_error.statements, &mut recovery, ty, results);
                    self.merge(flow, &[flow.clone(), recovery]);
                }
                Statement::DangerCallOnError { on_error, .. } => {
                    let mut recovery = flow.clone();
                    self.walk(&on_error.statements, &mut recovery, ty, results);
                    self.merge(flow, &[flow.clone(), recovery]);
                }
                Statement::OnBlock { body, .. } => self.walk(&body.statements, flow, ty, results),
                _ => {}
            }
            if let Statement::VarDecl {
                on_error: Some(handler),
                ..
            }
            | Statement::MemoryDecl {
                on_error: Some(handler),
                ..
            } = statement
            {
                let mut recovery = flow.clone();
                self.walk(&handler.statements, &mut recovery, ty, results);
                self.merge(flow, &[flow.clone(), recovery]);
            }
            if statement_guarantees_termination(statement)
                || matches!(
                    statement,
                    Statement::BreakStatement { .. } | Statement::ContinueStatement { .. }
                )
            {
                break;
            }
        }
    }
}

pub(super) fn infer_contracts(
    program: &Program,
    functions: &mut HashMap<String, FunctionSig>,
    structs: &mut HashMap<String, StructInfo>,
    nominal: &HashMap<String, ValueType>,
) {
    loop {
        let previous_functions = functions.clone();
        let previous_structs = structs.clone();
        let contracts = Contracts {
            functions: &previous_functions,
            structs: &previous_structs,
            nominal,
        };
        let mut changed = false;
        for statement in &program.statements {
            let mut infer = |sig: &mut FunctionSig,
                             params: &[FunctionParam],
                             body: &BlockStatement,
                             receiver: Option<&str>| {
                let ty = sig.return_type.as_ref().unwrap_or(&ValueType::Unknown);
                let mut flow = Flow::new(params, sig, receiver);
                let mut result = HashSet::new();
                contracts.walk(&body.statements, &mut flow, ty, &mut result);
                let before = sig.return_origins.len();
                if region_relevant(ty, &previous_structs) {
                    sig.return_origins.extend(result);
                }
                changed |= before != sig.return_origins.len();
                let before = sig.cleared_memory_params.len();
                sig.cleared_memory_params.extend(flow.cleared);
                changed |= before != sig.cleared_memory_params.len();
            };
            match statement {
                Statement::FunctionDef {
                    name,
                    params,
                    body,
                    is_external: false,
                    ..
                } => {
                    if let Some(sig) = functions.get_mut(name) {
                        infer(sig, params, body, None);
                    }
                }
                Statement::StructDecl { name, methods, .. } => {
                    if let Some(info) = structs.get_mut(name) {
                        for method in methods {
                            if let Some(sig) = info.methods.get_mut(&method.name) {
                                infer(sig, &method.params, &method.body, Some(name));
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        if !changed {
            break;
        }
    }
}
