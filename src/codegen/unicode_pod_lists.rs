//! Typed POD List storage adapts the Unicode container ABI without string payload ownership.
use super::unicode_lowering::{TaskValue, Type, numbers::Integer};

pub(super) const ELEMENTS: &[Type] = &[
    Type::Int,
    Type::Bool,
    Type::Float,
    Type::F64,
    Type::Angle,
    Type::Fixed(Integer::I8),
    Type::Fixed(Integer::I16),
    Type::Fixed(Integer::I32),
    Type::Fixed(Integer::I64),
    Type::Fixed(Integer::U8),
    Type::Fixed(Integer::U16),
    Type::Fixed(Integer::U32),
    Type::Fixed(Integer::U64),
    Type::Time,
    Type::Duration,
    Type::ByteSize,
    Type::Vec2,
    Type::Vec3,
    Type::Vec4,
    Type::Symbol,
    Type::Char,
    Type::Color,
    Type::Rect,
    Type::FileMode,
    Type::Input,
    Type::MouseInput,
    Type::ButtonState,
    Type::Key,
    Type::MouseButton,
    Type::ImageFilter,
];
pub(super) fn suffix(value: TaskValue) -> String {
    match value {
        TaskValue::Int => "int",
        TaskValue::Bool => "bool",
        TaskValue::Float => "float",
        TaskValue::F64 => "f64",
        TaskValue::Angle => "angle",
        TaskValue::Fixed(kind) => return kind.suffix().into(),
        TaskValue::Time => "time",
        TaskValue::Duration => "duration",
        TaskValue::ByteSize => "bytesize",
        TaskValue::Vec2 => "vec2",
        TaskValue::Vec3 => "vec3",
        TaskValue::Vec4 => "vec4",
        TaskValue::Symbol => "symbol",
        TaskValue::Char => "char",
        TaskValue::Color => "color",
        TaskValue::Rect => "rect",
        TaskValue::FileMode => "filemode",
        TaskValue::Input => "input",
        TaskValue::MouseInput => "mouse_input",
        TaskValue::ButtonState => "button_state",
        TaskValue::Key => "key",
        TaskValue::MouseButton => "mouse_button",
        TaskValue::ImageFilter => "image_filter",
        _ => unreachable!("non-POD List element"),
    }
    .into()
}
pub(super) fn suffix_for(index: usize) -> String {
    suffix(TaskValue::from_type(ELEMENTS[index]).unwrap())
}
pub(super) fn emit(elements: &[usize]) -> String {
    let mut out = emit_named(
        &elements
            .iter()
            .map(|element| (suffix_for(*element), ELEMENTS[*element]))
            .collect::<Vec<_>>(),
    );
    if elements
        .iter()
        .any(|element| ELEMENTS[*element] == Type::Fixed(Integer::U8))
    {
        out.push_str(include_str!("unicode_text_bytes.c"));
    }
    out
}
pub(super) fn emit_named(elements: &[(String, Type)]) -> String {
    let mut out = String::new();
    for (suffix, element) in elements {
        let c = element.c();
        out.push_str(&format!(r#"
typedef struct {{ {c} *data; size_t length, capacity; SkMemoryRegion *region; }} SkUnicodePodList_{suffix};
static SkUnicodePodList_{suffix} sk_unicode_pod_list_{suffix}_empty(SkMemoryRegion *region) {{
    return (SkUnicodePodList_{suffix}){{NULL,0,0,region}};
}}
static void sk_unicode_pod_list_{suffix}_drop(SkUnicodePodList_{suffix} *list) {{
    sk_unicode_memory_release(list->region,list->data);
    list->data = NULL; list->length = 0; list->capacity = 0;
}}
static bool sk_unicode_pod_list_{suffix}_reserve(SkUnicodePodList_{suffix} *list, size_t wanted, SkUnicodeTextError *error) {{
    if (sk_mem_failed(list->region)) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
    if (wanted > sk_unicode_profile_limit(SIZE_MAX)) return sk_unicode_text_error(error,SK_UNICODE_TEXT_LENGTH_LIMIT,0);
    if (wanted <= list->capacity) return true;
    size_t maximum = SIZE_MAX/sizeof(*list->data);
    if (wanted > maximum) return sk_unicode_text_error(error,SK_UNICODE_TEXT_SIZE_OVERFLOW,0);
    size_t capacity = list->capacity ? list->capacity : 4;
    while (capacity < wanted) {{ if (capacity > maximum/2) {{ capacity = wanted; break; }} capacity *= 2; }}
    if (capacity > maximum) capacity = wanted;
    {c} *data = sk_unicode_memory_allocate(list->region,capacity*sizeof(*data));
    if (!data) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
    if (list->length) memcpy(data,list->data,list->length*sizeof(*data));
    sk_unicode_memory_release(list->region,list->data);
    list->data = data; list->capacity = capacity;
    return true;
}}
static bool sk_unicode_pod_list_{suffix}_push(SkUnicodePodList_{suffix} *list, const {c} *source, SkUnicodeTextError *error) {{
    if (list->length >= sk_unicode_profile_limit(SIZE_MAX)) return sk_unicode_text_error(error,SK_UNICODE_TEXT_LENGTH_LIMIT,0);
    {c} value = *source;
    if (!sk_unicode_pod_list_{suffix}_reserve(list,list->length+1,error)) return false;
    list->data[list->length++] = value;
    return true;
}}
static bool sk_unicode_pod_list_{suffix}_set(SkUnicodePodList_{suffix} *list, size_t index, const {c} *source, SkUnicodeTextError *error) {{
    if (index >= list->length) return sk_unicode_text_error(error,SK_UNICODE_TEXT_BOUNDS,0);
    list->data[index] = *source;
    return true;
}}
static bool sk_unicode_pod_list_{suffix}_pop(SkUnicodePodList_{suffix} *list, {c} *out, SkUnicodeTextError *error) {{
    if (!list->length) return sk_unicode_text_error(error,SK_UNICODE_TEXT_BOUNDS,0);
    *out = list->data[--list->length];
    return true;
}}
static bool sk_unicode_pod_list_{suffix}_copy(SkUnicodePodList_{suffix} *target, const SkUnicodePodList_{suffix} *source, SkUnicodeTextError *error) {{
    if (target == source) return true;
    SkUnicodePodList_{suffix} fresh = sk_unicode_pod_list_{suffix}_empty(target->region);
    if (!sk_unicode_pod_list_{suffix}_reserve(&fresh,source->length,error)) return false;
    if (source->length) memcpy(fresh.data,source->data,source->length*sizeof(*fresh.data));
    fresh.length = source->length;
    sk_unicode_pod_list_{suffix}_drop(target); *target = fresh;
    return true;
}}
static bool sk_unicode_pod_list_{suffix}_take(SkUnicodePodList_{suffix} *target, SkUnicodePodList_{suffix} *source, SkUnicodeTextError *error) {{
    if (sk_mem_failed(target->region)) return sk_unicode_text_error(error,SK_UNICODE_TEXT_NO_MEMORY,0);
    if (target == source) return true;
    if (target->region == source->region) {{
        sk_unicode_pod_list_{suffix}_drop(target); *target = *source; *source = sk_unicode_pod_list_{suffix}_empty(source->region);
        return true;
    }}
    if (!sk_unicode_pod_list_{suffix}_copy(target,source,error)) return false;
    sk_unicode_pod_list_{suffix}_drop(source);
    return true;
}}
"#));
    }
    out
}
