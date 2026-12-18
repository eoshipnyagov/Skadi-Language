//! Shared literal rendering and checked conversion bounds, extracted unchanged.
use crate::ast_nodes::Expression;

pub(super) fn emit_integer_literal(value: i128) -> String {
    if value == i128::from(i64::MIN) {
        "INT64_MIN".to_string()
    } else if value > i128::from(i64::MAX) {
        format!("UINT64_C({value})")
    } else {
        value.to_string()
    }
}

pub(super) fn signed_integer_literal(expr: &Expression) -> Option<i128> {
    match expr {
        Expression::LiteralInt(value) => Some(*value),
        Expression::BinaryOp {
            op, left, right, ..
        } if op == "neg" => {
            signed_integer_literal(right.as_deref().unwrap_or(left)).and_then(i128::checked_neg)
        }
        _ => None,
    }
}

/// Bounds of the target-configurable `Int`, written inline so programs that never
/// use `as_int` keep their exact generated C.
const INT_MIN_I64_EXPR: &str = "((int64_t)(sizeof(SkInt) == 8 ? (-9223372036854775807LL - 1) : sizeof(SkInt) == 4 ? (-2147483647 - 1) : sizeof(SkInt) == 2 ? -32768 : -128))";
const INT_MAX_I64_EXPR: &str = "((int64_t)(sizeof(SkInt) == 8 ? 9223372036854775807LL : sizeof(SkInt) == 4 ? 2147483647 : sizeof(SkInt) == 2 ? 32767 : 127))";

pub(super) fn integer_conversion_codegen_spec(
    name: &str,
) -> Option<(&'static str, &'static str, &'static str, bool)> {
    match name {
        "as_i8" => Some(("int8_t", "INT8_MIN", "INT8_MAX", false)),
        "as_i16" => Some(("int16_t", "INT16_MIN", "INT16_MAX", false)),
        "as_i32" => Some(("int32_t", "INT32_MIN", "INT32_MAX", false)),
        "as_i64" => Some(("int64_t", "INT64_MIN", "INT64_MAX", false)),
        "as_u8" => Some(("uint8_t", "0", "UINT8_MAX", true)),
        "as_u16" => Some(("uint16_t", "0", "UINT16_MAX", true)),
        "as_u32" => Some(("uint32_t", "0", "UINT32_MAX", true)),
        "as_u64" => Some(("uint64_t", "0", "UINT64_MAX", true)),
        "as_int" => Some(("SkInt", INT_MIN_I64_EXPR, INT_MAX_I64_EXPR, false)),
        _ => None,
    }
}

pub(super) fn float_to_integer_condition(name: &str, target_type: &str, id: usize) -> String {
    let value = format!("sk_convert_value_{id}");
    let range = match name {
        "as_i8" => format!("{value} >= -128.0 && {value} <= 127.0"),
        "as_i16" => format!("{value} >= -32768.0 && {value} <= 32767.0"),
        "as_i32" => {
            format!("{value} >= -2147483648.0 && {value} <= 2147483647.0")
        }
        "as_i64" => format!("{value} >= -9223372036854775808.0 && {value} < 9223372036854775808.0"),
        "as_u8" => format!("{value} >= 0.0 && {value} <= 255.0"),
        "as_u16" => format!("{value} >= 0.0 && {value} <= 65535.0"),
        "as_u32" => format!("{value} >= 0.0 && {value} <= 4294967295.0"),
        "as_u64" => {
            format!("{value} >= 0.0 && {value} < 18446744073709551616.0")
        }
        "as_int" => {
            format!(
                "{value} >= (sizeof(SkInt) == 8 ? -9223372036854775808.0 : sizeof(SkInt) == 4 ? -2147483648.0 : sizeof(SkInt) == 2 ? -32768.0 : -128.0) && {value} < (sizeof(SkInt) == 8 ? 9223372036854775808.0 : sizeof(SkInt) == 4 ? 2147483648.0 : sizeof(SkInt) == 2 ? 32768.0 : 128.0)"
            )
        }
        _ => unreachable!(),
    };
    format!("{value} == {value} && {range} && {value} == (double)({target_type}){value}")
}
