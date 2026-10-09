use crate::ast_nodes::{BlockStatement, Program, Statement};

fn symbol_type(raw: &str) -> bool {
    raw.split(|cp: char| !cp.is_alphanumeric() && cp != '_')
        .any(|part| part == "Symbol")
}

fn block_uses_symbol(block: &BlockStatement) -> bool {
    block.statements.iter().any(statement_uses_symbol)
}

fn statement_uses_symbol(statement: &Statement) -> bool {
    match statement {
        Statement::VarDecl {
            declared_type,
            on_error,
            ..
        } => {
            declared_type.as_deref().is_some_and(symbol_type)
                || on_error.as_deref().is_some_and(block_uses_symbol)
        }
        Statement::FunctionDef {
            params,
            returns,
            body,
            ..
        } => {
            params
                .iter()
                .filter_map(|p| p.param_type.as_deref())
                .any(symbol_type)
                || returns.as_deref().is_some_and(symbol_type)
                || block_uses_symbol(body)
        }
        Statement::StructDecl {
            fields, methods, ..
        } => {
            fields.iter().any(|f| symbol_type(&f.field_type))
                || methods.iter().any(|m| {
                    m.params
                        .iter()
                        .filter_map(|p| p.param_type.as_deref())
                        .any(symbol_type)
                        || m.returns.as_deref().is_some_and(symbol_type)
                        || block_uses_symbol(&m.body)
                })
        }
        Statement::IfStatement {
            then_block,
            else_block,
            ..
        } => block_uses_symbol(then_block) || else_block.as_deref().is_some_and(block_uses_symbol),
        Statement::ForLoop { body, .. }
        | Statement::WhileLoop { body, .. }
        | Statement::LoopStatement { body, .. }
        | Statement::OnBlock { body, .. } => block_uses_symbol(body),
        Statement::WhenBlock {
            cases, else_block, ..
        } => {
            cases.iter().any(|(_, b)| block_uses_symbol(b))
                || else_block.as_deref().is_some_and(block_uses_symbol)
        }
        Statement::PlaceIn { body, on_error, .. } => {
            block_uses_symbol(body) || on_error.as_deref().is_some_and(block_uses_symbol)
        }
        Statement::DangerAssignOnError { on_error, .. }
        | Statement::DangerCallOnError { on_error, .. }
        | Statement::ListPopOnError { on_error, .. } => block_uses_symbol(on_error),
        Statement::MemoryDecl { on_error, .. } => {
            on_error.as_deref().is_some_and(block_uses_symbol)
        }
        Statement::BlockStatement { statements, .. }
        | Statement::OnErrorBlock { statements, .. } => {
            statements.iter().any(statement_uses_symbol)
        }
        _ => false,
    }
}

pub(super) fn needed(program: &Program) -> bool {
    program.statements.iter().any(statement_uses_symbol)
}

pub(super) fn emit(out: &mut String) {
    out.push_str(include_str!("unicode_runtime.c"));
    out.push_str(
        r#"
static int sk_output_symbol_part(uint32_t value) {
    unsigned char bytes[4]; size_t length; SkUtf8Error error;
    if (!sk_utf8_encode(value, bytes, &length, &error)) {
        fprintf(stderr, "Skadi Symbol runtime error [SC-RT-352]: invalid Unicode scalar value\n");
        exit(1);
    }
    return fwrite(bytes, 1, length, stdout) == length ? 0 : 1;
}
static int sk_output_symbol(uint32_t value) {
    int status = sk_output_symbol_part(value);
    return putchar('\n') == EOF ? 1 : status;
}
"#,
    );
}

pub(super) fn emit_list_access(out: &mut String) {
    out.push_str(r#"
static uint32_t sk_symbol_list_get_u(const SkadiList_u32 *list, uint64_t index) {
    if (!list || index > SIZE_MAX || (size_t)index >= list->len) {
        fprintf(stderr, "Skadi Symbol List runtime error [SC-RT-353]: index %llu is outside list length %llu\n", (unsigned long long)index, (unsigned long long)(list ? list->len : 0));
        exit(1);
    }
    return list->data[(size_t)index];
}
static uint32_t sk_symbol_list_get_s(const SkadiList_u32 *list, int64_t index) {
    if (index < 0) {
        fprintf(stderr, "Skadi Symbol List runtime error [SC-RT-353]: index %lld is outside list length %llu\n", (long long)index, (unsigned long long)(list ? list->len : 0));
        exit(1);
    }
    return sk_symbol_list_get_u(list, (uint64_t)index);
}
static uint32_t sk_symbol_list_at_s(SkadiList_u32 list, int64_t index) { return sk_symbol_list_get_s(&list, index); }
static uint32_t sk_symbol_list_at_u(SkadiList_u32 list, uint64_t index) { return sk_symbol_list_get_u(&list, index); }
"#);
}
