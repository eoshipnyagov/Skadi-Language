use super::*;

pub(super) fn result(
    name: &str,
    builtin: Builtin,
    args: &[ValueType],
) -> Result<ValueType, String> {
    let valid = match builtin {
        Builtin::Lerp => args[0] == args[1] && is_numeric_type(&args[2]),
        Builtin::Rotate => args[0] == ValueType::Vec2 && args[1] == ValueType::Angle,
        Builtin::AngleDelta => args[0] == ValueType::Angle && args[1] == ValueType::Angle,
        Builtin::LerpAngle => {
            args[0] == ValueType::Angle && args[1] == ValueType::Angle && is_numeric_type(&args[2])
        }
        _ => unreachable!(),
    };
    if !valid {
        return Err(sem_err(
            SEM_TYPE_MISMATCH,
            format!(
                "builtin '{name}' has incompatible operands {:?}; angles require Angle and vector endpoints must have the same dimension.",
                args
            ),
        ));
    }
    Ok(match builtin {
        Builtin::Lerp | Builtin::Rotate => args[0].clone(),
        _ => ValueType::Angle,
    })
}
