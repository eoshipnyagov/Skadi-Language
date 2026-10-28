use super::*;

pub(super) fn reason_type(name: &str) -> Result<ValueType, String> {
    if crate::error_reasons::index(name).is_some() {
        Ok(ValueType::ErrorReason)
    } else {
        Err(sem_err(
            SEM_TYPE_MISMATCH,
            format!("unknown ErrorReason variant '{name}'."),
        ))
    }
}

pub(super) fn validate_names(program: &Program) -> Result<(), String> {
    for statement in &program.statements {
        let name = match statement {
            Statement::StructDecl { name, .. }
            | Statement::LabelDecl { name, .. }
            | Statement::TagDecl { name, .. } => name,
            _ => continue,
        };
        if matches!(name.as_str(), "ErrorInfo" | "ErrorReason") {
            return Err(err_at_code(
                statement,
                SEM_REDECLARATION,
                format!("'{name}' is a standard error type and cannot be redeclared."),
            ));
        }
    }
    Ok(())
}
