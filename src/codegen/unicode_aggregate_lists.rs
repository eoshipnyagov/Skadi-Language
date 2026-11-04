//! Per-program container types and transactional ownership for aggregate elements.
use super::unicode_lowering::{Record, Type};

pub(super) fn parse(
    name: Option<&str>,
    records: &[Record],
    nominals: &[super::unicode_nominals::Nominal],
    elements: &mut Vec<Type>,
) -> Result<Type, String> {
    if let Ok(ty) = Type::parse(name) {
        return Ok(ty);
    }
    if let Some(inner) = name.and_then(|name| name.strip_suffix(" List")) {
        let element = parse(Some(inner), records, nominals, elements)?;
        return list_of(element, elements);
    }
    if let Some(id) = nominals.iter().position(|nominal| {
        Some(nominal.name.as_str()) == name.map(|name| name.rsplit('.').next().unwrap_or(name))
    }) {
        return Ok(Type::Nominal(id));
    }
    records
        .iter()
        .position(|record| {
            Some(record.name.as_str()) == name.map(|name| name.rsplit('.').next().unwrap_or(name))
        })
        .map(|id| {
            if records[id].resource {
                Type::ExternalResource(id)
            } else if records[id].external {
                Type::ExternalRecord(id)
            } else {
                Type::Record(id)
            }
        })
        .ok_or_else(|| format!("unsupported type '{}'", name.unwrap_or("void")))
}

pub(super) fn list_of(element: Type, elements: &mut Vec<Type>) -> Result<Type, String> {
    if let Type::ExternalRecord(id) = element {
        return Ok(Type::ExternalRecordList(id));
    }
    if let Type::Nominal(id) = element {
        return Ok(Type::NominalList(id));
    }
    if element == Type::Text {
        return Ok(Type::TextList);
    }
    if element == Type::Path {
        return Ok(Type::PathList);
    }
    if let Some(id) = super::unicode_pod_lists::ELEMENTS
        .iter()
        .position(|ty| *ty == element)
    {
        return Ok(Type::PodList(id));
    }
    if !element.managed() {
        return Err("unsupported List element type".into());
    }
    let index = if let Some(index) = elements.iter().position(|ty| *ty == element) {
        index
    } else {
        elements.push(element);
        elements.len() - 1
    };
    Ok(Type::AggregateList(index))
}

pub(super) fn declarations(elements: &[Type]) -> String {
    let mut out = String::new();
    for (id, element) in elements.iter().enumerate() {
        let ty = Type::AggregateList(id);
        let c = ty.c();
        let e = element.c();
        out.push_str(&format!(
            "typedef struct {{ {e} *data; size_t length, capacity; SkMemoryRegion *region; }} {c};\n"
        ));
        out.push_str(&format!(
            "static {c} {}(SkMemoryRegion *);\nstatic void {}({c} *);\n",
            ty.helper("empty"),
            ty.helper("drop")
        ));
        for op in [
            "reserve",
            "push",
            "push_take",
            "set",
            "set_take",
            "pop",
            "copy",
            "take",
        ] {
            let args = match op {
                "reserve" => "size_t".into(),
                "push" => format!("const {e} *"),
                "push_take" => format!("{e} *"),
                "set" => format!("size_t, const {e} *"),
                "set_take" => format!("size_t, {e} *"),
                "pop" => format!("{e} *"),
                "copy" => format!("const {c} *"),
                "take" => format!("{c} *"),
                _ => unreachable!(),
            };
            out.push_str(&format!(
                "static bool {}({c} *, {args}, SkUnicodeTextError *);\n",
                ty.helper(op)
            ));
        }
    }
    out
}

