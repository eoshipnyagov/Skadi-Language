//! Range is a loop source, not an allocating List or a first-class value.
use super::*;

pub(super) fn item_type(
    expression: &Expression,
    scope: &HashMap<String, ValueType>,
    memory: &MemoryState,
    functions: &HashMap<String, FunctionSig>,
    structs: &HashMap<String, StructInfo>,
    context: Option<&FnContext>,
) -> Result<Option<ValueType>, String> {
    let Expression::Call { name, args } = expression else {
        return Ok(None);
    };
    if name != "range" {
        return Ok(None);
    }
    if !builtin_accepts_arity(Builtin::Range, args.len()) {
        return Err(sem_err(
            SEM_ARG_COUNT,
            format!(
                "builtin 'range' expects 1, 2 or 3 arguments, got {}.",
                args.len()
            ),
        ));
    }
    let types = args
        .iter()
        .map(|arg| infer_expression_type(arg, scope, memory, functions, structs, context))
        .collect::<Result<Vec<_>, _>>()?;
    let target = args
        .iter()
        .zip(&types)
        .find(|(arg, _)| constant_integer_value(arg).is_none())
        .map(|(_, ty)| ty.clone())
        .unwrap_or(ValueType::Int);
    for (arg, ty) in args.iter().zip(&types) {
        if !is_integer_type(ty)
            || is_unsigned_fixed_integer_type(ty)
            || !can_assign_expression(&target, ty, arg)
        {
            return Err(sem_err(
                SEM_TYPE_MISMATCH,
                format!(
                    "builtin 'range' requires matching signed integer arguments (Int or i8/i16/i32/i64), got {:?}.",
                    types
                ),
            ));
        }
    }
    if args.get(2).and_then(constant_integer_value) == Some(0) {
        return Err(sem_err(
            SEM_BUILTIN_ARG,
            "builtin 'range' step must not be zero.".into(),
        ));
    }
    Ok(Some(target))
}
