use super::*;

// Visit expressions evaluated by this statement, not deferred bodies/handlers.
pub(super) fn expressions(stmt: &Statement, visit: &mut impl FnMut(&Expression)) {
    match stmt {
        Statement::VarDecl { value, .. }
        | Statement::Assignment { value, .. }
        | Statement::FieldAssignment { value, .. }
        | Statement::ListPush { value, .. } => visit(value),
        Statement::MemoryDecl { size, .. } => visit(size),
        Statement::IndexAssignment {
            prefix_indices,
            index,
            value,
            ..
        } => {
            for prefix in prefix_indices {
                visit(prefix);
            }
            visit(index);
            visit(value);
        }
        Statement::IfStatement { condition, .. } | Statement::WhileLoop { condition, .. } => {
            visit(condition)
        }
        Statement::ForLoop {
            initialization,
            condition,
            update,
            ..
        } => {
            for expr in [initialization, condition, update].into_iter().flatten() {
                visit(expr);
            }
        }
        Statement::WhenBlock {
            when_expression,
            cases,
            ..
        } => {
            visit(when_expression);
            for (patterns, _) in cases {
                for pattern in patterns {
                    visit(pattern);
                }
            }
        }
        Statement::DangerAssignOnError {
            call_name, args, ..
        }
        | Statement::DangerCallOnError {
            call_name, args, ..
        } => visit(&Expression::Call {
            name: call_name.clone(),
            args: args.clone(),
        }),
        Statement::ReturnStatement {
            value: Some(value), ..
        } => visit(value),
        Statement::ExpressionStatement { expr, .. } => visit(expr),
        Statement::IncDec { .. }
        | Statement::FunctionDef { .. }
        | Statement::LoopStatement { .. }
        | Statement::BreakStatement { .. }
        | Statement::ContinueStatement { .. }
        | Statement::PassStatement { .. }
        | Statement::LabelDecl { .. }
        | Statement::TagDecl { .. }
        | Statement::StructDecl { .. }
        | Statement::OnBlock { .. }
        | Statement::ListPopOnError { .. }
        | Statement::PlaceIn { .. }
        | Statement::MemoryClear { .. }
        | Statement::StopTask { .. }
        | Statement::ReturnError { .. }
        | Statement::ReturnStatement { value: None, .. }
        | Statement::BlockStatement { .. }
        | Statement::OnErrorBlock { .. } => {}
    }
}

pub(super) fn calls(expr: &Expression, visit: &mut impl FnMut(&str, &[Expression])) {
    match expr {
        Expression::Call { name, args } => {
            for arg in args {
                calls(arg, visit);
            }
            visit(name, args);
        }
        // Worker effects are not synchronous; argument evaluation still is.
        Expression::RunTask { args, .. } | Expression::ListLiteral(args) => {
            for arg in args {
                calls(arg, visit);
            }
        }
        Expression::Index { base, index } => {
            calls(base, visit);
            calls(index, visit);
        }
        Expression::FieldAccess { base, .. } => calls(base, visit),
        Expression::BinaryOp { left, right, .. } => {
            calls(left, visit);
            if let Some(right) = right {
                calls(right, visit);
            }
        }
        Expression::StructConstruction { fields } => {
            for expr in fields.values() {
                calls(expr, visit);
            }
        }
        Expression::WaitTask {
            timeout: Some(timeout),
            ..
        } => calls(timeout, visit),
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
        | Expression::WaitTask { timeout: None, .. }
        | Expression::Stopping
        | Expression::TimedOut => {}
    }
}

pub(super) fn affected(state: &MemoryState, memory: &str) -> HashSet<String> {
    let mut cleared = HashSet::from([memory.to_string()]);
    loop {
        let before = cleared.len();
        for (name, binding) in &state.memories {
            if binding
                .parent
                .as_ref()
                .is_some_and(|parent| cleared.contains(parent))
            {
                cleared.insert(name.clone());
            }
        }
        if cleared.len() == before {
            return cleared;
        }
    }
}

