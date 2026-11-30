use super::*;

impl Lowerer {
    pub(super) fn debug_local(&mut self, name: &str, variable: &Variable) {
        let name = super::super::names::display_name(name);
        let code = &variable.code;
        let (ty, helper, value) = match variable.ty {
            Type::Text => (
                "Text".to_string(),
                "sk_debug_local_unicode_text",
                format!("sk_unicode_text_view(({code}).value)"),
            ),
            Type::Path => (
                "Path".to_string(),
                "sk_debug_local_path",
                format!("sk_unicode_path_argument({code})"),
            ),
            Type::Bool => ("Bool".to_string(), "sk_debug_local_bool", code.clone()),
            Type::Char => ("Char".to_string(), "sk_debug_local_char", code.clone()),
            Type::Float | Type::F64 | Type::Angle => (
                if variable.ty == Type::F64 {
                    "f64"
                } else if variable.ty == Type::Angle {
                    "Angle"
                } else {
                    "Float"
                }
                .into(),
                "sk_debug_local_f64",
                code.clone(),
            ),
            Type::Fixed(integer) => (
                integer.suffix().into(),
                if integer.unsigned() {
                    "sk_debug_local_u64"
                } else {
                    "sk_debug_local_i64"
                },
                code.clone(),
            ),
            Type::Int | Type::Symbol | Type::Duration | Type::Time | Type::ByteSize => (
                match variable.ty {
                    Type::Int => "Int",
                    Type::Symbol => "Symbol",
                    Type::Duration => "Duration",
                    Type::Time => "Time",
                    _ => "ByteSize",
                }
                .into(),
                "sk_debug_local_i64",
                code.clone(),
            ),
            Type::Nominal(id) => {
                let expression = self.nominals[id].variants.iter().fold(
                    "\"<invalid>\"".to_string(),
                    |tail, (name, value)| {
                        format!(
                            "({code} == {} ? \"{}\" : {tail})",
                            super::super::unicode_nominals::literal(*value),
                            super::super::names::display_name(name)
                        )
                    },
                );
                (
                    self.nominals[id].name.clone(),
                    "sk_debug_set_local",
                    expression,
                )
            }
            Type::TextList
            | Type::PathList
            | Type::PodList(_)
            | Type::AggregateList(_)
            | Type::NominalList(_)
            | Type::ExternalRecordList(_) => (
                "List".into(),
                "sk_debug_local_list",
                format!("({code}).length"),
            ),
            Type::Record(id) | Type::ExternalRecord(id) => (
                self.records[id].name.clone(),
                "sk_debug_set_local",
                "\"<value>\"".into(),
            ),
            _ => (
                match variable.ty {
                    Type::File => "File",
                    Type::Memory => "Memory",
                    Type::Window => "Window",
                    Type::Canvas => "Canvas",
                    Type::Image => "Image",
                    Type::ImageFilter => "ImageFilter",
                    Type::Task(_) => "Task",
                    Type::ChannelText | Type::Channel(_) => "Channel",
                    Type::Input => "Input",
                    Type::MouseInput => "MouseInput",
                    Type::ButtonState => "ButtonState",
                    Type::Key => "Key",
                    Type::MouseButton => "MouseButton",
                    Type::Vec2 => "Vec2",
                    Type::Vec3 => "Vec3",
                    Type::Vec4 => "Vec4",
                    Type::Color => "Color",
                    Type::Rect => "Rect",
                    _ => "Resource",
                }
                .into(),
                "sk_debug_set_local",
                "\"<opaque>\"".into(),
            ),
        };
        self.write(format!("{helper}(\"{name}\",\"{ty}\",{value});"));
    }
    pub(super) fn debug_statement_update(&mut self, statement: &Statement) {
        let target = match statement {
            Statement::Assignment { target, .. }
            | Statement::IncDec { target, .. }
            | Statement::DangerAssignOnError { target, .. } => Some(target.clone()),
            Statement::FieldAssignment { object, field, .. } => Some(format!("{object}.{field}")),
            Statement::IndexAssignment { target, .. } => Some(target.clone()),
            Statement::ListPush { list_name, .. } => Some(list_name.clone()),
            _ => None,
        };
        if let Some(target) = target
            && let Ok(variable) = self.place(&target)
        {
            self.debug_local(&target, &variable);
        }
    }
}
