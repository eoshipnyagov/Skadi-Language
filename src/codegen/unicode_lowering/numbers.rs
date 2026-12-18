//! Numeric AST adapters over the existing, shared C runtime.
use super::*;
use crate::codegen::numeric_support::{
    float_to_integer_condition, integer_conversion_codegen_spec,
};

pub(super) fn floating_literal(expression: &Expression) -> bool {
    match expression {
        Expression::LiteralFloat(_) => true,
        Expression::BinaryOp {
            op, left, right, ..
        } if op == "neg" => floating_literal(right.as_deref().unwrap_or(left)),
        _ => false,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::codegen) enum Integer {
    I8,
    I16,
    I32,
    I64,
    U8,
    U16,
    U32,
    U64,
}
impl Integer {
    pub(super) fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "i8" => Self::I8,
            "i16" => Self::I16,
            "i32" => Self::I32,
            "i64" => Self::I64,
            "u8" => Self::U8,
            "u16" => Self::U16,
            "u32" => Self::U32,
            "u64" => Self::U64,
            _ => return None,
        })
    }
    pub(in crate::codegen) fn suffix(self) -> &'static str {
        match self {
            Self::I8 => "i8",
            Self::I16 => "i16",
            Self::I32 => "i32",
            Self::I64 => "i64",
            Self::U8 => "u8",
            Self::U16 => "u16",
            Self::U32 => "u32",
            Self::U64 => "u64",
        }
    }
    pub(super) fn unsigned(self) -> bool {
        matches!(self, Self::U8 | Self::U16 | Self::U32 | Self::U64)
    }
    pub(super) fn fits(self, value: i128) -> bool {
        let bits = self.suffix()[1..].parse::<u32>().unwrap();
        if self.unsigned() {
            value >= 0 && value < (1_i128 << bits)
        } else {
            value >= -(1_i128 << (bits - 1)) && value < (1_i128 << (bits - 1))
        }
    }
    pub(super) fn c(self) -> String {
        format!(
            "{}int{}_t",
            if self.unsigned() { "u" } else { "" },
            &self.suffix()[1..]
        )
    }
}
impl Type {
    pub(super) fn fits_literal(self, expression: &Expression) -> bool {
        matches!(self, Self::Fixed(kind) if crate::codegen::numeric_support::signed_integer_literal(expression).is_some_and(|value| kind.fits(value)))
    }
    pub(super) fn integer(self) -> bool {
        matches!(self, Self::Int | Self::Fixed(_))
    }
    fn numeric(self) -> bool {
        self.integer() || matches!(self, Self::Float | Self::F64)
    }
    fn floating(self) -> bool {
        matches!(self, Self::Float | Self::F64)
    }
    fn unsigned(self) -> bool {
        matches!(self, Self::Fixed(kind) if kind.unsigned())
    }
    pub(super) fn numeric_unsigned(self) -> bool {
        self.unsigned()
    }
    pub(super) fn numeric_suffix(self) -> &'static str {
        match self {
            Self::Int => "int",
            Self::Fixed(kind) => kind.suffix(),
            Self::F64 => "f64",
            _ => "float",
        }
    }
}
impl Lowerer {
    pub(super) fn numeric_hint(&self, expr: &Expression) -> Option<Type> {
        match expr {
            Expression::Index { base, .. } => {
                self.numeric_hint(base).and_then(|ty| self.element(ty))
            }
            Expression::BinaryOp { left, right, .. }
                if self.numeric_hint(left).is_some_and(Type::vector)
                    || right
                        .as_deref()
                        .and_then(|value| self.numeric_hint(value))
                        .is_some_and(Type::vector) =>
            {
                self.numeric_hint(left)
                    .filter(|ty| ty.vector())
                    .or_else(|| right.as_deref().and_then(|value| self.numeric_hint(value)))
            }
            Expression::VariableReference(name) => self.variable(name).ok().map(|value| value.ty),
            Expression::MemberAccess { base, field } => {
                self.member(base, field).ok().map(|value| value.ty)
            }
            Expression::Call { name, args } => {
                if name == "as_int" {
                    return Some(Type::Int);
                }
                if let Some((_, _, _, _)) = integer_conversion_codegen_spec(name) {
                    return Integer::parse(&name[3..]).map(Type::Fixed);
                }
                if name == "as_f64" {
                    return Some(Type::F64);
                }
                if let Ok((function, _)) = self.callable(name) {
                    return Some(function.result);
                }
                if (name.starts_with("bit_") || name.starts_with("wrapping_"))
                    && crate::builtins::is_builtin(name)
                {
                    return if name == "bit_is_set" {
                        Some(Type::Bool)
                    } else {
                        args.iter().find_map(|arg| {
                            self.numeric_hint(arg)
                                .filter(|ty| matches!(ty, Type::Fixed(_)))
                        })
                    };
                }
                match name.as_str() {
                    "rotate" => Some(Type::Vec2),
                    "angle_delta" | "lerp_angle" => Some(Type::Angle),
                    "duration_from_seconds" => Some(Type::Duration),
                    "lerp"
                        if args
                            .first()
                            .and_then(|arg| self.numeric_hint(arg))
                            .is_some_and(Type::vector) =>
                    {
                        self.numeric_hint(&args[0])
                    }
                    "as_f32" | "sin" | "cos" | "tan" | "rad_to_deg" | "as_radians"
                    | "as_degrees" => Some(Type::Float),
                    "asin" | "acos" | "atan" | "atan2" | "deg_to_rad" | "normalize_angle" => {
                        Some(Type::Angle)
                    }
                    "is_nan" | "is_finite" | "is_infinite" => Some(Type::Bool),
                    "abs" | "min" | "max" | "clamp" | "sign" | "floor" | "ceil" | "round"
                    | "trunc" | "fract" | "lerp" | "inverse_lerp" | "remap" | "smoothstep"
                    | "sqrt" | "root" => {
                        let types = args
                            .iter()
                            .map(|arg| match arg {
                                Expression::LiteralInt(_) => Some(Type::Int),
                                Expression::LiteralFloat(_) => Some(Type::Float),
                                _ => self.numeric_hint(arg),
                            })
                            .collect::<Option<Vec<_>>>()?;
                        if types.contains(&Type::F64) {
                            Some(Type::F64)
                        } else if types.iter().all(|ty| ty.integer())
                            && matches!(name.as_str(), "abs" | "min" | "max" | "clamp" | "sign")
                        {
                            Some(if types.iter().all(|ty| *ty == types[0]) {
                                types[0]
                            } else {
                                Type::Int
                            })
                        } else {
                            Some(Type::Float)
                        }
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }
    pub(super) fn numeric_coerce(&mut self, value: Value, expected: Option<Type>) -> Value {
        if let Some(ty) = expected
            && ty != value.ty
            && value.ty.numeric()
            && (ty == Type::F64 || ty == Type::Float && value.ty.integer())
        {
            return self.scalar(ty, format!("(({}){})", ty.c(), value.code));
        }
        value
    }
    pub(super) fn numeric_constant(&mut self, name: &str) -> Option<Value> {
        let code = match name {
            "PI" => "((float)M_PI)",
            "TAU" => "(2.0f*(float)M_PI)",
            "E" => "((float)M_E)",
            "EPSILON" => "FLT_EPSILON",
            _ => return None,
        };
        self.needs_math = true;
        Some(self.scalar(Type::Float, code.into()))
    }
    pub(super) fn numeric_unary(
        &mut self,
        op: &str,
        value: &Value,
    ) -> Result<Option<Value>, String> {
        let (ty, code) = match op {
            "not" if value.ty.integer() => (Type::Bool, format!("!{}", value.code)),
            "neg" if value.ty.integer() => {
                if value.ty.unsigned() {
                    return Err(self.error("unsigned negation"));
                }
                (
                    value.ty,
                    format!("sk_num_neg_{}({})", value.ty.numeric_suffix(), value.code),
                )
            }
            "neg" if value.ty.floating() || value.ty == Type::Angle => {
                (value.ty, format!("-{}", value.code))
            }
            "neg" if matches!(value.ty, Type::Duration | Type::ByteSize) => {
                (value.ty, format!("sk_num_neg_i64({})", value.code))
            }
            _ => return Ok(None),
        };
        Ok(Some(self.scalar(ty, code)))
    }
    pub(super) fn numeric_binary(
        &mut self,
        op: &str,
        left: &Value,
        right: &Value,
    ) -> Result<Option<Value>, String> {
        let compare = matches!(op, "==" | "!=" | "<" | ">" | "<=" | ">=");
        if op == "xor"
            && (left.ty == Type::Bool || left.ty.integer())
            && (right.ty == Type::Bool || right.ty.integer())
        {
            return Ok(Some(self.scalar(
                Type::Bool,
                format!("(!!{}) != (!!{})", left.code, right.code),
            )));
        }
        if left.ty == Type::Angle || right.ty == Type::Angle {
            let ty = if compare {
                Type::Bool
            } else if op == "/" && left.ty == right.ty {
                Type::Float
            } else {
                Type::Angle
            };
            return Ok(Some(
                self.scalar(ty, format!("{} {op} {}", left.code, right.code)),
            ));
        }
        if !left.ty.numeric() || !right.ty.numeric() {
            return Ok(None);
        }
        if matches!(op, "xor" | "and" | "or") {
            let symbol = match op {
                "xor" => "!=",
                "and" => "&&",
                _ => "||",
            };
            return Ok(Some(self.scalar(
                Type::Bool,
                format!("(!!{}) {symbol} (!!{})", left.code, right.code),
            )));
        }
        let float = left.ty.floating() || right.ty.floating();
        let ty = if left.ty == Type::F64 || right.ty == Type::F64 {
            Type::F64
        } else if float {
            Type::Float
        } else {
            left.ty
        };
        let a = &left.code;
        let b = &right.code;
        let code = if compare {
            if !float && left.ty.unsigned() != right.ty.unsigned() {
                let negative = if left.ty.unsigned() { b } else { a };
                let negative_result = if left.ty.unsigned() {
                    matches!(op, ">" | ">=" | "!=")
                } else {
                    matches!(op, "<" | "<=" | "!=")
                };
                format!(
                    "({negative} < 0 ? {} : ((uint64_t){a}) {op} ((uint64_t){b}))",
                    negative_result
                )
            } else {
                format!(
                    "(({ct}){a}) {op} (({ct}){b})",
                    ct = if !float {
                        if left.ty.unsigned() {
                            "uint64_t".into()
                        } else {
                            "int64_t".into()
                        }
                    } else {
                        ty.c()
                    }
                )
            }
        } else if float {
            let suffix = if ty == Type::F64 { "" } else { "f" };
            match op {
                "+" | "-" | "*" | "/" | "div" => format!(
                    "(({ct}){a}) {} (({ct}){b})",
                    if op == "div" { "/" } else { op },
                    ct = ty.c()
                ),
                "%" | "mod" => format!("fmod{suffix}({a},{b})"),
                "^" => format!("pow{suffix}({a},{b})"),
                _ => return Err(self.error("floating operator")),
            }
        } else {
            if left.ty != right.ty {
                return Err(self.error("mixed fixed integer arithmetic"));
            }
            let operation = match op {
                "+" => "add",
                "-" => "sub",
                "*" => "mul",
                "/" | "div" => "div",
                "%" | "mod" => "mod",
                "^" => "pow",
                _ => return Err(self.error("integer operator")),
            };
            format!("sk_num_{operation}_{}({a},{b})", ty.numeric_suffix())
        };
        Ok(Some(
            self.scalar(if compare { Type::Bool } else { ty }, code),
        ))
    }
    pub(super) fn numeric_call(
        &mut self,
        name: &str,
        args: &[Expression],
    ) -> Result<Option<Value>, String> {
        let conversion = integer_conversion_codegen_spec(name);
        if conversion.is_some() || name == "as_f32" {
            let value = if let Some(value) =
                crate::codegen::numeric_support::signed_integer_literal(&args[0])
            {
                let kind = if value > i128::from(i64::MAX) {
                    Integer::U64
                } else {
                    Integer::I64
                };
                self.scalar(
                    Type::Fixed(kind),
                    crate::codegen::numeric_support::emit_integer_literal(value),
                )
            } else {
                self.expression(&args[0])?
            };
            let id = self.next;
            let temp = format!("sk_convert_value_{id}");
            self.next += 1;
            let (target, valid) = if let Some((ct, min, max, unsigned)) = conversion {
                let target_ty = if name == "as_int" {
                    Type::Int
                } else {
                    Type::Fixed(
                        Integer::parse(&name[3..])
                            .ok_or_else(|| self.error("integer conversion target"))?,
                    )
                };
                let condition = if value.ty.floating() {
                    self.write(format!("double {temp} = (double){};", value.code));
                    float_to_integer_condition(name, ct, id)
                } else {
                    self.write(format!(
                        "{} {temp} = ({}){};",
                        if value.ty.unsigned() {
                            "uint64_t"
                        } else {
                            "int64_t"
                        },
                        if value.ty.unsigned() {
                            "uint64_t"
                        } else {
                            "int64_t"
                        },
                        value.code
                    ));
                    match (value.ty.unsigned(), unsigned, min, max) {
                        (true, true, _, "UINT64_MAX")
                        | (false, false, "INT64_MIN", "INT64_MAX") => "true".into(),
                        (true, _, _, max) => format!("{temp} <= {max}"),
                        (false, true, _, "UINT64_MAX") => format!("{temp} >= 0"),
                        (false, true, _, max) => {
                            format!("{temp} >= 0 && (uint64_t){temp} <= {max}")
                        }
                        (false, false, min, max) => format!("{temp} >= {min} && {temp} <= {max}"),
                    }
                };
                (target_ty, condition)
            } else {
                self.write(format!("double {temp} = (double){};", value.code));
                (
                    Type::Float,
                    format!(
                        "{temp} == {temp} && {temp} >= -3.4028234663852886e+38 && {temp} <= 3.4028234663852886e+38"
                    ),
                )
            };
            self.write(format!("if (!({valid})) {{"));
            self.write("sk_unicode_failure = (SkUnicodeFailure){SK_UNICODE_FAILURE_VALUE, 1};");
            self.propagate_failure();
            self.write("}");
            return Ok(Some(
                self.scalar(target, format!("(({}){temp})", target.c())),
            ));
        }
        if name == "as_f64" {
            if let Some(value) = crate::codegen::numeric_support::signed_integer_literal(&args[0]) {
                return Ok(Some(self.scalar(
                    Type::F64,
                    format!(
                        "((double){})",
                        crate::codegen::numeric_support::emit_integer_literal(value)
                    ),
                )));
            }
            return Ok(Some(self.expression_as(&args[0], Some(Type::F64))?));
        }
        let math = matches!(
            name,
            "abs"
                | "min"
                | "max"
                | "clamp"
                | "floor"
                | "ceil"
                | "round"
                | "sign"
                | "trunc"
                | "fract"
                | "lerp"
                | "inverse_lerp"
                | "remap"
                | "smoothstep"
                | "sin"
                | "cos"
                | "tan"
                | "asin"
                | "acos"
                | "atan"
                | "atan2"
                | "normalize_angle"
                | "sqrt"
                | "root"
                | "is_nan"
                | "is_finite"
                | "is_infinite"
                | "deg_to_rad"
                | "rad_to_deg"
                | "as_radians"
        );
        let bits = (name.starts_with("bit_") || name.starts_with("wrapping_"))
            && crate::builtins::is_builtin(name);
        if !math && !bits {
            return Ok(None);
        }
        if bits {
            if name.starts_with("bit_") {
                self.needs_bits = true;
            } else {
                self.needs_wrapping = true;
            }
        }
        if matches!(name, "deg_to_rad" | "rad_to_deg") {
            self.needs_math = true;
        }
        let hint = if bits {
            args.iter().find_map(|arg| {
                self.numeric_hint(arg)
                    .filter(|ty| matches!(ty, Type::Fixed(_)))
            })
        } else {
            None
        };
        let mut values = Vec::new();
        let wide_hint = math
            && args
                .iter()
                .any(|arg| self.numeric_hint(arg) == Some(Type::F64));
        for (i, arg) in args.iter().enumerate() {
            let contextual = if bits
                && (i == 0
                    || matches!(
                        name,
                        "bit_and"
                            | "bit_or"
                            | "bit_xor"
                            | "wrapping_add"
                            | "wrapping_sub"
                            | "wrapping_mul"
                    )) {
                hint
            } else if wide_hint && floating_literal(arg) {
                Some(Type::F64)
            } else {
                None
            };
            values.push(self.expression_as(arg, contextual)?);
        }
        // Recover literal contexts from computed values when metadata hints are incomplete.
        // Only constants are re-rendered; calls and other side effects execute once.
        if math && values.iter().any(|value| value.ty == Type::F64) {
            for (value, arg) in values.iter_mut().zip(args) {
                if value.ty != Type::F64 && floating_literal(arg) {
                    *value = self.expression_as(arg, Some(Type::F64))?;
                }
            }
        }
        if bits
            && let Some(kind) = values.iter().find_map(|value| {
                if let Type::Fixed(kind) = value.ty {
                    Some(kind)
                } else {
                    None
                }
            })
        {
            for (i, (value, arg)) in values.iter_mut().zip(args).enumerate() {
                if (i == 0
                    || matches!(
                        name,
                        "bit_and"
                            | "bit_or"
                            | "bit_xor"
                            | "wrapping_add"
                            | "wrapping_sub"
                            | "wrapping_mul"
                    ))
                    && value.ty != Type::Fixed(kind)
                    && Type::Fixed(kind).fits_literal(arg)
                {
                    *value = self.expression_as(arg, Some(Type::Fixed(kind)))?;
                }
            }
        }
        let codes = values.iter().map(|v| v.code.as_str()).collect::<Vec<_>>();
        let joined = codes.join(",");
        let all_int = values.iter().all(|v| v.ty.integer());
        let wide = values.iter().any(|v| v.ty == Type::F64);
        let float = if wide { Type::F64 } else { Type::Float };
        let preserved = if all_int && values.iter().all(|v| v.ty == values[0].ty) {
            values[0].ty
        } else if all_int {
            Type::Int
        } else {
            float
        };
        if all_int
            && preserved == Type::Int
            && values.iter().any(|value| value.ty != Type::Int)
            && matches!(name, "min" | "max" | "clamp")
        {
            let result = self.scalar(Type::Int, "0".into());
            let comparison = self
                .numeric_binary(
                    if name == "max" { ">" } else { "<" },
                    &values[0],
                    &values[1],
                )?
                .unwrap();
            self.write(format!("if ({}) {{", comparison.code));
            self.assign_mixed_math_int(
                &result.code,
                if name == "clamp" {
                    &values[1]
                } else {
                    &values[0]
                },
            );
            self.write("} else {");
            if name == "clamp" {
                let comparison = self.numeric_binary(">", &values[0], &values[2])?.unwrap();
                self.write(format!("if ({}) {{", comparison.code));
                self.assign_mixed_math_int(&result.code, &values[2]);
                self.write("} else {");
                self.assign_mixed_math_int(&result.code, &values[0]);
                self.write("}");
            } else {
                self.assign_mixed_math_int(&result.code, &values[1]);
            }
            self.write("}");
            return Ok(Some(result));
        }
        let suffix = if all_int {
            "int"
        } else if wide {
            "f64"
        } else {
            "float"
        };
        let f = if wide { "" } else { "f" };
        let (ty, code) = if bits {
            let Type::Fixed(kind) = values[0].ty else {
                return Err(self.error("non-fixed bit/wrapping value"));
            };
            let operation = name
                .strip_prefix("bit_")
                .or_else(|| name.strip_prefix("wrapping_"))
                .unwrap();
            (
                if name == "bit_is_set" {
                    Type::Bool
                } else {
                    values[0].ty
                },
                format!(
                    "sk_{}_{}_{}({joined})",
                    if name.starts_with("bit_") {
                        "bit"
                    } else {
                        "wrap"
                    },
                    operation,
                    kind.suffix()
                ),
            )
        } else {
            match name {
                "abs" if all_int => (
                    preserved,
                    format!("sk_num_abs_{}({joined})", values[0].ty.numeric_suffix()),
                ),
                "abs" => (float, format!("fabs{f}({joined})")),
                "min" | "max" | "clamp"
                    if all_int && values.iter().all(|v| v.ty == Type::Fixed(Integer::U64)) =>
                {
                    let a = codes[0];
                    let b = codes[1];
                    (
                        preserved,
                        match name {
                            "min" => format!("({a} < {b} ? {a} : {b})"),
                            "max" => format!("({a} > {b} ? {a} : {b})"),
                            _ => {
                                format!("({a} < {b} ? {b} : ({a} > {c} ? {c} : {a}))", c = codes[2])
                            }
                        },
                    )
                }
                "sign" if values[0].ty.unsigned() => (preserved, format!("({} != 0)", codes[0])),
                "min" | "max" | "clamp" | "sign" => {
                    (preserved, format!("sk_math_{name}_{suffix}({joined})"))
                }
                "floor" | "ceil" | "round" | "trunc" | "sqrt" => {
                    (float, format!("{name}{f}({joined})"))
                }
                "fract" | "lerp" | "inverse_lerp" | "remap" | "smoothstep" => (
                    float,
                    format!(
                        "sk_math_{name}_{}({joined})",
                        if wide { "f64" } else { "float" }
                    ),
                ),
                "root" => (
                    float,
                    format!("pow{f}({}, (1.0{f}/{}))", codes[0], codes[1]),
                ),
                "sin" | "cos" | "tan" => (Type::Float, format!("{name}f({joined})")),
                "asin" | "acos" | "atan" | "atan2" => (Type::Angle, format!("{name}f({joined})")),
                "normalize_angle" => (Type::Angle, format!("sk_math_normalize_angle({joined})")),
                "deg_to_rad" => (
                    Type::Angle,
                    format!("((float){} * (float)M_PI / 180.0f)", codes[0]),
                ),
                "rad_to_deg" => (
                    Type::Float,
                    format!("({} * 180.0f / (float)M_PI)", codes[0]),
                ),
                "as_radians" => (Type::Float, codes[0].to_string()),
                "is_nan" | "is_finite" | "is_infinite" => (
                    Type::Bool,
                    format!(
                        "{}((double){})",
                        match name {
                            "is_nan" => "isnan",
                            "is_finite" => "isfinite",
                            _ => "isinf",
                        },
                        codes[0]
                    ),
                ),
                _ => return Err(self.error("math builtin")),
            }
        };
        if code.starts_with("sk_math_") {
            self.needs_math = true;
        }
        Ok(Some(self.scalar(ty, code)))
    }
    fn assign_mixed_math_int(&mut self, target: &str, value: &Value) {
        let limit = "(int64_t)sk_unicode_profile_limit(SIZE_MAX)";
        let condition = if value.ty.unsigned() {
            format!("{} > (uint64_t)({limit})", value.code)
        } else {
            format!("{} < -({limit})-1 || {} > {limit}", value.code, value.code)
        };
        self.write(format!(
            "if ({condition}) sk_numeric_panic(\"mixed math result outside configured Int\");"
        ));
        self.write(format!("{target} = (SkInt){};", value.code));
    }
}
