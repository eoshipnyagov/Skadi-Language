use super::*;

pub(super) fn root(path: &str) -> &str {
    path.split('.').next().unwrap_or(path)
}

pub(super) fn expression(path: &str) -> Expression {
    if let Some((base, field)) = path.split_once('.') {
        Expression::MemberAccess {
            base: base.to_string(),
            field: field.to_string(),
        }
    } else {
        Expression::VariableReference(path.to_string())
    }
}

pub(super) fn target_type(
    path: &str,
    scope: &HashMap<String, ValueType>,
    state: &MemoryState,
    functions: &HashMap<String, FunctionSig>,
    structs: &HashMap<String, StructInfo>,
    context: Option<&FnContext>,
) -> Result<ValueType, String> {
    if path.contains('.') {
        infer_expression_type(&expression(path), scope, state, functions, structs, context)
    } else {
        scope.get(path).cloned().ok_or_else(|| {
            sem_err(
                SEM_USE_BEFORE_DEF,
                format!("use-before-definition: '{path}' is not defined in current scope."),
            )
        })
    }
}

pub(super) fn field_type(
    mut ty: ValueType,
    fields: &str,
    base: &str,
    structs: &HashMap<String, StructInfo>,
) -> Result<ValueType, String> {
    for (index, field) in fields.split('.').enumerate() {
        ty = match (&ty, field) {
            (ValueType::Window, "input") => ValueType::Input,
            (ValueType::Input, "mouse") => ValueType::MouseInput,
            (ValueType::MouseInput, "position" | "delta") => ValueType::Vec2,
            (ValueType::MouseInput, "wheel") => ValueType::Float,
            (ValueType::ButtonState, "down" | "pressed" | "released") => ValueType::Bool,
            (ValueType::Vec2, "x" | "y")
            | (ValueType::Vec3, "x" | "y" | "z")
            | (ValueType::Vec4, "x" | "y" | "z" | "w")
            | (ValueType::Rect, "x" | "y" | "width" | "height") => ValueType::Float,
            (ValueType::Struct(owner), _) => {
                let info = structs.get(owner).ok_or_else(|| {
                    sem_err(SEM_TYPE_MISMATCH, format!("unknown struct type '{owner}'."))
                })?;
                let value = info.fields.get(field).ok_or_else(|| {
                    sem_err(
                        SEM_TYPE_MISMATCH,
                        format!("unknown field '{owner}.{field}'."),
                    )
                })?;
                if info.hidden_fields.contains(field) && !(base == "my" && index == 0) {
                    return Err(sem_err(
                        SEM_INVALID_CONTEXT,
                        format!(
                            "field '{owner}.{field}' is hidden; access it via methods of '{owner}'."
                        ),
                    ));
                }
                value.clone()
            }
            _ => {
                return Err(sem_err(
                    SEM_TYPE_MISMATCH,
                    format!("unknown field '{:?}.{field}'.", ty),
                ));
            }
        };
    }
    Ok(ty)
}

// Signature/provenance inference needs the type without performing a second
// permission check; actual accesses always go through infer_expression_type.
pub(super) fn lookup(
    path: &str,
    scope: &HashMap<String, ValueType>,
    structs: &HashMap<String, StructInfo>,
) -> Option<ValueType> {
    let mut parts = path.split('.');
    let mut ty = scope.get(parts.next()?)?.clone();
    for part in parts {
        ty = match ty {
            ValueType::Struct(name) => structs.get(&name)?.fields.get(part)?.clone(),
            _ => return None,
        };
    }
    Some(ty)
}
