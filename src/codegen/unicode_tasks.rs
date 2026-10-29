//! Typed task envelopes over the shared desktop task runtime.
use super::unicode_lowering::Type;

#[derive(Clone)]
pub(super) struct Entry {
    pub context: String,
    pub worker: String,
    pub release: String,
    pub params: Vec<Type>,
    pub task_type: Type,
    pub result: Type,
    function: String,
}
impl Entry {
    pub fn new(
        prefix: &str,
        function: &str,
        params: Vec<Type>,
        task_type: Type,
        result: Type,
    ) -> Self {
        Self {
            context: format!("{prefix}_context"),
            worker: format!("{prefix}_worker"),
            release: format!("{prefix}_release"),
            params,
            task_type,
            result,
            function: function.into(),
        }
    }
    pub fn emit(&self) -> String {
        let mut c = "typedef struct { SkUnicodeTask task;\n".to_string();
        for (index, ty) in self.params.iter().enumerate() {
            c.push_str(&format!("{} arg_{index};\n", ty.c()));
        }
        if self.result != Type::Unit {
            c.push_str(&format!("{} result;\n", self.result.c()));
        }
        c.push_str(&format!(
            "}} {};\nstatic void {}(SkUnicodeTask *task) {{\n{} *context = ({}*)task;\n",
            self.context, self.release, self.context, self.context
        ));
        for (index, ty) in self.params.iter().enumerate().rev() {
            if ty.managed() {
                c.push_str(&format!("{}(&context->arg_{index});\n", ty.helper("drop")));
            } else if ty.channel_payload().is_some() {
                c.push_str(&format!(
                    "sk_channel_destroy(context->arg_{index}); context->arg_{index} = NULL;\n"
                ));
            }
        }
        if self.result.managed() {
            c.push_str(&format!(
                "{}(&context->result);\n",
                self.result.helper("drop")
            ));
        }
        c.push_str(&format!("sk_unicode_task_release_storage(task);\n}}\nstatic void {}(SkTask *native, void *opaque) {{\n(void)native;\n{} *context = opaque;\n",self.worker,self.context));
        let mut arguments = Vec::new();
        for (index, ty) in self.params.iter().enumerate() {
            arguments.push(match ty {
                Type::Text => format!("sk_unicode_argument(context->arg_{index}.value)"),
                Type::Path => format!("sk_unicode_path_argument(context->arg_{index})"),
                Type::Record(_) => format!("&context->arg_{index}"),
                Type::TextList | Type::PathList | Type::PodList(_) | Type::AggregateList(_) | Type::NominalList(_) | Type::ExternalRecordList(_) => {
                    c.push_str(&format!("{} argument_{index} = context->arg_{index}; context->arg_{index} = {}(NULL);\n",ty.c(),ty.helper("empty")));
                    format!("argument_{index}")
                }
                _ => format!("context->arg_{index}"),
            });
        }
        if self.result != Type::Unit {
            arguments.push("&context->result".into());
        }
        c.push_str(&format!(
            "context->task.success = {}({});\ncontext->task.failure = sk_unicode_failure;\n",
            self.function,
            arguments.join(",")
        ));
        for (index, ty) in self.params.iter().enumerate().rev() {
            if ty.managed() {
                c.push_str(&format!("{}(&context->arg_{index});\n", ty.helper("drop")));
            }
        }
        c.push_str("}\n");
        c
    }
}
