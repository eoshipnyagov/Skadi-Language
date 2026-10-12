//! Recursive field ownership for the staged Unicode carrier lowerer.
use super::unicode_lowering::{Record, Type};
use crate::ast_nodes::{BorrowMode, FunctionParam, Program, Statement};
use std::collections::HashMap;

pub(super) fn collect(program: &Program) -> Result<Vec<Record>, String> {
    let declarations = program
        .statements
        .iter()
        .filter_map(|statement| match statement {
            Statement::StructDecl {
                name,
                fields,
                is_external,
                is_resource,
                is_local,
                ..
            } => Some((name, fields, is_external, is_resource, is_local)),
            _ => None,
        })
        .collect::<Vec<_>>();
    let names = declarations
        .iter()
        .enumerate()
        .map(|(id, (name, ..))| ((*name).clone(), id))
        .collect::<HashMap<_, _>>();
    let mut records = Vec::new();
    for (name, fields, external, resource, local) in declarations {
        if *external || *resource || *local {
            return Err(format!(
                "[SC-CG-301] Unicode carrier slice does not support external/resource/local record '{name}'."
            ));
        }
        let mut result = Record {
            name: name.clone(),
            fields: Vec::new(),
        };
        for field in fields {
            let ty = Type::parse(Some(&field.field_type)).or_else(|_| {
                names.get(field.field_type.rsplit('.').next().unwrap_or(&field.field_type)).copied().map(Type::Record).ok_or_else(|| {
                    format!("[SC-CG-301] Unicode carrier slice does not support field type '{}' in '{name}'.", field.field_type)
                })
            })?;
            if matches!(
                ty,
                Type::Memory
                    | Type::Unit
                    | Type::File
                    | Type::ChannelText
                    | Type::Channel(_)
                    | Type::Canvas
                    | Type::Window
                    | Type::Task(_)
            ) {
                return Err(format!(
                    "[SC-CG-301] Unicode carrier slice does not support this field in '{name}'."
                ));
            }
            result.fields.push((field.name.clone(), ty));
        }
        records.push(result);
    }
    Ok(records)
}

/// Methods share the function ABI after actual source semantics have been validated.
pub(super) fn flatten_methods(program: &Program) -> Program {
    let readonly = crate::receiver_effects::read_only_methods(program);
    let mut program = program.clone();
    let mut functions = Vec::new();
    for statement in &mut program.statements {
        if let Statement::StructDecl {
            name, methods, loc, ..
        } = statement
        {
            for method in std::mem::take(methods) {
                let qualified = format!("{name}.{}", method.name);
                let mut params = vec![FunctionParam {
                    name: "my".into(),
                    param_type: Some(name.clone()),
                    borrow: if readonly.contains(&qualified) {
                        BorrowMode::View
                    } else {
                        BorrowMode::EditMutable
                    },
                }];
                params.extend(method.params);
                functions.push(Statement::FunctionDef {
                    name: qualified,
                    params,
                    body: method.body,
                    returns: method.returns,
                    uses_returns_keyword: method.uses_returns_keyword,
                    is_danger: method.is_danger,
                    is_local: false,
                    is_external: false,
                    loc: loc.clone(),
                });
            }
        }
    }
    program.statements.extend(functions);
    program
}

pub(super) fn emit(records: &[Record]) -> Result<String, String> {
    fn visit(
        id: usize,
        records: &[Record],
        state: &mut [u8],
        order: &mut Vec<usize>,
    ) -> Result<(), String> {
        if state[id] == 2 {
            return Ok(());
        }
        if state[id] == 1 {
            return Err("[SC-CG-301] recursive by-value record layout is unsupported in Unicode carrier slice.".into());
        }
        state[id] = 1;
        for (_, ty) in &records[id].fields {
            if let Type::Record(child) = ty {
                visit(*child, records, state, order)?;
            }
        }
        state[id] = 2;
        order.push(id);
        Ok(())
    }
    let mut order = Vec::new();
    let mut state = vec![0; records.len()];
    for id in 0..records.len() {
        visit(id, records, &mut state, &mut order)?;
    }
    let mut out = String::new();
    let mut resources = vec![false; records.len()];
    for id in order {
        let ty = Type::Record(id);
        let c = ty.c();
        let fields = &records[id].fields;
        resources[id] = fields.iter().any(|(_, ty)| match ty {
            Type::Text | Type::Path | Type::TextList | Type::PathList | Type::PodList(_) => true,
            Type::Record(child) => resources[*child],
            _ => false,
        });
        out.push_str("typedef struct { SkMemoryRegion *__sku_region;\n");
        for (field, ty) in fields {
            out.push_str(&format!("{} {field};\n", ty.c()));
        }
        out.push_str(&format!(
            "}} {c};\nstatic {c} {}(SkMemoryRegion *region) {{\n{c} value = {{0}};\n",
            ty.helper("empty")
        ));
        out.push_str(if resources[id] {
            "value.__sku_region = region;\n"
        } else {
            "value.__sku_region = NULL;\n"
        });
        for (field, ty) in fields {
            if ty.managed() {
                out.push_str(&format!(
                    "value.{field} = {}(value.__sku_region);\n",
                    ty.helper("empty")
                ));
            }
        }
        out.push_str(&format!(
            "return value;\n}}\nstatic void {}({c} *value) {{\n",
            ty.helper("drop")
        ));
        for (field, ty) in fields.iter().rev() {
            if ty.managed() {
                out.push_str(&format!("{}(&value->{field});\n", ty.helper("drop")));
            }
        }
        out.push_str(&format!("}}\nstatic bool {}({c} *target, const {c} *source) {{\nif (sk_mem_failed(target->__sku_region)) return false;\nif (target == source) return true;\n{c} fresh = {}(target->__sku_region);\n",ty.helper("copy"),ty.helper("empty")));
        for (field, ty) in fields {
            let call = match ty {
                Type::Text => Some(format!(
                    "{}(&fresh.{field}, source->{field}.value, NULL)",
                    ty.helper("copy")
                )),
                Type::TextList | Type::PathList | Type::Path | Type::PodList(_) => Some(format!(
                    "{}(&fresh.{field}, &source->{field}, NULL)",
                    ty.helper("copy")
                )),
                Type::Record(_) => Some(format!(
                    "{}(&fresh.{field}, &source->{field})",
                    ty.helper("copy")
                )),
                _ => None,
            };
            if let Some(call) = call {
                out.push_str(&format!(
                    "if (!({call})) {{ {}(&fresh); return false; }}\n",
                    Type::Record(id).helper("drop")
                ));
            } else {
                out.push_str(&format!("fresh.{field} = source->{field};\n"));
            }
        }
        out.push_str(&format!("{}(target); *target = fresh; return true;\n}}\nstatic bool {}({c} *target, {c} *source) {{\nif (sk_mem_failed(target->__sku_region)) return false;\nif (target == source) return true;\nif (target->__sku_region == source->__sku_region) {{ {}(target); *target = *source; *source = {}(source->__sku_region); return true; }}\nif (!{}(target, source)) return false;\n{}(source); *source = {}(source->__sku_region); return true;\n}}\n",ty.helper("drop"),ty.helper("take"),ty.helper("drop"),ty.helper("empty"),ty.helper("copy"),ty.helper("drop"),ty.helper("empty")));
    }
    Ok(out)
}
