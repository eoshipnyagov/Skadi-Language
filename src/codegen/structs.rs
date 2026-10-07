pub(super) fn emit_helpers(out: &mut String, name: &str, fields: &[String]) {
    if fields.is_empty() {
        return;
    }
    out.push_str(&format!(
        "static void sk_struct_{name}_forget({name} value) {{\n"
    ));
    for index in 0..fields.len() {
        out.push_str(&format!(
            "    sk_temp_forget(value.__sk_owners[{index}].allocation);\n"
        ));
    }
    out.push_str("}\n");
    out.push_str(&format!(
        "static {name} sk_struct_{name}_temporary({name} value) {{\n"
    ));
    for index in 0..fields.len() {
        out.push_str(&format!("    if (value.__sk_owners[{index}].heap) sk_temp_text(value.__sk_owners[{index}].allocation);\n"));
    }
    out.push_str("    return value;\n}\n");
    out.push_str(&format!("static {name} sk_struct_{name}_keep({name} value) {{ sk_struct_{name}_forget(value); return value; }}\n"));
    out.push_str(&format!(
        "static {name} sk_struct_{name}_read({name} value) {{\n"
    ));
    for field in fields {
        out.push_str(&format!("    sk_temp_read_text(value.{field});\n"));
    }
    out.push_str("    return value;\n}\n");
    out.push_str(&format!(
        "static void sk_struct_{name}_drop({name} *value) {{\n"
    ));
    for index in 0..fields.len() {
        out.push_str(&format!(
            "    sk_text_drop(&value->__sk_owners[{index}]);\n"
        ));
    }
    out.push_str("}\n");
    out.push_str(&format!("static bool sk_struct_{name}_try_copy({name} source, SkMemoryRegion *region, {name} *out) {{\n    {name} result = source;\n    result.__sk_region = region;\n    memset(result.__sk_owners, 0, sizeof(result.__sk_owners));\n"));
    for (index, field) in fields.iter().enumerate() {
        out.push_str(&format!("    const char *text_{index} = source.{field} ? source.{field} : \"\";\n    size_t length_{index} = strlen(text_{index});\n    char *copy_{index} = (char*)sk_alloc_bytes_in(region, length_{index} + 1);\n    if (!copy_{index}) {{ sk_struct_{name}_drop(&result); return false; }}\n    memcpy(copy_{index}, text_{index}, length_{index} + 1);\n    result.{field} = copy_{index};\n    result.__sk_owners[{index}] = sk_text_owner_sized(copy_{index}, true, length_{index});\n"));
    }
    out.push_str("    *out = result;\n    return true;\n}\n");
    out.push_str(&format!(
        r#"
static {name} sk_struct_{name}_copy({name} source, SkMemoryRegion *region) {{
    {name} result = {{0}};
    result.__sk_region = region;
    if (!sk_struct_{name}_try_copy(source, region, &result)) {{
        if (!region) sk_mem_panic("struct snapshot allocation failed");
        region->failed = true;
    }}
    return result;
}}
static int sk_struct_{name}_assign({name} *target, {name} source, bool take) {{
    if (take) sk_struct_{name}_forget(source);
    {name} result = {{0}};
    if (take && source.__sk_region == target->__sk_region) {{
        result = source;
    }} else {{
        bool copied = sk_struct_{name}_try_copy(source, target->__sk_region, &result);
        if (take) sk_struct_{name}_drop(&source);
        if (!copied) return 1;
    }}
    sk_struct_{name}_drop(target);
    *target = result;
    return 0;
}}
"#
    ));
}
