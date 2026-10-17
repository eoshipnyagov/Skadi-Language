use super::*;

pub(super) fn validate(program: &Program) -> Result<(), String> {
    let Some(main) = program
        .statements
        .iter()
        .find(|stmt| matches!(stmt, Statement::FunctionDef { name, .. } if name == "main"))
    else {
        return Ok(());
    };
    if let Statement::FunctionDef {
        params,
        returns,
        is_danger,
        is_external,
        ..
    } = main
        && (!params.is_empty()
            || *is_danger
            || *is_external
            || returns.as_deref().is_some_and(|ty| ty != "Int"))
    {
        return Err(err_at_code(main, SEM_INVALID_CONTEXT, "entrypoint 'main' must have no parameters, must not be danger/external, and may return only Int or no value.".into()));
    }
    for stmt in &program.statements {
        if !matches!(
            stmt,
            Statement::FunctionDef { .. }
                | Statement::StructDecl { .. }
                | Statement::LabelDecl { .. }
                | Statement::TagDecl { .. }
        ) {
            return Err(err_at_code(stmt, SEM_INVALID_CONTEXT, "top-level executable code cannot be mixed with entrypoint 'main'; move this statement or initializer into 'main', or remove 'main' to use script mode.".into()));
        }
    }
    Ok(())
}

pub(super) fn reject_call(
    name: &str,
    scope: &HashMap<String, ValueType>,
    functions: &HashMap<String, FunctionSig>,
    structs: &HashMap<String, StructInfo>,
) -> Result<(), String> {
    if resolve_callable(name, scope, functions, structs)
        .is_some_and(|(resolved, _)| resolved == "main")
    {
        return Err(sem_err(SEM_INVALID_CONTEXT, "entrypoint 'main' cannot be called explicitly or started as a task; it runs automatically once. Move reusable logic into an ordinary function.".into()));
    }
    Ok(())
}
