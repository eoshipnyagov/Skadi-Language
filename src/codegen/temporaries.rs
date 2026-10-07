use crate::ast_nodes::{Expression, Statement};

pub(super) fn capacity(statement: &Statement, fields: usize) -> usize {
    fn count(expr: &Expression) -> usize {
        match expr {
            Expression::Call { args, .. } => 1 + args.len() + args.iter().map(count).sum::<usize>(),
            Expression::RunTask { args, .. } => 1 + args.iter().map(count).sum::<usize>(),
            Expression::WaitTask { timeout, .. } => 1 + timeout.as_deref().map(count).unwrap_or(0),
            Expression::ListLiteral(items) => {
                let children = items.iter().map(count).sum::<usize>();
                1 + children + if children != 0 { items.len() } else { 0 }
            }
            Expression::StructConstruction { fields } => {
                fields.values().map(|value| count(value)).sum()
            }
            Expression::Index { base, index } => count(base) + count(index),
            Expression::BinaryOp { left, right, .. } => {
                count(left) + right.as_deref().map(count).unwrap_or(0)
            }
            _ => 0,
        }
    }
    let n = match statement {
        Statement::VarDecl { value, .. }
        | Statement::Assignment { value, .. }
        | Statement::FieldAssignment { value, .. }
        | Statement::ListPush { value, .. } => count(value),
        Statement::IndexAssignment { index, value, .. } => count(index) + count(value),
        Statement::ExpressionStatement { expr, .. } => count(expr),
        Statement::ReturnStatement { value, .. } => value.as_deref().map(count).unwrap_or(0),
        Statement::WhileLoop { condition, .. } | Statement::IfStatement { condition, .. } => {
            count(condition)
        }
        Statement::ForLoop { condition, .. } => condition.as_deref().map(count).unwrap_or(0),
        Statement::WhenBlock {
            when_expression,
            cases,
            ..
        } => {
            count(when_expression)
                + cases
                    .iter()
                    .flat_map(|(values, _)| values)
                    .map(count)
                    .sum::<usize>()
        }
        Statement::DangerAssignOnError { args, .. } | Statement::DangerCallOnError { args, .. } => {
            1 + args.len() + args.iter().map(count).sum::<usize>()
        }
        Statement::MemoryDecl { size, .. } => count(size),
        _ => 0,
    };
    if n == 0 { 0 } else { (n + 2) * fields.max(1) }
}

pub(super) const RUNTIME: &str = r#"
typedef struct SkTempEntry SkTempEntry;
struct SkTempEntry { void *value; void *auxiliary; void (*drop)(SkTempEntry*); };
static void sk_free_text(void *ptr);
static void sk_temp_text_read_drop(SkTempEntry *entry);
typedef struct SkTempFrame {
    struct SkTempFrame *previous;
    SkTempEntry *entries;
    size_t length;
    size_t capacity;
} SkTempFrame;
static SK_THREAD_LOCAL SkTempFrame *sk_temp_current = NULL;
static SK_THREAD_LOCAL size_t sk_text_readers = 0;
static void sk_temp_begin(SkTempFrame *frame, SkTempEntry *entries, size_t capacity) {
    *frame = (SkTempFrame){sk_temp_current, entries, 0, capacity};
    sk_temp_current = frame;
}
static void sk_temp_forget(const void *value) {
    if (!value) return;
    for (SkTempFrame *frame = sk_temp_current; frame; frame = frame->previous) {
        for (size_t i = 0; i < frame->length; ++i) {
            if (frame->entries[i].drop == sk_temp_text_read_drop) continue;
            if (frame->entries[i].value == value) frame->entries[i].drop = NULL;
        }
    }
}
static void sk_temp_add(void *value, void *auxiliary, void (*drop)(SkTempEntry*)) {
    if (!sk_temp_current || (!value && !auxiliary)) return;
    if (sk_temp_current->length == sk_temp_current->capacity) {
        fprintf(stderr, "Runtime error: [SC-RT-350] compiler temporary capacity exceeded\n");
        abort();
    }
    sk_temp_current->entries[sk_temp_current->length++] = (SkTempEntry){value, auxiliary, drop};
}
static const char *sk_temp_read_text(const char *value) {
    if (!value) return value;
    if (!sk_temp_current) {
        fprintf(stderr, "Runtime error: [SC-RT-350] text read has no compiler temporary frame\n");
        abort();
    }
    sk_temp_add(NULL, (void*)value, sk_temp_text_read_drop);
    ++sk_text_readers;
    return value;
}
static bool sk_temp_defer_text(void *allocation, size_t size) {
    if (!sk_text_readers) return false;
    SkTempEntry *last_reader = NULL;
    uintptr_t start = (uintptr_t)allocation;
    // Only the allocation owner supplies a header; readers may be arbitrary strings.
    for (SkTempFrame *frame = sk_temp_current; frame; frame = frame->previous) {
        for (size_t i = frame->length; i > 0; --i) {
            SkTempEntry *entry = &frame->entries[i - 1];
            if (entry->drop != sk_temp_text_read_drop) continue;
            uintptr_t reader = (uintptr_t)entry->auxiliary;
            if (reader >= start && reader - start < size) last_reader = entry;
        }
    }
    if (!last_reader) return false;
    // LIFO cleanup releases the oldest matching reader last, even across nested calls.
    last_reader->value = allocation;
    return true;
}
static void sk_temp_text_read_drop(SkTempEntry *entry) {
    void *retired = entry->value;
    entry->drop = NULL;
    --sk_text_readers;
    if (retired) sk_free_text(retired);
}
static void sk_temp_clear(SkTempFrame *frame) {
    while (frame->length) {
        SkTempEntry *entry = &frame->entries[--frame->length];
        if (entry->drop) entry->drop(entry);
    }
}
static void sk_temp_end(SkTempFrame *frame) {
    sk_temp_clear(frame);
    sk_temp_current = frame->previous;
}
static bool sk_temp_test(bool value) {
    if (sk_temp_current) sk_temp_clear(sk_temp_current);
    return value;
}
"#;
