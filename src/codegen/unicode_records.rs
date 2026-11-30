//! Recursive field ownership for the staged Unicode carrier lowerer.
use super::unicode_lowering::{Record, Type};
use crate::ast_nodes::{BorrowMode, FunctionParam, Program, Statement};

fn reset_fields(
    out: &mut String,
    prefix: &str,
    c: &str,
    fields: &[(String, Type)],
    records: &[Record],
) {
    let integer_zero = |ty: &Type| {
        matches!(
            ty,
            Type::Int
                | Type::Fixed(_)
                | Type::Bool
                | Type::Char
                | Type::Symbol
                | Type::Nominal(_)
                | Type::ErrorReason
                | Type::FileMode
                | Type::Time
                | Type::Duration
                | Type::ByteSize
                | Type::Key
                | Type::MouseButton
        )
    };
    let mut index = 0;
    while index < fields.len() {
        let (field, ty) = &fields[index];
        let end = index
            + fields[index..]
                .iter()
                .take_while(|(_, ty)| integer_zero(ty))
                .count();
        if end - index >= 4 {
            // All-bits-zero represents integer zero, not necessarily pointer/float zero.
            let last = &fields[end - 1].0;
            out.push_str(&format!("memset(&{prefix}{field},0,offsetof({c},{last})+sizeof({prefix}{last})-offsetof({c},{field}));\n"));
            index = end;
        } else {
            reset_field(out, &format!("{prefix}{field}"), *ty, records);
            index += 1;
        }
    }
}

