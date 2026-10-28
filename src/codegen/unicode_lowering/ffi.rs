use super::*;

pub(super) fn abi_c(ty: Type) -> String {
    match ty {
        Type::Char => "char".into(),
        _ => ty.c(),
    }
}

pub(super) fn declarations(records: &[Record]) -> String {
    let mut out = String::new();
    for (id, record) in records
        .iter()
        .enumerate()
        .filter(|(_, record)| record.external)
    {
        if record.resource {
            let ty = Type::ExternalResource(id);
            let c = ty.c();
            out.push_str(&format!("typedef void *{c};\nstatic {c} {}(SkMemoryRegion *unused) {{ (void)unused; return NULL; }}\nstatic void {}({c} *value) {{ *value = NULL; }}\nstatic bool {}({c} *target, {c} *source, SkUnicodeTextError *error) {{ (void)error; if(target != source) {{ *target = *source; *source = NULL; }} return true; }}\n",ty.helper("empty"),ty.helper("drop"),ty.helper("take")));
        } else {
            out.push_str("typedef struct {\n");
            for (name, ty) in &record.fields {
                out.push_str(&format!("{} {name};\n", abi_c(*ty)));
            }
            out.push_str(&format!(
                "}} {};\ntypedef {} {};\n",
                record.name,
                record.name,
                Type::ExternalRecord(id).c()
            ));
        }
    }
    out
}

impl Lowerer {
    pub(super) fn external_signature(
        &mut self,
        function: &Function,
        names: &[String],
    ) -> Result<String, String> {
        let mut params = Vec::new();
        for (param, name) in function.params.iter().zip(names) {
            let ty = self.parameter_type(param.param_type.as_deref())?;
            match ty {
                Type::Buffer(id) => {
                    let c = abi_c(super::super::unicode_pod_lists::ELEMENTS[id]);
                    params.push(format!(
                        "{}{c} *{name}",
                        if param.borrow == BorrowMode::View {
                            "const "
                        } else {
                            ""
                        }
                    ));
                    params.push(format!("size_t {name}_length"));
                }
                Type::ExternalResource(_) => params.push(format!(
                    "{}void *{name}",
                    if param.borrow == BorrowMode::View {
                        "const "
                    } else {
                        ""
                    }
                )),
                _ => params.push(format!("{} {name}", abi_c(ty))),
            }
        }
        if function.danger && function.result != Type::Unit {
            params.push(format!("{} *__sku_out", abi_c(function.result)));
        }
        let result = if function.danger {
            "int".into()
        } else {
            abi_c(function.result)
        };
        Ok(format!(
            "{result} {}({})",
            function.code,
            if params.is_empty() {
                "void".into()
            } else {
                params.join(",")
            }
        ))
    }

    pub(super) fn external_call(
        &mut self,
        function: &Function,
        args: &[Expression],
    ) -> Result<Value, String> {
        if args.len() != function.params.len() {
            return Err(self.error("native call arity"));
        }
        let mut arguments = Vec::new();
        let mut moves = Vec::new();
        for (param, arg) in function.params.iter().zip(args) {
            let ty = self.parameter_type(param.param_type.as_deref())?;
            match ty {
                Type::Buffer(id) => {
                    let name = match arg {
                        Expression::ViewBorrow(name) | Expression::EditBorrow(name) => name,
                        _ => return Err(self.error("native Buffer requires explicit borrow")),
                    };
                    let variable = self.place(name)?;
                    if variable.ty != Type::PodList(id) {
                        return Err(self.error("native Buffer element type"));
                    }
                    let c = abi_c(super::super::unicode_pod_lists::ELEMENTS[id]);
                    // Expand after every argument's side effects, not from stale backing pointers.
                    arguments.push(format!(
                        "({}{}*)({}).data",
                        if param.borrow == BorrowMode::View {
                            "const "
                        } else {
                            ""
                        },
                        c,
                        variable.code
                    ));
                    arguments.push(format!("({}).length", variable.code));
                }
                Type::ExternalResource(_) => {
                    let (name, moving) = match arg {
                        Expression::ViewBorrow(name) | Expression::EditBorrow(name) => {
                            (name, false)
                        }
                        Expression::Move(name) => (name, true),
                        _ => {
                            return Err(self.error("native resource requires explicit borrow/move"));
                        }
                    };
                    let variable = self.place(name)?;
                    if variable.ty != ty {
                        return Err(self.error("native resource type"));
                    }
                    if moving {
                        let snapshot = self.id();
                        moves.push((ty, variable.code, snapshot.clone()));
                        arguments.push(snapshot);
                    } else {
                        arguments.push(variable.code);
                    }
                }
                _ => {
                    let value = self.expression_as(arg, Some(ty))?;
                    if value.ty != ty {
                        return Err(self.error("native value argument type"));
                    }
                    arguments.push(format!("({})({})", abi_c(ty), value.code));
                }
            }
        }
        for (ty, source, target) in moves {
            self.write(format!("{} {target} = {source}; {source} = NULL;", ty.c()));
        }
        let result = if function.result == Type::Unit {
            String::new()
        } else if function.result.linear() {
            self.temporary_type(function.result, "NULL")
        } else {
            let result = self.id();
            self.write(format!("{} {result} = {{0}};", abi_c(function.result)));
            result
        };
        if function.danger {
            if function.result != Type::Unit {
                arguments.push(format!("&{result}"));
            }
            let status = self.id();
            self.write(format!(
                "int {status} = {}({});",
                function.code,
                arguments.join(",")
            ));
            self.write(format!("if ({status} != 0) {{ sk_unicode_failure = (SkUnicodeFailure){{SK_UNICODE_FAILURE_FOREIGN,{status}}};"));
            self.propagate_failure();
            self.write("}");
        } else {
            self.write(format!(
                "{}{}({});",
                if function.result == Type::Unit {
                    String::new()
                } else {
                    format!("{result} = ")
                },
                function.code,
                arguments.join(",")
            ));
        }
        Ok(Value {
            ty: function.result,
            code: result,
            owned: function.result.linear(),
            literal: false,
        })
    }
}