pub(super) fn invalidate(state: &mut MemoryState, cleared: &HashSet<String>) {
    for name in cleared {
        for (value, dependencies) in &state.variable_memory {
            if dependencies.contains(name) {
                state
                    .invalidated_values
                    .entry(value.clone())
                    .or_default()
                    .insert(name.clone());
            }
        }
        if let Some(binding) = state.memories.get_mut(name) {
            binding.is_cleared = true;
            binding.clear_generation += 1;
        }
    }
}

fn reads_expr(expr: &Expression, name: &str) -> bool {
    match expr {
        Expression::VariableReference(value)
        | Expression::ViewBorrow(value)
        | Expression::EditBorrow(value)
        | Expression::Move(value) => places::root(value) == name,
        Expression::MemberAccess { base, .. } => base == name,
        Expression::Call { name: call, args }
        | Expression::RunTask {
            call_name: call,
            args,
        } => {
            call.split_once('.').is_some_and(|(base, _)| base == name)
                || args.iter().any(|arg| reads_expr(arg, name))
        }
        Expression::BinaryOp { left, right, .. } => {
            reads_expr(left, name)
                || right
                    .as_deref()
                    .is_some_and(|right| reads_expr(right, name))
        }
        Expression::Index { base, index } => reads_expr(base, name) || reads_expr(index, name),
        Expression::ListLiteral(items) => items.iter().any(|item| reads_expr(item, name)),
        Expression::StructConstruction { fields } => {
            fields.values().any(|value| reads_expr(value, name))
        }
        Expression::WaitTask { timeout, .. } => timeout
            .as_deref()
            .is_some_and(|timeout| reads_expr(timeout, name)),
        _ => false,
    }
}

fn reads_statement(stmt: &Statement, name: &str) -> bool {
    let mut reads = false;
    expressions(stmt, &mut |expr| reads |= reads_expr(expr, name));
    let block_reads = |block: &BlockStatement| {
        block
            .statements
            .iter()
            .any(|stmt| reads_statement(stmt, name))
    };
    reads
        || match stmt {
            Statement::FieldAssignment { object, .. } => object == name,
            Statement::IndexAssignment { target, .. } => target == name,
            Statement::ListPush { list_name, .. } => list_name == name,
            Statement::ListPopOnError {
                list_name,
                on_error,
                ..
            } => list_name == name || block_reads(on_error),
            Statement::IfStatement {
                then_block,
                else_block,
                ..
            } => block_reads(then_block) || else_block.as_deref().is_some_and(block_reads),
            Statement::WhenBlock {
                cases, else_block, ..
            } => {
                cases.iter().any(|(_, block)| block_reads(block))
                    || else_block.as_deref().is_some_and(block_reads)
            }
            Statement::WhileLoop { body, .. }
            | Statement::LoopStatement { body, .. }
            | Statement::ForLoop { body, .. }
            | Statement::OnBlock { body, .. } => block_reads(body),
            Statement::PlaceIn { body, on_error, .. } => {
                block_reads(body) || on_error.as_deref().is_some_and(block_reads)
            }
            Statement::VarDecl { on_error, .. } | Statement::MemoryDecl { on_error, .. } => {
                on_error.as_deref().is_some_and(block_reads)
            }
            Statement::DangerCallOnError { on_error, .. }
            | Statement::DangerAssignOnError { on_error, .. } => block_reads(on_error),
            Statement::BlockStatement { statements, .. }
            | Statement::OnErrorBlock { statements, .. } => {
                statements.iter().any(|stmt| reads_statement(stmt, name))
            }
            _ => false,
        }
}

