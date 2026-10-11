//! Nominal time and byte-size adapters over the shared checked numeric/runtime helpers.
use super::*;

impl Type {
    fn unit(self) -> bool {
        matches!(self, Self::Time | Self::Duration | Self::ByteSize)
    }
}
impl Lowerer {
    pub(super) fn unit_call(
        &mut self,
        name: &str,
        args: &[Expression],
    ) -> Result<Option<Value>, String> {
        let (ty, operation) = match name {
            "now" => (Type::Time, "sk_time_now"),
            "elapsed" => (Type::Duration, "sk_time_elapsed"),
            "sleep" | "delay" => (Type::Int, "sk_time_sleep"),
            "as_nanoseconds" | "as_bytes" => {
                let value = self.expression(&args[0])?;
                return Ok(Some(self.scalar(Type::Fixed(Integer::I64), value.code)));
            }
            _ => return Ok(None),
        };
        self.needs_time = true;
        let argument = if name == "now" {
            String::new()
        } else {
            self.expression(&args[0])?.code
        };
        Ok(Some(self.scalar(ty, format!("{operation}({argument})"))))
    }
    pub(super) fn unit_binary(
        &mut self,
        op: &str,
        left: &Value,
        right: &Value,
    ) -> Result<Option<Value>, String> {
        if !left.ty.unit() && !right.ty.unit() {
            return Ok(None);
        }
        if matches!(op, "==" | "!=" | "<" | ">" | "<=" | ">=") && left.ty == right.ty {
            return Ok(Some(
                self.scalar(Type::Bool, format!("{} {op} {}", left.code, right.code)),
            ));
        }
        if op == "/" && left.ty == right.ty && matches!(left.ty, Type::Duration | Type::ByteSize) {
            return Ok(Some(self.scalar(
                Type::Float,
                format!("((float){}) / ((float){})", left.code, right.code),
            )));
        }
        let ty = match (op, left.ty, right.ty) {
            ("+" | "-", Type::Duration, Type::Duration) => Type::Duration,
            ("+" | "-", Type::ByteSize, Type::ByteSize) => Type::ByteSize,
            ("+" | "-", Type::Time, Type::Duration) | ("+", Type::Duration, Type::Time) => {
                Type::Time
            }
            ("-", Type::Time, Type::Time) => Type::Duration,
            ("*" | "/", unit @ (Type::Duration | Type::ByteSize), scalar) if scalar.integer() => {
                unit
            }
            ("*", scalar, unit @ (Type::Duration | Type::ByteSize)) if scalar.integer() => unit,
            _ => return Err(self.error("nominal time/byte-size operator")),
        };
        let (unit, scalar) = if left.ty.integer() {
            (right, left)
        } else {
            (left, right)
        };
        let code = if scalar.ty.numeric_unsigned() {
            self.needs_unsigned_units = true;
            format!(
                "sk_unit_{}_u64({}, {})",
                if op == "*" { "mul" } else { "div" },
                unit.code,
                scalar.code
            )
        } else {
            let operation = match op {
                "+" => "add",
                "-" => "sub",
                "*" => "mul",
                _ => "div",
            };
            format!("sk_num_{operation}_i64({}, {})", left.code, right.code)
        };
        Ok(Some(self.scalar(ty, code)))
    }
    pub(super) fn memory_init(
        &mut self,
        local: &str,
        size: &Expression,
        grow: bool,
        drop: bool,
    ) -> Result<(), String> {
        let capacity = self.expression(size)?;
        if capacity.ty != Type::ByteSize {
            return Err(self.error("non-ByteSize Memory capacity"));
        }
        self.require(format!("{0} > 0 && (uint64_t){0} <= SIZE_MAX && sk_mem_region_init({local}, (size_t){0}, {grow}, {drop})", capacity.code));
        Ok(())
    }
}
