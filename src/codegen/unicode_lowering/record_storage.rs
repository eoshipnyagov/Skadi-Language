use super::*;

impl Type {
    pub(in crate::codegen) fn declare_empty(self, name: &str, region: &str) -> String {
        if matches!(self, Self::Record(_)) {
            format!(
                "{} {name} = {{0}}; {}(&{name},{region});",
                self.c(),
                self.helper("init")
            )
        } else {
            format!("{} {name} = {}({region});", self.c(), self.helper("empty"))
        }
    }
    pub(in crate::codegen) fn reset_empty(self, place: &str, region: &str) -> String {
        if matches!(self, Self::Record(_)) {
            format!("{}(&({place}),{region});", self.helper("reset"))
        } else {
            format!("{place} = {}({region});", self.helper("empty"))
        }
    }
}
impl Lowerer {
    pub(super) fn expression_for_fresh_record_slot(
        &mut self,
        expression: &Expression,
        expected: Option<Type>,
    ) -> Result<Value, String> {
        if matches!(expected, Some(Type::Record(_)))
            && matches!(expression, Expression::Index { .. })
        {
            // The caller copies into its fresh slot immediately, before any
            // later argument or statement can mutate the indexed backing.
            return self.expression_read(expression);
        }
        self.expression_as(expression, expected)
    }

    // The caller must prove the target is empty and owns cleanup on failure.
    // Live assignments must keep using the transactional assign_managed path.
    pub(super) fn assign_fresh(&mut self, target: &str, value: &Value, take: bool) {
        if matches!(value.ty, Type::Record(_)) {
            self.require(format!(
                "{}(&({target}),&({}))",
                value
                    .ty
                    .helper(if take { "take_fresh" } else { "copy_fresh" }),
                value.code
            ));
        } else {
            self.assign_managed(target, value, take);
        }
    }
}