fn may_continue(statements: &[Statement]) -> bool {
    let block = |body: &BlockStatement| may_continue(&body.statements);
    statements.iter().any(|stmt| match stmt {
        Statement::ContinueStatement { .. } => true,
        Statement::IfStatement {
            then_block,
            else_block,
            ..
        } => block(then_block) || else_block.as_deref().is_some_and(block),
        Statement::WhenBlock {
            cases, else_block, ..
        } => cases.iter().any(|(_, body)| block(body)) || else_block.as_deref().is_some_and(block),
        Statement::PlaceIn { body, on_error, .. } => {
            block(body) || on_error.as_deref().is_some_and(block)
        }
        Statement::BlockStatement { statements, .. }
        | Statement::OnErrorBlock { statements, .. } => may_continue(statements),
        Statement::VarDecl { on_error, .. } | Statement::MemoryDecl { on_error, .. } => {
            on_error.as_deref().is_some_and(block)
        }
        Statement::DangerAssignOnError { on_error, .. }
        | Statement::DangerCallOnError { on_error, .. }
        | Statement::ListPopOnError { on_error, .. } => block(on_error),
        // A nested loop's continue does not repeat this iteration.
        _ => false,
    })
}

fn exits_iteration(statements: &[Statement]) -> bool {
    if may_continue(statements) {
        return false;
    }
    statements.iter().any(|stmt| {
        statement_guarantees_termination(stmt)
            || match stmt {
                Statement::BreakStatement { .. } => true,
                Statement::IfStatement {
                    then_block,
                    else_block: Some(other),
                    ..
                } => exits_iteration(&then_block.statements) && exits_iteration(&other.statements),
                Statement::BlockStatement { statements, .. } => exits_iteration(statements),
                _ => false,
            }
    })
}

