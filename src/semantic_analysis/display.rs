use super::*;

pub(super) fn printable_list(ty: &ValueType) -> bool {
    let ValueType::List(element) = ty else {
        return false;
    };
    printable_list(element)
        || is_numeric_type(element)
        || matches!(
            element.as_ref(),
            ValueType::Unknown
                | ValueType::Bool
                | ValueType::Char
                | ValueType::Symbol
                | ValueType::Text
                | ValueType::Path
                | ValueType::Angle
                | ValueType::Duration
                | ValueType::ByteSize
                | ValueType::Vec2
                | ValueType::Vec3
                | ValueType::Vec4
        )
}
