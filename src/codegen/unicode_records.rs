//! Recursive field ownership for the staged Unicode carrier lowerer.
use super::unicode_lowering::{Record, Type};
use crate::ast_nodes::{BorrowMode, FunctionParam, Program, Statement};

pub(super) fn collect(
    program: &Program,
    nominals: &[super::unicode_nominals::Nominal],
    lists: &mut Vec<Type>,
) -> Result<Vec<Record>, String> {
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
    let mut records = declarations
        .iter()
        .map(|(name, _, external, resource, _)| Record {
            name: (*name).clone(),
            fields: Vec::new(),
            external: **external,
            resource: **resource,
        })
        .collect::<Vec<_>>();
    for (id, (name, fields, _, _, _)) in declarations.into_iter().enumerate() {
        for field in fields {
            let ty = super::unicode_aggregate_lists::parse(Some(&field.field_type), &records, nominals, lists)
                .map_err(|_| format!("[SC-CG-301] Unicode carrier slice does not support field type '{}' in '{name}'.", field.field_type))?;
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
            records[id].fields.push((field.name.clone(), ty));
        }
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

pub(super) fn emit(records: &[Record], lists: &[Type]) -> Result<String, String> {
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
        if records[id].external {
            continue;
        }
        visit(id, records, &mut state, &mut order)?;
    }
    let mut out = String::new();
    for id in 0..records.len() {
        let c = Type::Record(id).c();
        out.push_str(&format!("typedef struct {c} {c};\n"));
    }
    out.push_str(&super::unicode_aggregate_lists::declarations(lists));
    for id in &order {
        if records[*id].external {
            continue;
        }
        let ty = Type::Record(*id);
        let c = ty.c();
        out.push_str(&format!("struct {c} {{ SkMemoryRegion *__sku_region;\n"));
        for (field, ty) in &records[*id].fields {
            out.push_str(&format!("{} {field};\n", ty.c()));
        }
        out.push_str("};\n");
    }
    for id in &order {
        if records[*id].external {
            continue;
        }
        let ty = Type::Record(*id);
        let c = ty.c();
        out.push_str(&format!("static {c} {}(SkMemoryRegion *);\nstatic void {}({c} *);\nstatic bool {}({c} *, const {c} *);\nstatic bool {}({c} *, {c} *);\n",ty.helper("empty"),ty.helper("drop"),ty.helper("copy"),ty.helper("take")));
        out.push_str(&format!(
            "static void {}({c} *, SkMemoryRegion *);\nstatic bool {}({c} *, const {c} *);\n",
            ty.helper("init"),
            ty.helper("copy_fields")
        ));
    }
    let mut resources = vec![false; records.len()];
    for id in order {
        if records[id].external {
            continue;
        }
        let ty = Type::Record(id);
        let c = ty.c();
        let fields = &records[id].fields;
        resources[id] = fields.iter().any(|(_, ty)| match ty {
            Type::Text
            | Type::Path
            | Type::TextList
            | Type::PathList
            | Type::PodList(_)
            | Type::AggregateList(_) => true,
            Type::NominalList(_) => true,
            Type::ExternalRecordList(_) => true,
            Type::Record(child) => resources[*child],
            _ => false,
        });
        out.push_str(&format!(
            "static {c} {}(SkMemoryRegion *region) {{\n{c} value = {{0}};\n",
            ty.helper("empty")
        ));
        out.push_str(&if resources[id] {
            format!("{}(&value,region);\n", ty.helper("init"))
        } else {
            "(void)region;\n".into()
        });
        out.push_str(&format!(
            "return value;\n}}\nstatic void {}({c} *value, SkMemoryRegion *region) {{\n",
            ty.helper("init")
        ));
        if resources[id] {
            out.push_str("value->__sku_region = region;\n");
        } else {
            out.push_str("(void)value; (void)region;\n");
        }
        // Managed field carriers are zero-empty except for allocator identity.
        // The caller has zeroed the entire inline record, including children.
        for (field, ty) in fields {
            if let Type::Record(child) = ty {
                if resources[*child] {
                    out.push_str(&format!("{}(&value->{field},region);\n", ty.helper("init")));
                }
            } else if ty.managed() {
                out.push_str(&format!("value->{field}.region = region;\n"));
            }
        }
        out.push_str(&format!(
            "}}\nstatic void {}({c} *value) {{\n",
            ty.helper("drop")
        ));
        if !resources[id] {
            out.push_str("(void)value;\n");
        }
        for (field, ty) in fields.iter().rev() {
            if ty.managed() && !matches!(ty,Type::Record(child) if !resources[*child]) {
                out.push_str(&format!("{}(&value->{field});\n", ty.helper("drop")));
            }
        }
        // Fill only a fresh, already initialized record. The outer copy owns
        // cleanup of all partially prepared fields and commits exactly once.
        out.push_str(&format!(
            "}}\nstatic bool {}({c} *fresh, const {c} *source) {{\n",
            ty.helper("copy_fields")
        ));
        if !resources[id] {
            out.push_str("*fresh = *source;\n");
        }
        for (field, ty) in fields {
            if !resources[id] {
                break;
            }
            let call = match ty {
                Type::Text => Some(format!(
                    "{}(&fresh->{field}, source->{field}.value, NULL)",
                    ty.helper("copy")
                )),
                Type::TextList
                | Type::PathList
                | Type::Path
                | Type::PodList(_)
                | Type::AggregateList(_) => Some(format!(
                    "{}(&fresh->{field}, &source->{field}, NULL)",
                    ty.helper("copy")
                )),
                Type::Record(child) if resources[*child] => Some(format!(
                    "{}(&fresh->{field}, &source->{field})",
                    ty.helper("copy_fields")
                )),
                Type::NominalList(_) => Some(format!(
                    "{}(&fresh->{field}, &source->{field}, NULL)",
                    ty.helper("copy")
                )),
                Type::ExternalRecordList(_) => Some(format!(
                    "{}(&fresh->{field}, &source->{field}, NULL)",
                    ty.helper("copy")
                )),
                _ => None,
            };
            if let Some(call) = call {
                out.push_str(&format!("if (!({call})) return false;\n"));
            } else {
                out.push_str(&format!("fresh->{field} = source->{field};\n"));
            }
        }
        out.push_str(&format!("return true;\n}}\nstatic bool {}({c} *target, const {c} *source) {{\nif (sk_mem_failed(target->__sku_region)) return false;\nif (target == source) return true;\n",ty.helper("copy")));
        if resources[id] {
            out.push_str(&format!("{c} fresh = {}(target->__sku_region);\nif (!{}(&fresh,source)) {{ {}(&fresh); return false; }}\n",ty.helper("empty"),ty.helper("copy_fields"),ty.helper("drop")));
        } else {
            out.push_str("*target = *source; return true;\n}\n");
            out.push_str(&format!("static bool {}({c} *target, {c} *source) {{\nif (sk_mem_failed(target->__sku_region)) return false;\nif (target == source) return true;\n*target = *source; *source = {}(NULL); return true;\n}}\n",ty.helper("take"),ty.helper("empty")));
            continue;
        }
        out.push_str(&format!("{}(target); *target = fresh; return true;\n}}\nstatic bool {}({c} *target, {c} *source) {{\nif (sk_mem_failed(target->__sku_region)) return false;\nif (target == source) return true;\nif (target->__sku_region == source->__sku_region) {{ {}(target); *target = *source; *source = {}(source->__sku_region); return true; }}\nif (!{}(target, source)) return false;\n{}(source); *source = {}(source->__sku_region); return true;\n}}\n",ty.helper("drop"),ty.helper("take"),ty.helper("drop"),ty.helper("empty"),ty.helper("copy"),ty.helper("drop"),ty.helper("empty")));
    }
    out.push_str(&super::unicode_aggregate_lists::emit(lists));
    Ok(out)
}