pub(super) fn check_loop(
    stmt: &Statement,
    original: &MemoryState,
    body_state: &MemoryState,
) -> Result<(), String> {
    let body = match stmt {
        Statement::WhileLoop { body, .. }
        | Statement::LoopStatement { body, .. }
        | Statement::ForLoop { body, .. } => body,
        _ => return Ok(()),
    };
    if exits_iteration(&body.statements) {
        return Ok(());
    }
    let mut values: Vec<_> = original.variable_memory.iter().collect();
    values.sort_by_key(|(name, _)| *name);
    for (name, dependencies) in values {
        let cleared = dependencies.iter().any(|region| {
            body_state
                .memories
                .get(region)
                .map(|binding| binding.clear_generation)
                > original
                    .memories
                    .get(region)
                    .map(|binding| binding.clear_generation)
        });
        if cleared && reads_statement(stmt, name) {
            return Err(err_at_code(
                stmt,
                SEM_MEMORY_LIFETIME,
                format!(
                    "use-after-clear on loop repetition: '{name}' is read by a loop that may clear its memory. Create the value inside each iteration, copy it outside the region, or exit before repeating."
                ),
            ));
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn recovery(
    block: &BlockStatement,
    scope: &mut HashMap<String, ValueType>,
    recovery_state: &mut MemoryState,
    state: &mut MemoryState,
    functions: &HashMap<String, FunctionSig>,
    labels: &HashMap<String, Vec<String>>,
    structs: &HashMap<String, StructInfo>,
    task_context_functions: &HashSet<String>,
    fn_ctx: Option<FnContext>,
    in_loop: bool,
) -> Result<(), String> {
    analyze_block(
        block,
        scope,
        recovery_state,
        functions,
        labels,
        structs,
        task_context_functions,
        fn_ctx,
        in_loop,
    )?;
    if !block_guarantees_termination(block) {
        let original = state.clone();
        merge_resource_lifecycles(state, &[&original, recovery_state], &original);
    }
    Ok(())
}

#[derive(Default)]
struct Evaluation {
    clears: HashSet<String>,
    regions: HashSet<String>,
}

struct Evaluator<'a> {
    stmt: &'a Statement,
    scope: &'a HashMap<String, ValueType>,
    state: &'a MemoryState,
    functions: &'a HashMap<String, FunctionSig>,
    structs: &'a HashMap<String, StructInfo>,
}

impl Evaluator<'_> {
    fn ty(&self, expr: &Expression) -> ValueType {
        match expr {
            Expression::VariableReference(name)
            | Expression::ViewBorrow(name)
            | Expression::EditBorrow(name) => {
                places::lookup(name, self.scope, self.structs).unwrap_or(ValueType::Unknown)
            }
            Expression::Call { name, .. } => {
                resolve_callable(name, self.scope, self.functions, self.structs)
                    .and_then(|(_, sig)| sig.return_type.clone())
                    .unwrap_or(ValueType::Unknown)
            }
            Expression::MemberAccess { base, field } => {
                places::lookup(&format!("{base}.{field}"), self.scope, self.structs)
                    .unwrap_or(ValueType::Unknown)
            }
            Expression::Index { base, .. } => match self.ty(base) {
                ValueType::List(inner) => *inner,
                ValueType::Text => ValueType::Symbol,
                _ => ValueType::Unknown,
            },
            _ => ValueType::Unknown,
        }
    }

    fn conflict(&self, held: &HashSet<String>, clears: &HashSet<String>) -> Result<(), String> {
        if let Some(region) = held.intersection(clears).min() {
            return Err(err_at_code(
                self.stmt,
                SEM_MEMORY_LIFETIME,
                format!(
                    "clear during expression: memory '{region}' backs a value still being read by another argument or operand. Copy the value outside the region before clearing it."
                ),
            ));
        }
        Ok(())
    }

    fn group<'a>(
        &self,
        items: impl IntoIterator<Item = &'a Expression>,
    ) -> Result<Evaluation, String> {
        let mut group = Evaluation::default();
        for expr in items {
            let value = self.eval(expr)?;
            self.conflict(&group.regions, &value.clears)?;
            group.clears.extend(value.clears);
            group.regions.extend(value.regions);
        }
        Ok(group)
    }

    fn eval(&self, expr: &Expression) -> Result<Evaluation, String> {
        let mut result = Evaluation::default();
        match expr {
            Expression::VariableReference(name)
            | Expression::ViewBorrow(name)
            | Expression::EditBorrow(name)
            | Expression::Move(name) => {
                result.regions = self
                    .state
                    .variable_memory
                    .get(places::root(name))
                    .cloned()
                    .unwrap_or_default();
            }
            Expression::MemberAccess { base, .. } => {
                if region_relevant(&self.ty(expr), self.structs) {
                    result.regions = self
                        .state
                        .variable_memory
                        .get(base)
                        .cloned()
                        .unwrap_or_default();
                }
            }
            Expression::Call { name, args } => {
                let arguments = args
                    .iter()
                    .map(|arg| self.eval(arg))
                    .collect::<Result<Vec<_>, _>>()?;
                let mut held = HashSet::new();
                for argument in &arguments {
                    self.conflict(&held, &argument.clears)?;
                    result.clears.extend(argument.clears.iter().cloned());
                    held.extend(argument.regions.iter().cloned());
                }
                if let Some((_, sig)) =
                    resolve_callable(name, self.scope, self.functions, self.structs)
                {
                    let mut clears = HashSet::new();
                    for index in &sig.cleared_memory_params {
                        if let Some(Expression::VariableReference(region)) = args.get(*index) {
                            clears.extend(affected(self.state, region));
                        }
                    }
                    self.conflict(&held, &clears)?;
                    result.clears.extend(clears);
                    for origin in &sig.return_origins {
                        match origin {
                            Origin::Caller => result
                                .regions
                                .extend(self.state.active_memory.iter().cloned()),
                            Origin::Argument(index) => {
                                if let Some(arg) = args.get(*index) {
                                    if sig.param_types.get(*index) == Some(&ValueType::Memory) {
                                        if let Expression::VariableReference(region) = arg {
                                            result.regions.insert(region.clone());
                                        }
                                    } else if let Some(value) = arguments.get(*index) {
                                        result.regions.extend(value.regions.iter().cloned());
                                    }
                                }
                            }
                            Origin::Receiver => {
                                if let Some((base, _)) = name.split_once('.') {
                                    result.regions.extend(
                                        self.state
                                            .variable_memory
                                            .get(base)
                                            .into_iter()
                                            .flatten()
                                            .cloned(),
                                    );
                                }
                            }
                            Origin::Local(_) => {}
                        }
                    }
                }
            }
            Expression::Index { base, index } => {
                let base = self.eval(base)?;
                let index = self.eval(index)?;
                self.conflict(&base.regions, &index.clears)?;
                result.clears = base.clears;
                result.clears.extend(index.clears);
                if region_relevant(&self.ty(expr), self.structs) {
                    result.regions = base.regions;
                }
            }
            Expression::BinaryOp { left, right, .. } => {
                result.clears = self
                    .group(std::iter::once(left.as_ref()).chain(right.as_deref()))?
                    .clears;
            }
            Expression::ListLiteral(items) => {
                result.clears = self.group(items)?.clears;
            }
            Expression::RunTask { args, .. } => {
                result.clears = self.group(args)?.clears;
            }
            Expression::StructConstruction { fields } => {
                let mut fields: Vec<_> = fields.iter().collect();
                fields.sort_by_key(|(name, _)| *name);
                result.clears = self
                    .group(fields.into_iter().map(|(_, value)| value.as_ref()))?
                    .clears;
            }
            Expression::WaitTask {
                timeout: Some(timeout),
                ..
            } => result.clears = self.eval(timeout)?.clears,
            _ => {}
        }
        Ok(result)
    }
}

