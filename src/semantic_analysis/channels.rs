use super::*;

// Checked assignment and declaration share validation, but differ in whether
// their handler may continue without a successfully initialized destination.
#[allow(clippy::too_many_arguments)]
pub(super) fn checked_receive(
    stmt: &Statement,
    name: &str,
    args: &[Expression],
    scope: &HashMap<String, ValueType>,
    memory: &MemoryState,
    functions: &HashMap<String, FunctionSig>,
    structs: &HashMap<String, StructInfo>,
    context: Option<&FnContext>,
) -> Result<Option<(ValueType, bool)>, String> {
    let Some((channel, method @ ("receive" | "receive_for"))) = name.split_once('.') else {
        return Ok(None);
    };
    let Some(element) = memory.channels.get(channel).cloned() else {
        return Ok(None);
    };
    require_owned_resource(memory, channel)?;
    let timed = method == "receive_for";
    let expected = usize::from(timed);
    if args.len() != expected {
        return Err(err_at_code(
            stmt,
            SEM_CHANNEL_RULE,
            format!(
                "Channel.{method} expects {expected} argument(s), got {}.",
                args.len()
            ),
        ));
    }
    if timed {
        let timeout = infer_expression_type(&args[0], scope, memory, functions, structs, context)?;
        if timeout != ValueType::Duration {
            return Err(err_at_code(
                stmt,
                SEM_CHANNEL_RULE,
                format!("Channel.receive_for expects Duration, got {:?}.", timeout),
            ));
        }
    }
    Ok(Some((element, timed)))
}
