use super::*;

impl Lowerer {
    fn computed_input_receiver(&self, path: &str) -> bool {
        let mut parts = path.split('.');
        let Some(root) = parts.next() else {
            return false;
        };
        let Ok(variable) = self.variable(root) else {
            return false;
        };
        let mut ty = variable.ty;
        for field in parts {
            if ty == Type::Window && field == "input" {
                return true;
            }
            let Type::Record(id) = ty else { return false };
            let Some((_, next)) = self.records[id]
                .fields
                .iter()
                .find(|(name, _)| name == field)
            else {
                return false;
            };
            ty = *next;
        }
        false
    }
    pub(super) fn input_call(
        &mut self,
        name: &str,
        args: &[Expression],
    ) -> Result<Option<Value>, String> {
        let Some((receiver, method)) = name.rsplit_once('.') else {
            return Ok(None);
        };
        let computed = self.computed_input_receiver(receiver);
        let Ok(receiver) = self.place(receiver) else {
            return Ok(None);
        };
        let (expected, helper) = match (receiver.ty, method) {
            (Type::Input, "key") => (Type::Key, "sk_input_key"),
            (Type::MouseInput, "button") => (Type::MouseButton, "sk_mouse_button"),
            _ => return Ok(None),
        };
        let [argument] = args else {
            return Err(self.error("input query arity"));
        };
        let receiver_code = if computed {
            self.scalar(receiver.ty, receiver.code).code
        } else {
            receiver.code
        };
        let key = self.expression(argument)?;
        if key.ty != expected {
            return Err(self.error("input query key/button type"));
        }
        Ok(Some(self.scalar(
            Type::ButtonState,
            format!("{helper}(&({}),{})", receiver_code, key.code),
        )))
    }
}