pub(super) fn emit(elements: &[Type]) -> String {
    let mut out = String::new();
    for (id, element) in elements.iter().enumerate() {
        let ty = Type::AggregateList(id);
        let c = ty.c();
        let e = element.c();
        let p = ty.helper("");
        let drop = element.helper("drop");
        let copy = element.helper(if matches!(element, Type::Record(_)) {
            "copy_fresh"
        } else {
            "copy"
        });
        let take = element.helper("take");
        let take_fresh = element.helper(if matches!(element, Type::Record(_)) {
            "take_fresh"
        } else {
            "take"
        });
        let fresh_init = element.declare_empty("fresh", "list->region");
        let pop_init = element.declare_empty(
            "fresh",
            if matches!(element, Type::Record(_)) {
                "target->__sku_region"
            } else {
                "target->region"
            },
        );
        let slot_init = element.reset_empty("fresh.data[i]", "fresh.region");
        let tail = if matches!(element, Type::Record(_)) {
            ""
        } else {
            ",error"
        };
        out.push_str(&format!(r#"
static {c} {p}empty(SkMemoryRegion *region) {{ return ({c}){{NULL,0,0,region}}; }}
static void {p}drop({c} *list) {{
    /* Regional children share the allocator; their backing may already be cleared. */
    if (!list->region) {{
        for (size_t i = list->length; i; --i) {drop}(&list->data[i-1]);
        sk_unicode_memory_release(NULL,list->data);
    }}
    list->data = NULL; list->length = 0; list->capacity = 0;
}}
static bool {p}reserve({c} *list, size_t wanted, SkUnicodeTextError *error) {{
    if (sk_mem_failed(list->region)) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
    if (wanted > sk_unicode_profile_limit(SIZE_MAX)) return sk_unicode_text_error(error,SK_UNICODE_TEXT_LENGTH_LIMIT,0);
    if (wanted <= list->capacity) return true;
    size_t maximum = SIZE_MAX/sizeof(*list->data);
    if (wanted > maximum) return sk_unicode_text_error(error,SK_UNICODE_TEXT_SIZE_OVERFLOW,0);
    size_t capacity = list->capacity ? list->capacity : 4;
    while (capacity < wanted) {{ if (capacity > maximum/2) {{ capacity = wanted; break; }} capacity *= 2; }}
    if (capacity > maximum) capacity = wanted;
    {e} *data = sk_unicode_memory_allocate(list->region,capacity*sizeof(*data));
    if (!data) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
    if (list->length) memcpy(data,list->data,list->length*sizeof(*data));
    sk_unicode_memory_release(list->region,list->data);
    list->data = data; list->capacity = capacity;
    return true;
}}
static bool {p}push({c} *list, const {e} *source, SkUnicodeTextError *error) {{
    if (list->length >= sk_unicode_profile_limit(SIZE_MAX)) return sk_unicode_text_error(error,SK_UNICODE_TEXT_LENGTH_LIMIT,0);
    {fresh_init}
    if (!{copy}(&fresh,source{tail})) return false;
    if (!{p}reserve(list,list->length+1,error)) {{ {drop}(&fresh); return false; }}
    list->data[list->length++] = fresh;
    return true;
}}
static bool {p}set({c} *list, size_t index, const {e} *source, SkUnicodeTextError *error) {{
    if (index >= list->length) return sk_unicode_text_error(error,SK_UNICODE_TEXT_BOUNDS,0);
    {fresh_init}
    if (!{copy}(&fresh,source{tail})) return false;
    {drop}(&list->data[index]); list->data[index] = fresh;
    return true;
}}
static bool {p}set_take({c} *list, size_t index, {e} *source, SkUnicodeTextError *error) {{
    if (index >= list->length) return sk_unicode_text_error(error,SK_UNICODE_TEXT_BOUNDS,0);
    /* Only a fresh owning temporary is passed here by source lowering. */
    {fresh_init}
    if (!{take_fresh}(&fresh,source{tail})) return false;
    {drop}(&list->data[index]); list->data[index] = fresh;
    return true;
}}
static bool {p}push_take({c} *list, {e} *source, SkUnicodeTextError *error) {{
    if (list->length >= sk_unicode_profile_limit(SIZE_MAX)) return sk_unicode_text_error(error,SK_UNICODE_TEXT_LENGTH_LIMIT,0);
    {fresh_init}
    if (!{take_fresh}(&fresh,source{tail})) return false;
    if (!{p}reserve(list,list->length+1,error)) {{ {drop}(&fresh); return false; }}
    list->data[list->length++] = fresh;
    return true;
}}
static bool {p}pop({c} *list, {e} *target, SkUnicodeTextError *error) {{
    if (!list->length) return sk_unicode_text_error(error,SK_UNICODE_TEXT_BOUNDS,0);
    /* The destination can own this list, e.g. tree = tree.children.pop(). */
    {pop_init}
    if (!{take_fresh}(&fresh,&list->data[list->length-1]{tail})) {{ {drop}(&fresh); return false; }}
    --list->length;
    bool success = {take}(target,&fresh{tail});
    {drop}(&fresh);
    return success;
}}
static bool {p}copy({c} *target, const {c} *source, SkUnicodeTextError *error) {{
    if (target == source) return true;
    {c} fresh = {p}empty(target->region);
    if (!{p}reserve(&fresh,source->length,error)) return false;
    for (size_t i = 0; i < source->length; ++i) {{
        {slot_init}
        if (!{copy}(&fresh.data[i],&source->data[i]{tail})) {{
            {drop}(&fresh.data[i]); {p}drop(&fresh); return false;
        }}
        ++fresh.length;
    }}
    {p}drop(target); *target = fresh;
    return true;
}}
static bool {p}take({c} *target, {c} *source, SkUnicodeTextError *error) {{
    if (sk_mem_failed(target->region)) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
    if (target == source) return true;
    if (target->region == source->region) {{
        {p}drop(target); *target = *source; *source = {p}empty(source->region); return true;
    }}
    if (!{p}copy(target,source,error)) return false;
    {p}drop(source); return true;
}}
"#));
    }
    out
}
