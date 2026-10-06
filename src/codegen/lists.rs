use std::collections::{HashMap, HashSet};

use crate::ast_nodes::{Program, Statement};

pub(super) fn text_fields(program: &Program) -> HashMap<String, Vec<String>> {
    let fields: HashMap<_, _> = program
        .statements
        .iter()
        .filter_map(|stmt| {
            if let Statement::StructDecl { name, fields, .. } = stmt {
                Some((name.as_str(), fields))
            } else {
                None
            }
        })
        .collect();
    fn visit(
        name: &str,
        fields: &HashMap<&str, &Vec<crate::ast_nodes::StructField>>,
        visiting: &mut HashSet<String>,
    ) -> Vec<String> {
        if !visiting.insert(name.to_string()) {
            return Vec::new();
        }
        let mut paths = Vec::new();
        if let Some(members) = fields.get(name) {
            for field in *members {
                let ty = field
                    .field_type
                    .rsplit('.')
                    .next()
                    .unwrap_or(&field.field_type);
                if matches!(ty, "Text" | "Path") {
                    paths.push(field.name.clone());
                } else {
                    for path in visit(ty, fields, visiting) {
                        paths.push(format!("{}.{}", field.name, path));
                    }
                }
            }
        }
        visiting.remove(name);
        paths
    }
    fields
        .keys()
        .map(|name| {
            (
                (*name).to_string(),
                visit(name, &fields, &mut HashSet::new()),
            )
        })
        .collect()
}

pub(super) fn emit_copy_helpers(out: &mut String, suffix: &str, c_type: &str) {
    out.push_str(&format!("static {c_type} sk_list_{suffix}_at(SkadiList_{suffix} value, int64_t index) {{ return sk_list_{suffix}_get(&value, index); }}\n"));
    out.push_str(&format!(r#"
static SkadiList_{suffix} sk_list_{suffix}_copy(SkadiList_{suffix} source, SkMemoryRegion *region) {{
    SkadiList_{suffix} result = sk_list_{suffix}_new();
    result.owner_region = region;
    for (size_t i = 0; i < source.len; ++i) {{
        if (sk_list_{suffix}_push(&result, source.data[i]) != 0) {{
            sk_list_{suffix}_free(&result);
            if (!region) sk_mem_panic("list copy allocation failed");
            region->failed = true;
            return result;
        }}
    }}
    return result;
}}

static void sk_list_{suffix}_replace(SkadiList_{suffix} *target, SkadiList_{suffix} value) {{
    sk_list_{suffix}_free(target);
    *target = value;
}}

static int sk_list_{suffix}_assign(SkadiList_{suffix} *target, SkadiList_{suffix} source, bool take) {{
    if (take) sk_list_{suffix}_forget(source);
    if (sk_mem_failed(sk_mem_current())) {{
        if (take) sk_list_{suffix}_free(&source);
        return 1;
    }}
    SkMemoryRegion *region = target->owner_region;
    if (take && source.owner_region == region) {{
        sk_list_{suffix}_replace(target, source);
        return 0;
    }}
    SkadiList_{suffix} result = sk_list_{suffix}_copy(source, region);
    if (take) sk_list_{suffix}_free(&source);
    if (sk_mem_failed(region)) {{
        sk_list_{suffix}_free(&result);
        sk_mem_clear_failure(region);
        return 1;
    }}
    sk_list_{suffix}_replace(target, result);
    return 0;
}}

static int sk_list_{suffix}_take_assign(SkadiList_{suffix} *target, SkadiList_{suffix} *source) {{
    SkadiList_{suffix} value = *source;
    *source = (SkadiList_{suffix}){{0}};
    return sk_list_{suffix}_assign(target, value, true);
}}

static SkadiList_{suffix} sk_list_{suffix}_from_array_in({c_type} const *items, size_t length, SkMemoryRegion *region) {{
    SkadiList_{suffix} source = {{0}};
    source.data = ({c_type}*)items;
    source.len = length;
    return sk_list_{suffix}_copy(source, region);
}}

static SkadiList_{suffix} sk_list_{suffix}_from_array({c_type} const *items, size_t length) {{
    return sk_list_{suffix}_from_array_in(items, length, sk_mem_current());
}}

"#));
}
