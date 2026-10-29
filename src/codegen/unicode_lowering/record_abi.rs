use super::*;

impl Lowerer {
    pub(super) fn handoff_record_slot(&mut self, ty: Type, snapshot: &str, argument: &str) {
        // Every argument was prepared before this point. The callee now owns
        // this private snapshot slot, not a pointer to the user's original.
        let cleanup = format!("{}(&{snapshot});", ty.helper("drop"));
        let index = self
            .temps
            .iter()
            .position(|action| *action == cleanup)
            .expect("record argument snapshot must have a cleanup owner");
        self.temps.remove(index);
        self.write(format!("{} *{argument} = &{snapshot};", ty.c()));
    }

    pub(super) fn return_record_slot(&mut self, value: &Value, movable: bool) {
        // Internal calls supply an empty, caller-owned result slot. Keep the
        // former result allocator policy, without another aggregate zero/copy.
        self.write(format!(
            "{}(__sku_out,{});",
            value.ty.helper("init"),
            value.ty.region(&value.code)
        ));
        self.assign_managed("(*__sku_out)", value, movable);
        self.cleanup_all();
        self.write("return true;");
    }
}
