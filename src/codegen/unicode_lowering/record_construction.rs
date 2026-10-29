use super::*;

impl Lowerer {
    // The whole fresh record is already initialized and registered for cleanup.
    // Nested literals can fill their own fields without intermediate owners.
    pub(super) fn construct_record_fields(
        &mut self,
        result: &str,
        id: usize,
        fields: &HashMap<String, Box<Expression>>,
    ) -> Result<(), String> {
        let mut keys = fields.keys().collect::<Vec<_>>();
        keys.sort();
        for field in keys {
            let ty = self.records[id]
                .fields
                .iter()
                .find(|(name, _)| name == field)
                .map(|(_, ty)| *ty)
                .ok_or_else(|| self.error("unknown constructor field"))?;
            let target = format!("{result}.{field}");
            if let (Type::Record(child), Expression::StructConstruction { fields }) =
                (ty, fields[field].as_ref())
            {
                self.construct_record_fields(&target, child, fields)?;
                continue;
            }
            let value = self.expression_as(&fields[field], Some(ty))?;
            if value.ty != ty {
                return Err(self.error("constructor field type"));
            }
            if value.literal && matches!(ty, Type::Text | Type::Path) {
                self.write(format!(
                    "{target} = {}; {} = {}({});",
                    value.code,
                    value.code,
                    ty.helper("empty"),
                    ty.region(&value.code)
                ));
            } else if ty.managed() {
                self.assign_managed(&target, &value, value.owned);
            } else {
                self.write(format!("{target} = {};", value.code));
            }
        }
        Ok(())
    }
}
