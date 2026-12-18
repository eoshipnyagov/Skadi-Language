use super::{BorrowMode, Function, Lowerer, Type};

/// Resolve the list and fields before emitting the native adapter.
pub(super) fn emit_probe_submit(
    lower: &mut Lowerer,
    function: &Function,
    names: &[String],
    instrumented: bool,
) -> Result<String, String> {
    let [canvas, image, commands, count] = names else {
        return Err("Canvas batch probe requires four parameters".into());
    };
    let parameter_types = function
        .params
        .iter()
        .map(|param| {
            Ok((
                lower.parameter_type(param.param_type.as_deref())?,
                param.borrow,
            ))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let [
        (Type::Canvas, BorrowMode::EditMutable),
        (Type::Image, BorrowMode::View),
        (Type::AggregateList(list), BorrowMode::View),
        (Type::Int, BorrowMode::Value),
    ] = parameter_types.as_slice()
    else {
        return Err(
            "Canvas batch probe requires edit Canvas, view Image, view sprite list and Int".into(),
        );
    };
    if function.danger || function.result != Type::Unit {
        return Err("Canvas batch probe requires an infallible function without a result".into());
    }
    let list_type = Type::AggregateList(*list);
    let Some(Type::Record(record)) = lower.element(list_type) else {
        return Err("Canvas batch probe requires a list of sprite records".into());
    };
    let fields = &lower.records[record].fields;
    for (field, ty) in [
        ("source", Type::Rect),
        ("destination", Type::Rect),
        ("angle", Type::Angle),
        ("pivot", Type::Vec2),
        ("filter", Type::ImageFilter),
    ] {
        if !fields
            .iter()
            .any(|(name, actual)| name == field && *actual == ty)
        {
            return Err(format!(
                "Canvas batch probe sprite record has missing or invalid field '{field}'"
            ));
        }
    }
    let list_type = list_type.c();
    lower.write(format!(
        r#"static SkImageDrawCommand batch_probe_read(const void *context, size_t i) {{
    const {list_type} *list = context;
    return (SkImageDrawCommand){{list->data[i].source, list->data[i].destination,
        list->data[i].angle, list->data[i].pivot, list->data[i].filter}};
}}"#
    ));
    if instrumented {
        Ok(format!(
            "BATCH_PROBE_SUBMIT({canvas}, {image}, {commands}, {count});"
        ))
    } else {
        Ok(format!(
            "sk_unicode_canvas_submit_image_list({canvas}, {image}, {commands}, {commands}->length, {count}, batch_probe_read);"
        ))
    }
}