pub(super) fn apply(
    stmt: &Statement,
    scope: &HashMap<String, ValueType>,
    state: &mut MemoryState,
    functions: &HashMap<String, FunctionSig>,
    structs: &HashMap<String, StructInfo>,
) -> Result<(), String> {
    let evaluator = Evaluator {
        stmt,
        scope,
        state,
        functions,
        structs,
    };
    let mut error = None;
    expressions(stmt, &mut |expr| {
        if error.is_none() {
            error = evaluator.eval(expr).err();
        }
    });
    if let Some(error) = error {
        return Err(error);
    }
    let mut effects = Vec::new();
    expressions(stmt, &mut |expr| {
        calls(expr, &mut |name, args| {
            if let Some((_, sig)) = resolve_callable(name, scope, functions, structs) {
                for index in &sig.cleared_memory_params {
                    if let Some(Expression::VariableReference(region)) = args.get(*index) {
                        effects.push((
                            region.clone(),
                            name.to_string(),
                            args.to_vec(),
                            sig.clone(),
                        ));
                    }
                }
            }
        })
    });
    effects.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
    for (region, name, args, sig) in effects {
        let cleared = affected(state, &region);
        if state
            .active_placements
            .iter()
            .any(|active| cleared.contains(active))
        {
            return Err(err_at_code(
                stmt,
                SEM_MEMORY_LIFETIME,
                format!(
                    "forbidden in-block clear: call '{name}' may clear memory '{region}' while its placement is active. Clear the region after the block."
                ),
            ));
        }
        // Distinct formal capabilities must not hide the same cleared region.
        let aliases = args.iter().enumerate().filter(|(index, arg)| {
            sig.param_types.get(*index) == Some(&ValueType::Memory)
                && matches!(arg, Expression::VariableReference(other) if cleared.contains(other))
        }).count();
        if aliases > 1 {
            return Err(err_at_code(
                stmt,
                SEM_MEMORY_LIFETIME,
                format!(
                    "aliased clear: call '{name}' may clear memory '{region}' also passed as another Memory argument. Use distinct regions."
                ),
            ));
        }
        // Conservative within one expression: even an earlier argument can keep
        // a regional reader alive until a later argument clears its storage.
        invalidate(state, &cleared);
    }
    let receiver = match stmt {
        Statement::FieldAssignment { object, .. } => Some(object.as_str()),
        Statement::IndexAssignment { target, .. } => Some(target.as_str()),
        Statement::ListPush { list_name, .. } | Statement::ListPopOnError { list_name, .. } => {
            Some(list_name.as_str())
        }
        Statement::VarDecl { value, .. } => super::list_pop_receiver(value),
        _ => None,
    };
    if let Some(name) = receiver
        && let Some(region) = cleared_value_memory(state, name)
    {
        return Err(err_at_code(
            stmt,
            SEM_MEMORY_LIFETIME,
            format!("use-after-clear: '{name}' refers to memory '{region}' that was cleared."),
        ));
    }
    Ok(())
}