fn reset_field(out: &mut String, place: &str, ty: Type, records: &[Record]) {
    match ty {
        Type::Record(_) => out.push_str(&format!("{}(&{place},region);\n",ty.helper("reset"))),
        Type::ExternalRecord(id) => {
            reset_fields(out,&format!("{place}."),&ty.c(),&records[id].fields,records);
        }
        Type::Text => out.push_str(&format!("{place}.value.block = NULL; {place}.region = region; {place}.borrowed = false;\n")),
        Type::Path => out.push_str(&format!("{place}.data = NULL; {place}.bytes = 0; {place}.region = region; {place}.borrowed = false;\n")),
        ty if ty.managed() => out.push_str(&format!("{place}.data = NULL; {place}.length = 0; {place}.capacity = 0; {place}.region = region;\n")),
        Type::Vec2 | Type::Vec3 | Type::Vec4 | Type::Color | Type::Rect | Type::ErrorInfo => {
            let fields:&[&str] = match ty {
                Type::Vec2 => &["x","y"], Type::Vec3 => &["x","y","z"], Type::Vec4 => &["x","y","z","w"],
                Type::Color => &["r","g","b","a"], Type::Rect => &["x","y","width","height"],
                _ => &["reason","user_code"],
            };
            for field in fields { out.push_str(&format!("{place}.{field} = 0;\n")); }
        }
        Type::Input | Type::MouseInput | Type::ButtonState => {
            // A bounded builtin snapshot, scoped so repeated fields can reuse its scratch.
            out.push_str(&format!("{{ {place} = ({}){{0}}; }}\n",ty.c()));
        }
        _ => out.push_str(&format!("{place} = ({})0;\n",ty.c())),
    }
}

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
                    | Type::Image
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
        out.push_str(&format!("static void {}({c} *, SkMemoryRegion *);\nstatic bool {}({c} *, const {c} *);\nstatic bool {}({c} *, {c} *);\n",ty.helper("reset"),ty.helper("copy_fresh"),ty.helper("take_fresh")));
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
            "static {c} {}(SkMemoryRegion *region) {{\n{c} value;\n",
            ty.helper("empty")
        ));
        out.push_str(&format!("{}(&value,region);\n", ty.helper("reset")));
        out.push_str(&format!("return value;\n}}\nstatic void {}({c} *value, SkMemoryRegion *region) {{\n(void)region;\nvalue->__sku_region = {};\n",ty.helper("reset"),if resources[id] {"region"}else{"NULL"}));
        // Field stores preserve C zero semantics without a record-sized compound literal.
        reset_fields(&mut out, "value->", &c, fields, records);
        out.push_str(&format!(
            "}}\nstatic void {}({c} *value, SkMemoryRegion *region) {{\n",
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
        let mut copied_until = 0;
        for (index, (field, ty)) in fields.iter().enumerate() {
            if !resources[id] {
                break;
            }
            if index < copied_until {
                continue;
            }
            let is_pod = |ty: &Type| match ty {
                Type::Record(child) => !resources[*child],
                ty => !ty.managed() && !ty.linear(),
            };
            let end = index
                + fields[index..]
                    .iter()
                    .take_while(|(_, ty)| is_pod(ty))
                    .count();
            if end - index >= 4 {
                // Only disjoint fresh storage is filled here. Bulk POD runs
                // avoid large SLP register spills on Win64.
                let last = &fields[end - 1].0;
                out.push_str(&format!("memcpy(&fresh->{field},&source->{field},offsetof({c},{last})+sizeof(fresh->{last})-offsetof({c},{field}));\n"));
                copied_until = end;
                continue;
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
        let fresh_fill = if resources[id] {
            format!(
                "if (!{}(target,source)) {{ {}(target); {}(target,target->__sku_region); return false; }}\n",
                ty.helper("copy_fields"),
                ty.helper("drop"),
                ty.helper("reset")
            )
        } else {
            "*target = *source;\n".into()
        };
        out.push_str(&format!("return true;\n}}\nstatic bool {}({c} *target, const {c} *source) {{\nif (sk_mem_failed(target->__sku_region)) return false;\nif (target == source) return true;\n{fresh_fill}return true;\n}}\n",ty.helper("copy_fresh")));
        out.push_str(&format!("static bool {}({c} *target, {c} *source) {{\nif (sk_mem_failed(target->__sku_region)) return false;\nif (target == source) return true;\nif (target->__sku_region == source->__sku_region) {{ *target = *source; {}(source,source->__sku_region); return true; }}\nif (!{}(target,source)) return false;\n{}(source); {}(source,source->__sku_region); return true;\n}}\n",ty.helper("take_fresh"),ty.helper("reset"),ty.helper("copy_fresh"),ty.helper("drop"),ty.helper("reset")));
        out.push_str(&format!("static bool {}({c} *target, const {c} *source) {{\nif (sk_mem_failed(target->__sku_region)) return false;\nif (target == source) return true;\n",ty.helper("copy")));
        if resources[id] {
            out.push_str(&format!("{c} fresh; {}(&fresh,target->__sku_region);\nif (!{}(&fresh,source)) {{ {}(&fresh); return false; }}\n",ty.helper("reset"),ty.helper("copy_fields"),ty.helper("drop")));
        } else {
            out.push_str("*target = *source; return true;\n}\n");
            out.push_str(&format!("static bool {}({c} *target, {c} *source) {{\nif (sk_mem_failed(target->__sku_region)) return false;\nif (target == source) return true;\n*target = *source; {}(source,NULL); return true;\n}}\n",ty.helper("take"),ty.helper("reset")));
            continue;
        }
        out.push_str(&format!("{}(target); *target = fresh; return true;\n}}\nstatic bool {}({c} *target, {c} *source) {{\nif (sk_mem_failed(target->__sku_region)) return false;\nif (target == source) return true;\nif (target->__sku_region == source->__sku_region) {{ {}(target); *target = *source; {}(source,source->__sku_region); return true; }}\nif (!{}(target, source)) return false;\n{}(source); {}(source,source->__sku_region); return true;\n}}\n",ty.helper("drop"),ty.helper("take"),ty.helper("drop"),ty.helper("reset"),ty.helper("copy"),ty.helper("drop"),ty.helper("reset")));
    }
    out.push_str(&super::unicode_aggregate_lists::emit(lists));
    Ok(out)
}
