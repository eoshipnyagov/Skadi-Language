use std::collections::{HashMap, HashSet};

use crate::ast_nodes::{BlockStatement, BorrowMode, Expression, Program, Statement};
use crate::builtins::{Builtin, builtin_from_name};

struct FunctionContext<'a> {
    is_danger: bool,
    return_type: Option<String>,
    cleanup_parameters: &'a [crate::ast_nodes::FunctionParam],
}

#[derive(Clone, Debug)]
struct PlaceContext {
    memory_name: String,
    restore_region_var: String,
    fail_label: String,
}

#[derive(Default)]
struct CleanupScope {
    actions: Vec<String>,
    place_context: Option<String>,
    restore_region: Option<String>,
}

#[derive(Default)]
struct CodegenState {
    next_label_id: usize,
    function_returns: HashMap<String, String>,
    call_types: HashMap<String, String>,
    nominal_types: HashSet<String>,
    external_resources: HashSet<String>,
    read_only_methods: HashSet<String>,
    interrupt_handler_index: usize,
    statement_collisions: HashMap<(u32, u32), usize>,
    source_map: Vec<CodegenSourceMapEntry>,
    debug_probes: bool,
    runtime_allocation: RuntimeAllocation,
    target: CTarget,
    cleanup_scopes: Vec<CleanupScope>,
    loop_scope_depths: Vec<usize>,
    has_memory_runtime: bool,
    list_text_fields: HashMap<String, Vec<String>>,
}

impl CodegenState {
    fn next_id(&mut self) -> usize {
        let id = self.next_label_id;
        self.next_label_id += 1;
        id
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodegenSourceMapEntry {
    pub statement_id: String,
    pub statement_kind: &'static str,
    pub source_line: u32,
    pub source_col: u32,
    pub generated_start_line: u32,
    pub generated_end_line: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodegenOutput {
    pub c_code: String,
    pub source_map: Vec<CodegenSourceMapEntry>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IntWidth {
    I8,
    I16,
    #[default]
    I32,
    I64,
}

impl IntWidth {
    pub(super) fn c_type(self) -> &'static str {
        match self {
            Self::I8 => "int8_t",
            Self::I16 => "int16_t",
            Self::I32 => "int32_t",
            Self::I64 => "int64_t",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CodegenOptions {
    pub debug_probes: bool,
    pub int_width: IntWidth,
    pub target: CTarget,
    pub embedded: EmbeddedCodegenOptions,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RuntimeAllocation {
    #[default]
    Dynamic,
    Static,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EmbeddedCodegenOptions {
    pub allocation: RuntimeAllocation,
    pub task_stack_bytes: u32,
    pub task_priority: u8,
    /// -1 means no affinity; non-negative values select a platform core.
    pub task_core: i8,
}

impl Default for EmbeddedCodegenOptions {
    fn default() -> Self {
        Self {
            allocation: RuntimeAllocation::Dynamic,
            task_stack_bytes: 4096,
            task_priority: 1,
            task_core: -1,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CTarget {
    #[default]
    Desktop,
    EspIdf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ExprKind {
    Int,
    Float,
    F64,
    Bool,
    Char,
    Symbol,
    Text,
    Unknown,
}

const LIST_TYPE_MAP: [(&str, &str, &str); 22] = [
    ("Int", "SkInt", "int"),
    ("i8", "int8_t", "i8"),
    ("i16", "int16_t", "i16"),
    ("i32", "int32_t", "i32"),
    ("i64", "int64_t", "i64"),
    ("u8", "uint8_t", "u8"),
    ("u16", "uint16_t", "u16"),
    ("u32", "uint32_t", "u32"),
    ("Symbol", "uint32_t", "u32"),
    ("u64", "uint64_t", "u64"),
    ("f32", "float", "f32"),
    ("f64", "double", "f64"),
    ("bool", "bool", "bool"),
    ("char", "char", "char"),
    ("Text", "char*", "text"),
    ("Time", "int64_t", "time"),
    ("Duration", "int64_t", "duration"),
    ("ByteSize", "int64_t", "bytesize"),
    ("Angle", "float", "angle"),
    ("Vec2", "Vec2", "vec2"),
    ("Vec3", "Vec3", "vec3"),
    ("Vec4", "Vec4", "vec4"),
];

fn list_elem_from_decl(t: &str) -> Option<&str> {
    t.strip_suffix("@borrow")
        .or_else(|| t.strip_suffix("@owned"))
        .unwrap_or(t)
        .strip_suffix(" List")
        .map(str::trim)
}

fn list_meta(elem: &str) -> Option<(&'static str, &'static str)> {
    let normalized = match elem {
        "Int" => "Int",
        "Float" => "f32",
        "Bool" => "bool",
        "Char" => "char",
        "Path" => "Text",
        other => other,
    };
    LIST_TYPE_MAP
        .iter()
        .find(|(name, _, _)| *name == normalized)
        .map(|(_, c_ty, suffix)| (*c_ty, *suffix))
}

fn list_meta_dynamic(elem: &str) -> (String, String) {
    if let Some((c_ty, suffix)) = list_meta(elem) {
        return (c_ty.to_string(), suffix.to_string());
    }
    (elem.to_string(), elem.to_string())
}

fn channel_elem_from_decl(declared_type: &str) -> Option<&str> {
    let base_type = declared_type
        .strip_suffix("@owned")
        .unwrap_or(declared_type);
    base_type
        .strip_prefix("Channel(")
        .and_then(|inner| inner.strip_suffix(')'))
        .map(str::trim)
}

fn channel_type_suffix(skadi_type: &str) -> String {
    skadi_type
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '_' })
        .collect()
}

fn collect_struct_names(program: &Program) -> Vec<String> {
    program
        .statements
        .iter()
        .filter_map(|s| match s {
            Statement::StructDecl {
                name,
                is_resource: false,
                ..
            } => Some(name.clone()),
            _ => None,
        })
        .collect()
}

fn type_uses_vector(raw: &str) -> bool {
    let normalized = normalize_type_token(raw);
    if matches!(normalized.as_str(), "Vec2" | "Vec3" | "Vec4") {
        return true;
    }
    normalized
        .strip_suffix(" List")
        .map(type_uses_vector)
        .or_else(|| {
            normalized
                .strip_prefix("Task(")
                .and_then(|value| value.strip_suffix(')'))
                .map(type_uses_vector)
        })
        .or_else(|| {
            normalized
                .strip_prefix("Channel(")
                .and_then(|value| value.strip_suffix(')'))
                .map(type_uses_vector)
        })
        .unwrap_or(false)
}

fn expression_uses_vector(expr: &Expression) -> bool {
    match expr {
        Expression::Call { name, args } => {
            matches!(
                name.as_str(),
                "dot" | "length" | "length_sq" | "normalize" | "distance" | "distance_sq" | "cross"
            ) || args.iter().any(expression_uses_vector)
        }
        Expression::RunTask { args, .. } | Expression::ListLiteral(args) => {
            args.iter().any(expression_uses_vector)
        }
        Expression::Index { base, index } => {
            expression_uses_vector(base) || expression_uses_vector(index)
        }
        Expression::BinaryOp { left, right, .. } => {
            expression_uses_vector(left)
                || right
                    .as_deref()
                    .map(expression_uses_vector)
                    .unwrap_or(false)
        }
        Expression::StructConstruction { fields } => {
            fields.values().any(|value| expression_uses_vector(value))
        }
        _ => false,
    }
}

fn statements_use_vector(statements: &[Statement]) -> bool {
    let block_uses_vector = |block: &BlockStatement| statements_use_vector(&block.statements);
    statements.iter().any(|statement| match statement {
        Statement::VarDecl {
            value,
            declared_type,
            on_error,
            ..
        } => {
            declared_type
                .as_deref()
                .map(type_uses_vector)
                .unwrap_or(false)
                || expression_uses_vector(value)
                || on_error.as_deref().map(&block_uses_vector).unwrap_or(false)
        }
        Statement::MemoryDecl { size, on_error, .. } => {
            expression_uses_vector(size)
                || on_error.as_deref().map(&block_uses_vector).unwrap_or(false)
        }
        Statement::IndexAssignment { index, value, .. } => {
            expression_uses_vector(index) || expression_uses_vector(value)
        }
        Statement::Assignment { value, .. }
        | Statement::FieldAssignment { value, .. }
        | Statement::ListPush { value, .. }
        | Statement::ExpressionStatement { expr: value, .. } => expression_uses_vector(value),
        Statement::FunctionDef {
            params,
            returns,
            body,
            ..
        } => {
            params.iter().any(|param| {
                param
                    .param_type
                    .as_deref()
                    .map(type_uses_vector)
                    .unwrap_or(false)
            }) || returns.as_deref().map(type_uses_vector).unwrap_or(false)
                || block_uses_vector(body)
        }
        Statement::IfStatement {
            condition,
            then_block,
            else_block,
            ..
        } => {
            expression_uses_vector(condition)
                || block_uses_vector(then_block)
                || else_block
                    .as_deref()
                    .map(&block_uses_vector)
                    .unwrap_or(false)
        }
        Statement::ForLoop {
            initialization,
            condition,
            update,
            body,
            ..
        } => {
            initialization
                .as_deref()
                .map(expression_uses_vector)
                .unwrap_or(false)
                || condition
                    .as_deref()
                    .map(expression_uses_vector)
                    .unwrap_or(false)
                || update
                    .as_deref()
                    .map(expression_uses_vector)
                    .unwrap_or(false)
                || block_uses_vector(body)
        }
        Statement::WhenBlock {
            when_expression,
            cases,
            else_block,
            ..
        } => {
            expression_uses_vector(when_expression)
                || cases.iter().any(|(values, body)| {
                    values.iter().any(expression_uses_vector) || block_uses_vector(body)
                })
                || else_block
                    .as_deref()
                    .map(&block_uses_vector)
                    .unwrap_or(false)
        }
        Statement::WhileLoop {
            condition, body, ..
        } => expression_uses_vector(condition) || block_uses_vector(body),
        Statement::LoopStatement { body, .. } | Statement::OnBlock { body, .. } => {
            block_uses_vector(body)
        }
        Statement::StructDecl {
            fields, methods, ..
        } => {
            fields
                .iter()
                .any(|field| type_uses_vector(&field.field_type))
                || methods.iter().any(|method| {
                    method.params.iter().any(|param| {
                        param
                            .param_type
                            .as_deref()
                            .map(type_uses_vector)
                            .unwrap_or(false)
                    }) || method
                        .returns
                        .as_deref()
                        .map(type_uses_vector)
                        .unwrap_or(false)
                        || block_uses_vector(&method.body)
                })
        }
        Statement::DangerAssignOnError { args, on_error, .. }
        | Statement::DangerCallOnError { args, on_error, .. } => {
            args.iter().any(expression_uses_vector) || block_uses_vector(on_error)
        }
        Statement::ListPopOnError { on_error, .. } => block_uses_vector(on_error),
        Statement::PlaceIn { body, on_error, .. } => {
            block_uses_vector(body) || on_error.as_deref().map(&block_uses_vector).unwrap_or(false)
        }
        Statement::ReturnStatement { value, .. } => value
            .as_deref()
            .map(expression_uses_vector)
            .unwrap_or(false),
        Statement::BlockStatement { statements, .. }
        | Statement::OnErrorBlock { statements, .. } => statements_use_vector(statements),
        Statement::IncDec { .. }
        | Statement::BreakStatement { .. }
        | Statement::ContinueStatement { .. }
        | Statement::PassStatement { .. }
        | Statement::LabelDecl { .. }
        | Statement::TagDecl { .. }
        | Statement::MemoryClear { .. }
        | Statement::StopTask { .. }
        | Statement::ReturnError { .. } => false,
    })
}

pub(super) fn emit_thread_local_support(out: &mut String) {
    out.push_str("#if defined(_MSC_VER)\n");
    out.push_str("#define SK_THREAD_LOCAL __declspec(thread)\n");
    out.push_str("#else\n");
    out.push_str("#define SK_THREAD_LOCAL _Thread_local\n");
    out.push_str("#endif\n\n");
}

pub(super) fn emit_memory_runtime(out: &mut String) {
    out.push_str(
        r#"typedef union {
    long double long_double_value;
    void *pointer_value;
    int64_t integer_value;
} SkMemoryAlignment;

typedef struct SkMemoryChunk {
    unsigned char *buffer;
    size_t capacity;
    size_t offset;
    bool owns_buffer;
    struct SkMemoryChunk *next;
} SkMemoryChunk;

typedef struct SkMemoryRegion {
    SkMemoryChunk first;
    SkMemoryChunk *current;
    bool failed;
    bool allow_grow;
    bool allow_drop;
} SkMemoryRegion;

typedef struct SkAllocHeader {
    uint32_t magic;
    SkMemoryRegion *owner_region;
    size_t size;
    SkMemoryAlignment alignment;
} SkAllocHeader;

#define SK_ALLOC_MAGIC 0x534B4144u

static SK_THREAD_LOCAL SkMemoryRegion *sk_active_region = NULL;

static size_t sk_mem_align_up(size_t value, size_t alignment) {
    size_t rem = value % alignment;
    return rem == 0 ? value : (value + (alignment - rem));
}

static SkAllocHeader* sk_header_from_ptr(const void *ptr) {
    if (!ptr) return NULL;
    SkAllocHeader *header = ((SkAllocHeader*)ptr) - 1;
    if (header->magic != SK_ALLOC_MAGIC) return NULL;
    return header;
}

static SkMemoryRegion* sk_mem_set_active(SkMemoryRegion *region) {
    SkMemoryRegion *previous = sk_active_region;
    sk_active_region = region;
    return previous;
}

static SkMemoryRegion* sk_mem_current(void) {
    return sk_active_region;
}

static void sk_mem_clear_failure(SkMemoryRegion *region) {
    if (region) region->failed = false;
}

static bool sk_mem_failed(SkMemoryRegion *region) {
    return region && region->failed;
}

static void sk_mem_panic(const char *message) {
    fprintf(stderr, "Skadi memory runtime error: %s\n", message ? message : "unknown");
    exit(1);
}

static bool sk_mem_region_init_external(
    SkMemoryRegion *region,
    unsigned char *buffer,
    size_t capacity,
    bool owns_buffer,
    bool allow_grow,
    bool allow_drop
) {
    if (!region || !buffer || capacity == 0) return false;
    memset(region, 0, sizeof(*region));
    region->first.buffer = buffer;
    region->first.capacity = capacity;
    region->first.owns_buffer = owns_buffer;
    region->current = &region->first;
    region->allow_grow = allow_grow;
    region->allow_drop = allow_drop;
    return true;
}

static bool sk_mem_region_init(
    SkMemoryRegion *region,
    size_t capacity,
    bool allow_grow,
    bool allow_drop
) {
    if (!region || capacity == 0) return false;
    unsigned char *buffer = (unsigned char*)malloc(capacity);
    if (!buffer) return false;
    return sk_mem_region_init_external(
        region, buffer, capacity, true, allow_grow, allow_drop
    );
}

static void sk_mem_region_release_growth(SkMemoryRegion *region) {
    if (!region) return;
    SkMemoryChunk *chunk = region->first.next;
    while (chunk) {
        SkMemoryChunk *next = chunk->next;
        if (chunk->owns_buffer) free(chunk->buffer);
        free(chunk);
        chunk = next;
    }
    region->first.next = NULL;
    region->current = &region->first;
}

static void sk_mem_region_clear(SkMemoryRegion *region) {
    if (!region) return;
    sk_mem_region_release_growth(region);
    region->first.offset = 0;
    region->failed = false;
}

static void sk_mem_region_destroy(SkMemoryRegion *region) {
    if (!region) return;
    if (sk_active_region == region) sk_active_region = NULL;
    sk_mem_region_release_growth(region);
    if (region->first.owns_buffer) free(region->first.buffer);
    memset(region, 0, sizeof(*region));
}

static SkMemoryChunk* sk_mem_grow(SkMemoryRegion *region, size_t minimum) {
    if (!region || !region->allow_grow) return NULL;
    size_t capacity = region->first.capacity;
    if (capacity < minimum) capacity = minimum;
    while (capacity < minimum || capacity < region->current->capacity * 2) {
        if (capacity > SIZE_MAX / 2) {
            capacity = minimum;
            break;
        }
        capacity *= 2;
    }
    SkMemoryChunk *chunk = (SkMemoryChunk*)calloc(1, sizeof(*chunk));
    if (!chunk) return NULL;
    chunk->buffer = (unsigned char*)malloc(capacity);
    if (!chunk->buffer) {
        free(chunk);
        return NULL;
    }
    chunk->capacity = capacity;
    chunk->owns_buffer = true;
    region->current->next = chunk;
    region->current = chunk;
    return chunk;
}

static void* sk_alloc_bytes_in(SkMemoryRegion *region, size_t size) {
    if (size > SIZE_MAX - sizeof(SkAllocHeader)) return NULL;
    size_t total = sizeof(SkAllocHeader) + size;
    if (region) {
        SkMemoryChunk *chunk = region->current;
        size_t start = sk_mem_align_up(chunk->offset, sizeof(SkMemoryAlignment));
        if (!chunk->buffer || start > chunk->capacity || total > chunk->capacity - start) {
            chunk = sk_mem_grow(region, total + sizeof(SkMemoryAlignment));
            if (!chunk) {
                region->failed = true;
                return NULL;
            }
            start = 0;
        }
        SkAllocHeader *header = (SkAllocHeader*)(chunk->buffer + start);
        header->magic = SK_ALLOC_MAGIC;
        header->owner_region = region;
        header->size = size;
        chunk->offset = start + total;
        return (void*)(header + 1);
    }
    SkAllocHeader *header = (SkAllocHeader*)malloc(total);
    if (!header) return NULL;
    header->magic = SK_ALLOC_MAGIC;
    header->owner_region = NULL;
    header->size = size;
    return (void*)(header + 1);
}

static bool sk_mem_region_init_child(
    SkMemoryRegion *child,
    SkMemoryRegion *parent,
    size_t capacity,
    bool allow_drop
) {
    if (!child || !parent || capacity == 0) return false;
    unsigned char *buffer = (unsigned char*)sk_alloc_bytes_in(parent, capacity);
    if (!buffer) return false;
    return sk_mem_region_init_external(
        child, buffer, capacity, false, false, allow_drop
    );
}

static void* sk_alloc_bytes(size_t size) {
    return sk_alloc_bytes_in(sk_mem_current(), size);
}

static char* sk_text_alloc(size_t size) {
    return (char*)sk_alloc_bytes(size + 1);
}

static char* sk_text_dup(const char *s) {
    const char *src = s ? s : "";
    size_t n = strlen(src);
    char *out = sk_text_alloc(n);
    if (!out) return NULL;
    memcpy(out, src, n);
    out[n] = '\0';
    return out;
}

static void sk_free_text(void *ptr) {
    sk_temp_forget(ptr);
    SkAllocHeader *header = sk_header_from_ptr(ptr);
    if (!header) return;
    if (!header->owner_region && sk_temp_defer_text(ptr, header->size)) return;
    if (header->owner_region) return;
    free(header);
}

static bool sk_text_equal(const char *left, const char *right) {
    if (left == right) return true;
    if (!left || !right) return false;
    return strcmp(left, right) == 0;
}

"#,
    );
    out.push_str(super::texts::RUNTIME);
}

fn emit_list_helpers_for(out: &mut String, c_ty: &str, suffix: &str, text_fields: &[String]) {
    let owns_text = suffix == "text" || !text_fields.is_empty();
    out.push_str(&format!(
        "typedef struct {{\n    {} *data;\n    size_t len;\n    size_t cap;\n    SkMemoryRegion *owner_region;\n{}}} SkadiList_{};\n\n",
        c_ty, if owns_text { "    SkListTextStorage *text_storage;\n" } else { "" }, suffix
    ));
    out.push_str(&format!(
        "static SkadiList_{} sk_list_{}_new(void) {{\n",
        suffix, suffix
    ));
    out.push_str(&format!("    SkadiList_{} xs;\n", suffix));
    out.push_str("    xs.data = NULL;\n");
    out.push_str("    xs.len = 0;\n");
    out.push_str("    xs.cap = 0;\n");
    out.push_str("    xs.owner_region = sk_mem_current();\n");
    if owns_text {
        out.push_str("    xs.text_storage = NULL;\n");
    }
    out.push_str("    return xs;\n");
    out.push_str("}\n\n");
    if owns_text {
        // Heap snapshots are owned by slots; region snapshots retain the bump-lifetime layout.
        out.push_str(&format!(
            "static char* sk_list_{suffix}_store(SkadiList_{suffix} *xs, const char *value, bool already_stored) {{\n"
        ));
        // Reuse is proven by the caller; inspecting arbitrary string headers is unsafe.
        out.push_str("    if (already_stored && value) {\n        if (!xs->owner_region) ++sk_list_heap_node(value)->references;\n        return (char*)value;\n    }\n");
        out.push_str("    const char *src = value ? value : \"\";\n    size_t n = strlen(src);\n");
        out.push_str("    if (xs->owner_region) {\n        SkListTextStorage *node = (SkListTextStorage*)sk_alloc_bytes_in(xs->owner_region, sizeof(*node) + n + 1);\n        if (!node) return NULL;\n        memcpy(node->data, src, n + 1);\n        node->next = xs->text_storage;\n        xs->text_storage = node;\n        return node->data;\n    }\n");
        out.push_str("    SkListHeapTextStorage *node = (SkListHeapTextStorage*)sk_alloc_bytes_in(NULL, sizeof(*node) + n + 1);\n    if (!node) return NULL;\n    memcpy(node->data, src, n + 1);\n    node->references = 1;\n    return node->data;\n}\n\n");
        out.push_str(&format!("static void sk_list_{suffix}_release(SkadiList_{suffix} *xs, const char *value) {{\n    if (!xs->owner_region) sk_list_heap_release(value);\n}}\n\n"));
        out.push_str(&format!("static void sk_list_{suffix}_discard_last(SkadiList_{suffix} *xs) {{\n    if (!xs->len) return;\n"));
        if suffix == "text" {
            out.push_str("    sk_list_text_release(xs, xs->data[xs->len - 1]);\n");
        } else {
            for field in text_fields {
                out.push_str(&format!(
                    "    sk_list_{suffix}_release(xs, xs->data[xs->len - 1].{field});\n"
                ));
            }
        }
        out.push_str("    --xs->len;\n}\n\n");
    }
    if owns_text {
        out.push_str(&format!("static int sk_list_{suffix}_push_known(SkadiList_{suffix} *xs, {c_ty} v, bool already_stored) {{\n"));
    } else {
        out.push_str(&format!(
            "static int sk_list_{suffix}_push(SkadiList_{suffix} *xs, {c_ty} v) {{\n"
        ));
    }
    out.push_str("    if (xs->len == xs->cap) {\n");
    out.push_str("        size_t next = xs->cap == 0 ? 4 : xs->cap * 2;\n");
    out.push_str("        size_t bytes = next * sizeof(*xs->data);\n");
    out.push_str("        if (xs->owner_region) {\n");
    out.push_str("            void *raw = sk_alloc_bytes_in(xs->owner_region, bytes);\n");
    out.push_str("            if (!raw) return 1;\n");
    out.push_str("            if (xs->data && xs->len > 0) memcpy(raw, xs->data, xs->len * sizeof(*xs->data));\n");
    out.push_str(&format!("            xs->data = ({c_ty}*)raw;\n"));
    out.push_str("        } else {\n");
    out.push_str("            SkAllocHeader *header = sk_header_from_ptr(xs->data);\n");
    out.push_str("            size_t total = sizeof(SkAllocHeader) + bytes;\n");
    out.push_str("            if (header) {\n");
    out.push_str("                header = (SkAllocHeader*)realloc(header, total);\n");
    out.push_str("                if (!header) return 1;\n");
    out.push_str("                header->magic = SK_ALLOC_MAGIC;\n");
    out.push_str("                header->owner_region = NULL;\n");
    out.push_str("                header->size = bytes;\n");
    out.push_str("                xs->data = ");
    out.push_str(&format!("({c_ty}*)(header + 1);\n"));
    out.push_str("            } else {\n");
    out.push_str("                void *raw = sk_alloc_bytes_in(NULL, bytes);\n");
    out.push_str("                if (!raw) return 1;\n");
    out.push_str(&format!("                xs->data = ({c_ty}*)raw;\n"));
    out.push_str("            }\n");
    out.push_str("        }\n");
    out.push_str("        xs->cap = next;\n");
    out.push_str("    }\n");
    if suffix == "text" {
        out.push_str("    char *stored = sk_list_text_store(xs, v, already_stored);\n    if (!stored) return 1;\n    xs->data[xs->len++] = stored;\n");
    } else {
        for (index, field) in text_fields.iter().enumerate() {
            out.push_str(&format!("    v.{field} = sk_list_{suffix}_store(xs, v.{field}, already_stored);\n    if (!v.{field}) {{\n"));
            for previous in &text_fields[..index] {
                out.push_str(&format!(
                    "        sk_list_{suffix}_release(xs, v.{previous});\n"
                ));
            }
            out.push_str("        return 1;\n    }\n");
        }
        out.push_str("    xs->data[xs->len++] = v;\n");
    }
    out.push_str("    return 0;\n");
    out.push_str("}\n\n");
    if owns_text {
        out.push_str(&format!("static int sk_list_{suffix}_push(SkadiList_{suffix} *xs, {c_ty} value) {{ return sk_list_{suffix}_push_known(xs, value, false); }}\n\n"));
    }
    if !owns_text {
        out.push_str(&format!(
            "static int sk_list_{}_pop(SkadiList_{} *xs, {} *out) {{\n",
            suffix, suffix, c_ty
        ));
        out.push_str("    if (xs->len == 0) return 1;\n");
        out.push_str("    *out = xs->data[xs->len - 1];\n");
        out.push_str("    xs->len -= 1;\n");
        out.push_str("    return 0;\n");
        out.push_str("}\n\n");
    }
    out.push_str(&format!(
        "static void sk_list_{}_free(SkadiList_{} *xs) {{\n",
        suffix, suffix
    ));
    out.push_str("    if (!xs) return;\n");
    out.push_str("    sk_temp_forget(xs->data);\n");
    if owns_text {
        out.push_str(
            "    if (!xs->owner_region) {\n        for (size_t i = xs->len; i > 0; --i) {\n",
        );
        if suffix == "text" {
            out.push_str("            sk_list_text_release(xs, xs->data[i - 1]);\n");
        } else {
            for field in text_fields.iter().rev() {
                out.push_str(&format!(
                    "            sk_list_{suffix}_release(xs, xs->data[i - 1].{field});\n"
                ));
            }
        }
        out.push_str("        }\n    }\n    xs->text_storage = NULL;\n");
    }
    out.push_str("    if (!xs->owner_region) {\n");
    out.push_str("        SkAllocHeader *header = sk_header_from_ptr(xs->data);\n");
    out.push_str("        if (header) free(header);\n");
    out.push_str("    }\n");
    out.push_str("    xs->data = NULL;\n");
    out.push_str("    xs->len = 0;\n");
    out.push_str("    xs->cap = 0;\n");
    out.push_str("    xs->owner_region = NULL;\n");
    out.push_str("}\n\n");
    if suffix == "text" {
        out.push_str("static void sk_list_text_free_owned(SkadiList_text *xs) {\n");
        out.push_str("    if (!xs) return;\n");
        out.push_str("    sk_list_text_free(xs);\n");
        out.push_str("}\n\n");
    }
    out.push_str(&format!(
        "static {} sk_list_{}_get(const SkadiList_{} *xs, int64_t idx) {{\n",
        c_ty, suffix, suffix
    ));
    let fallback = if !matches!(c_ty, "Vec2" | "Vec3" | "Vec4")
        && LIST_TYPE_MAP
            .iter()
            .any(|(_, mapped_ty, _)| *mapped_ty == c_ty)
    {
        "0".to_string()
    } else {
        format!("({}){{0}}", c_ty)
    };
    out.push_str(&format!(
        "    if (!xs || idx < 0 || (size_t)idx >= xs->len) return {};\n",
        fallback
    ));
    out.push_str("    return xs->data[(size_t)idx];\n");
    out.push_str("}\n\n");
    out.push_str(&format!(
        "static {} sk_list_{}_set{}(SkadiList_{} *xs, int64_t idx, {} value{}) {{\n",
        if owns_text { "int" } else { "void" },
        suffix,
        if owns_text { "_known" } else { "" },
        suffix,
        if suffix == "text" {
            "const char*"
        } else {
            c_ty
        },
        if owns_text {
            ", bool already_stored"
        } else {
            ""
        }
    ));
    out.push_str("    if (!xs || idx < 0 || (uint64_t)idx >= (uint64_t)xs->len) {\n");
    out.push_str("        fprintf(stderr, \"Skadi list runtime error [SC-RT-351]: index %lld is outside list length %llu\\n\", (long long)idx, (unsigned long long)(xs ? xs->len : 0));\n");
    out.push_str("        exit(1);\n    }\n");
    if suffix == "text" {
        out.push_str("    if (already_stored && value == xs->data[(size_t)idx]) return 0;\n    char *stored = sk_list_text_store(xs, value, already_stored);\n    if (!stored) {\n        sk_mem_clear_failure(xs->owner_region);\n        return 1;\n    }\n    sk_list_text_release(xs, xs->data[(size_t)idx]);\n    xs->data[(size_t)idx] = stored;\n    return 0;\n}\n\n");
    } else {
        for (index, field) in text_fields.iter().enumerate() {
            out.push_str(&format!("    value.{field} = sk_list_{suffix}_store(xs, value.{field}, already_stored);\n    if (!value.{field}) {{\n"));
            for previous in &text_fields[..index] {
                out.push_str(&format!(
                    "        sk_list_{suffix}_release(xs, value.{previous});\n"
                ));
            }
            out.push_str("        sk_mem_clear_failure(xs->owner_region); return 1;\n    }\n");
        }
        for field in text_fields {
            out.push_str(&format!(
                "    sk_list_{suffix}_release(xs, xs->data[(size_t)idx].{field});\n"
            ));
        }
        out.push_str("    xs->data[(size_t)idx] = value;\n");
        if owns_text {
            out.push_str("    return 0;\n");
        }
        out.push_str("}\n\n");
    }
    if owns_text {
        let value_type = if suffix == "text" {
            "const char*"
        } else {
            c_ty
        };
        out.push_str(&format!("static int sk_list_{suffix}_set(SkadiList_{suffix} *xs, int64_t index, {value_type} value) {{ return sk_list_{suffix}_set_known(xs, index, value, false); }}\n\n"));
    }
    out.push_str(&format!("static void sk_list_{suffix}_forget(SkadiList_{suffix} value) {{ sk_temp_forget(value.data); }}\nstatic SkadiList_{suffix} sk_list_{suffix}_keep(SkadiList_{suffix} value) {{ sk_list_{suffix}_forget(value); return value; }}\nstatic void sk_list_{suffix}_temporary_drop(SkTempEntry *entry) {{ SkadiList_{suffix} value = {{0}}; value.data = ({c_ty}*)entry->value;"));
    if owns_text {
        out.push_str(" value.len = (size_t)(uintptr_t)entry->auxiliary;");
    }
    out.push_str(&format!(" sk_list_{suffix}_free(&value); }}\nstatic SkadiList_{suffix} sk_list_{suffix}_temporary(SkadiList_{suffix} value) {{ if (!value.owner_region) sk_temp_add(value.data, {}, sk_list_{suffix}_temporary_drop); return value; }}\n", if owns_text { "(void*)(uintptr_t)value.len" } else { "NULL" }));
    super::lists::emit_copy_helpers(out, suffix, c_ty);
    if suffix == "text" {
        out.push_str(r#"
static SkTextArgument sk_list_text_argument(const SkadiList_text *xs, int64_t index) {
    const char *value = sk_list_text_get(xs, index);
    if (!value) return sk_text_argument_sized(NULL, 0);
    // Only a proven stored slot is inspected; arbitrary Text pointers never enter here.
    size_t prefix = xs->owner_region ? sizeof(SkListTextStorage) : sizeof(SkListHeapTextStorage);
    size_t offset = xs->owner_region ? offsetof(SkListTextStorage, data) : offsetof(SkListHeapTextStorage, data);
    SkAllocHeader *header = sk_header_from_ptr((const unsigned char*)value - offset);
    return sk_text_argument_sized(value, header->size - prefix - 1);
}
static SkTextArgument sk_list_text_value_argument(SkadiList_text xs, int64_t index) {
    return sk_list_text_argument(&xs, index);
}
"#);
    }
}

fn emit_list_runtime(
    out: &mut String,
    struct_names: &[String],
    include_vectors: bool,
    text_fields: &HashMap<String, Vec<String>>,
) {
    out.push_str("typedef struct SkListTextStorage {\n    struct SkListTextStorage *next;\n    char data[];\n} SkListTextStorage;\n\n");
    out.push_str(
        r#"
typedef struct SkListHeapTextStorage {
    size_t references;
    char data[];
} SkListHeapTextStorage;
static SkListHeapTextStorage *sk_list_heap_node(const char *value) {
    return (SkListHeapTextStorage*)((unsigned char*)value - offsetof(SkListHeapTextStorage, data));
}
static void sk_list_heap_release(const char *value) {
    if (!value) return;
    SkListHeapTextStorage *node = sk_list_heap_node(value);
    if (--node->references) return;
    sk_free_text(node);
}
"#,
    );
    let mut emitted_suffixes: HashSet<String> = HashSet::new();
    for (_, c_ty, suffix) in LIST_TYPE_MAP {
        if !include_vectors && matches!(c_ty, "Vec2" | "Vec3" | "Vec4") {
            continue;
        }
        if emitted_suffixes.insert(suffix.to_string()) {
            emit_list_helpers_for(out, c_ty, suffix, &[]);
        }
    }
    for struct_name in struct_names {
        if emitted_suffixes.insert(struct_name.clone()) {
            emit_list_helpers_for(
                out,
                struct_name,
                struct_name,
                text_fields
                    .get(struct_name)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]),
            );
        }
    }
}

fn emit_text_runtime(out: &mut String) {
    out.push_str("static char sk_text_char_at(const char *s, int64_t idx) {\n");
    out.push_str("    if (!s || idx < 0) return '\\0';\n");
    out.push_str("    size_t n = strlen(s);\n");
    out.push_str("    if ((size_t)idx >= n) return '\\0';\n");
    out.push_str("    return s[(size_t)idx];\n");
    out.push_str("}\n\n");
    out.push_str("static int64_t sk_text_find(const char *s, const char *needle) {\n");
    out.push_str("    if (!s || !needle) return -1;\n");
    out.push_str("    const char *p = strstr(s, needle);\n");
    out.push_str("    if (!p) return -1;\n");
    out.push_str("    return (int64_t)(p - s);\n");
    out.push_str("}\n\n");
    out.push_str("static char* sk_text_slice_sized(const char *s, size_t length, int64_t start, int64_t end) {\n");
    out.push_str("    if (!s) return NULL;\n");
    out.push_str("    int64_t n = (int64_t)length;\n");
    out.push_str("    if (start < 0) start = 0;\n");
    out.push_str("    if (end < start) end = start;\n");
    out.push_str("    if (start > n) start = n;\n");
    out.push_str("    if (end > n) end = n;\n");
    out.push_str("    size_t len = (size_t)(end - start);\n");
    out.push_str("    char *out = sk_text_alloc(len);\n");
    out.push_str("    if (!out) return NULL;\n");
    out.push_str("    if (len > 0) {\n");
    out.push_str("        memcpy(out, s + start, len);\n");
    out.push_str("    }\n");
    out.push_str("    out[len] = '\\0';\n");
    out.push_str("    return out;\n");
    out.push_str("}\n\n");
    out.push_str("static char* sk_text_slice(const char *s, int64_t start, int64_t end) {\n    return sk_text_slice_sized(s, s ? strlen(s) : 0, start, end);\n}\n\n");
    out.push_str("static char* sk_text_binding_slice(const char *const *binding, const SkTextOwner *owner, int64_t start, int64_t end) {\n    return sk_text_slice_sized(*binding, owner->length, start, end);\n}\n\n");
    out.push_str("static char* sk_text_argument_slice(SkTextArgument value, int64_t start, int64_t end) { return sk_text_slice_sized(value.data, value.length, start, end); }\n");
    out.push_str("static char* sk_text_argument_concat(SkTextArgument a, SkTextArgument b) {\n");
    out.push_str("    const char *left = a.data ? a.data : \"\";\n");
    out.push_str("    const char *right = b.data ? b.data : \"\";\n");
    out.push_str("    size_t alen = a.length;\n");
    out.push_str("    size_t blen = b.length;\n");
    out.push_str("    char *out = sk_text_alloc(alen + blen);\n");
    out.push_str("    if (!out) return NULL;\n");
    out.push_str("    memcpy(out, left, alen);\n");
    out.push_str("    memcpy(out + alen, right, blen);\n");
    out.push_str("    out[alen + blen] = '\\0';\n");
    out.push_str("    return out;\n");
    out.push_str("}\n\n");
    out.push_str("static char* sk_text_concat(const char *a, const char *b) { return sk_text_argument_concat(sk_text_argument_raw(a), sk_text_argument_raw(b)); }\n");
}

fn emit_fs_runtime(out: &mut String, need_list: bool, need_is_dir: bool, need_join: bool) {
    if need_is_dir {
        out.push_str("static bool sk_fs_is_dir(const char *path) {\n");
        out.push_str("    if (!path) return false;\n");
        out.push_str("    struct stat st;\n");
        out.push_str("    if (stat(path, &st) != 0) return false;\n");
        out.push_str("    return S_ISDIR(st.st_mode) != 0;\n");
        out.push_str("}\n\n");
    }
    if need_list {
        out.push_str("static SkadiList_text sk_fs_list(const char *path) {\n");
        out.push_str("    SkadiList_text out = sk_list_text_new();\n");
        out.push_str("    if (!path) return out;\n");
        out.push_str("    DIR *dir = opendir(path);\n");
        out.push_str("    if (!dir) return out;\n");
        out.push_str("    struct dirent *ent;\n");
        out.push_str("    while ((ent = readdir(dir)) != NULL) {\n");
        out.push_str("        if (strcmp(ent->d_name, \".\") == 0 || strcmp(ent->d_name, \"..\") == 0) continue;\n");
        out.push_str("        (void)sk_list_text_push(&out, ent->d_name);\n");
        out.push_str("    }\n");
        out.push_str("    closedir(dir);\n");
        out.push_str("    return out;\n");
        out.push_str("}\n\n");
    }
    if need_join {
        out.push_str("static char* sk_fs_argument_join(SkTextArgument a, SkTextArgument b) {\n");
        out.push_str("    const char *left = a.data ? a.data : \"\";\n");
        out.push_str("    const char *right = b.data ? b.data : \"\";\n");
        out.push_str("    size_t alen = a.length;\n");
        out.push_str("    size_t blen = b.length;\n");
        out.push_str(
            "    bool need_sep = alen > 0 && left[alen - 1] != '/' && left[alen - 1] != '\\\\';\n",
        );
        out.push_str("    size_t n = alen + (need_sep ? 1 : 0) + blen;\n");
        out.push_str("    char *outp = sk_text_alloc(n);\n");
        out.push_str("    if (!outp) return NULL;\n");
        out.push_str("    memcpy(outp, left, alen);\n");
        out.push_str("    size_t p = alen;\n");
        out.push_str("    if (need_sep) outp[p++] = '/';\n");
        out.push_str("    memcpy(outp + p, right, blen);\n");
        out.push_str("    outp[n] = '\\0';\n");
        out.push_str("    return outp;\n");
        out.push_str("}\n\n");
        out.push_str("static char* sk_fs_join(const char *a, const char *b) { return sk_fs_argument_join(sk_text_argument_raw(a), sk_text_argument_raw(b)); }\n");
    }
}

fn emit_io_runtime(out: &mut String, needs_args_runtime: bool) {
    out.push_str(
        r#"#if defined(_WIN32)
#include <windows.h>
#include <wchar.h>
#endif
static FILE *sk_fopen_utf8(const char *path, const char *mode) {
    if (!path || !mode) return NULL;
#if defined(_WIN32)
    int length = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, path, -1, NULL, 0);
    if (length <= 0 || strlen(mode) >= 8) return NULL;
    wchar_t *wide_path = (wchar_t *)malloc((size_t)length * sizeof(wchar_t));
    if (!wide_path) return NULL;
    if (MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, path, -1, wide_path, length) != length) {
        free(wide_path);
        return NULL;
    }
    wchar_t wide_mode[8];
    size_t i = 0;
    do { wide_mode[i] = (wchar_t)(unsigned char)mode[i]; } while (mode[i++]);
    FILE *file = _wfopen(wide_path, wide_mode);
    free(wide_path);
    return file;
#else
    return fopen(path, mode);
#endif
}

"#,
    );
    out.push_str("typedef enum { FileMode_Read, FileMode_Write, FileMode_Append, FileMode_ReadWrite } SkFileMode;\n");
    out.push_str("typedef struct { FILE *handle; SkFileMode mode; } SkFile;\n\n");
    out.push_str(
        "static int sk_file_open(const char *path, SkFileMode mode, SkFile *out_file) {\n",
    );
    out.push_str("    if (!path || !out_file) return 1;\n");
    out.push_str("    out_file->handle = NULL;\n");
    out.push_str("    out_file->mode = mode;\n");
    out.push_str("    const char *native_mode = mode == FileMode_Read ? \"rb\" : mode == FileMode_Write ? \"wb\" : mode == FileMode_Append ? \"ab\" : \"r+b\";\n");
    out.push_str("    out_file->handle = sk_fopen_utf8(path, native_mode);\n");
    out.push_str("    return out_file->handle ? 0 : 1;\n");
    out.push_str("}\n\n");
    out.push_str("static int sk_file_read_all(SkFile *file, const char **out_text) {\n");
    out.push_str("    if (!file || !file->handle || !out_text || (file->mode != FileMode_Read && file->mode != FileMode_ReadWrite)) return 1;\n");
    out.push_str("    if (fseek(file->handle, 0, SEEK_END) != 0) return 1;\n");
    out.push_str("    long length = ftell(file->handle);\n");
    out.push_str("    if (length < 0 || fseek(file->handle, 0, SEEK_SET) != 0) return 1;\n");
    out.push_str("    char *buffer = sk_text_alloc((size_t)length);\n");
    out.push_str("    if (!buffer) return 1;\n");
    out.push_str("    size_t read_count = fread(buffer, 1, (size_t)length, file->handle);\n");
    out.push_str("    if (read_count != (size_t)length && ferror(file->handle)) { sk_free_text(buffer); return 1; }\n");
    out.push_str("    buffer[read_count] = '\\0';\n");
    out.push_str("    *out_text = buffer;\n");
    out.push_str("    return 0;\n");
    out.push_str("}\n\n");
    out.push_str("static int sk_file_write(SkFile *file, const char *text) {\n");
    out.push_str("    if (!file || !file->handle || (file->mode != FileMode_Write && file->mode != FileMode_Append && file->mode != FileMode_ReadWrite)) return 1;\n");
    out.push_str("    const char *data = text ? text : \"\";\n");
    out.push_str("    size_t length = strlen(data);\n");
    out.push_str("    return fwrite(data, 1, length, file->handle) == length && fflush(file->handle) == 0 ? 0 : 1;\n");
    out.push_str("}\n\n");
    out.push_str("static int sk_file_close(SkFile *file) {\n");
    out.push_str("    if (!file || !file->handle) return 1;\n");
    out.push_str("    FILE *handle = file->handle;\n");
    out.push_str("    file->handle = NULL;\n");
    out.push_str("    return fclose(handle) == 0 ? 0 : 1;\n");
    out.push_str("}\n\n");
    out.push_str("static void sk_file_destroy(SkFile *file) { if (file && file->handle) { fclose(file->handle); file->handle = NULL; } }\n");
    out.push_str("static SkFile sk_file_move(SkFile *source) { SkFile moved = *source; source->handle = NULL; return moved; }\n\n");
    out.push_str(
        "static int sk_output_text(const char *s) { printf(\"%s\\n\", s ? s : \"\"); return 0; }\n",
    );
    out.push_str(
        "static int sk_output_int(int64_t v) { printf(\"%lld\\n\", (long long)v); return 0; }\n",
    );
    out.push_str("static int sk_output_float(double v) { printf(\"%f\\n\", v); return 0; }\n");
    out.push_str("static int sk_output_uint(uint64_t v) { printf(\"%llu\\n\", (unsigned long long)v); return 0; }\n");
    out.push_str("static int sk_output_bool(bool v) { printf(\"%s\\n\", v ? \"true\" : \"false\"); return 0; }\n");
    out.push_str("static int sk_output_char(char v) { printf(\"%c\\n\", v); return 0; }\n\n");
    out.push_str("static int sk_output_text_part(const char *s) { printf(\"%s\", s ? s : \"\"); return 0; }\n");
    out.push_str(
        "static int sk_output_int_part(int64_t v) { printf(\"%lld\", (long long)v); return 0; }\n",
    );
    out.push_str("static int sk_output_float_part(double v) { printf(\"%f\", v); return 0; }\n");
    out.push_str("static int sk_output_uint_part(uint64_t v) { printf(\"%llu\", (unsigned long long)v); return 0; }\n");
    out.push_str("static int sk_output_bool_part(bool v) { printf(\"%s\", v ? \"true\" : \"false\"); return 0; }\n");
    out.push_str("static int sk_output_char_part(char v) { printf(\"%c\", v); return 0; }\n");
    out.push_str("static int sk_output_end(void) { putchar('\\n'); return 0; }\n\n");
    out.push_str("static char* sk_input(const char *prompt) {\n");
    out.push_str("    if (prompt) printf(\"%s\", prompt);\n");
    out.push_str("    char buf[4096];\n");
    out.push_str("    if (!fgets(buf, sizeof(buf), stdin)) return sk_text_dup(\"\");\n");
    out.push_str("    size_t n = strlen(buf);\n");
    out.push_str("    if (n > 0 && buf[n - 1] == '\\n') buf[n - 1] = '\\0';\n");
    out.push_str("    return sk_text_dup(buf);\n");
    out.push_str("}\n\n");
    out.push_str("static char* sk_read_file(const char *path) {\n");
    out.push_str("    FILE *f = sk_fopen_utf8(path, \"rb\");\n");
    out.push_str("    if (!f) return sk_text_dup(\"\");\n");
    out.push_str("    fseek(f, 0, SEEK_END);\n");
    out.push_str("    long n = ftell(f);\n");
    out.push_str("    fseek(f, 0, SEEK_SET);\n");
    out.push_str("    if (n < 0) { fclose(f); return sk_text_dup(\"\"); }\n");
    out.push_str("    char *buf = sk_text_alloc((size_t)n);\n");
    out.push_str("    if (!buf) { fclose(f); return NULL; }\n");
    out.push_str("    size_t r = fread(buf, 1, (size_t)n, f);\n");
    out.push_str("    buf[r] = '\\0';\n");
    out.push_str("    fclose(f);\n");
    out.push_str("    return buf;\n");
    out.push_str("}\n\n");
    out.push_str("static int sk_write_file(const char *path, const char *data) {\n");
    out.push_str("    FILE *f = sk_fopen_utf8(path, \"wb\");\n");
    out.push_str("    if (!f) return 1;\n");
    out.push_str("    size_t n = data ? strlen(data) : 0;\n");
    out.push_str("    size_t w = fwrite(data ? data : \"\", 1, n, f);\n");
    out.push_str("    int close_status = fclose(f);\n");
    out.push_str("    return w == n && close_status == 0 ? 0 : 1;\n");
    out.push_str("}\n\n");
    if needs_args_runtime {
        out.push_str("static int sk_process_argc = 0;\nstatic char **sk_process_argv = NULL;\n\n");
        out.push_str("static SkadiList_text sk_args(int argc, char **argv) {\n");
        out.push_str("    SkadiList_text out = sk_list_text_new();\n");
        out.push_str("    for (int i = 1; i < argc; ++i) {\n");
        out.push_str("        (void)sk_list_text_push(&out, argv[i] ? argv[i] : \"\");\n");
        out.push_str("    }\n");
        out.push_str("    return out;\n");
        out.push_str("}\n\n");
    }
}

fn emit_math_runtime(out: &mut String) {
    out.push_str("#ifndef M_PI\n#define M_PI 3.14159265358979323846\n#endif\n");
    out.push_str("#ifndef M_E\n#define M_E 2.71828182845904523536\n#endif\n\n");
    out.push_str(
        "static int64_t sk_math_min_int(int64_t a, int64_t b) { return a < b ? a : b; }\n",
    );
    out.push_str(
        "static int64_t sk_math_max_int(int64_t a, int64_t b) { return a > b ? a : b; }\n",
    );
    out.push_str("static int64_t sk_math_clamp_int(int64_t v, int64_t lo, int64_t hi) { return v < lo ? lo : (v > hi ? hi : v); }\n");
    out.push_str("static int64_t sk_math_sign_int(int64_t v) { return (v > 0) - (v < 0); }\n");
    out.push_str("static float sk_math_min_float(float a, float b) { return fminf(a, b); }\n");
    out.push_str("static float sk_math_max_float(float a, float b) { return fmaxf(a, b); }\n");
    out.push_str("static float sk_math_clamp_float(float v, float lo, float hi) { return v < lo ? lo : (v > hi ? hi : v); }\n");
    out.push_str(
        "static float sk_math_sign_float(float v) { return isnan(v) ? v : (float)((v > 0.0f) - (v < 0.0f)); }\n",
    );
    out.push_str("static float sk_math_fract_float(float v) { return v - floorf(v); }\n");
    out.push_str(
        "static float sk_math_lerp_float(float a, float b, float t) { return a + (b - a) * t; }\n",
    );
    out.push_str("static float sk_math_inverse_lerp_float(float a, float b, float v) { return (v - a) / (b - a); }\n");
    out.push_str("static float sk_math_remap_float(float v, float in_a, float in_b, float out_a, float out_b) { return sk_math_lerp_float(out_a, out_b, sk_math_inverse_lerp_float(in_a, in_b, v)); }\n");
    out.push_str("static float sk_math_smoothstep_float(float edge_a, float edge_b, float v) { float t = sk_math_clamp_float(sk_math_inverse_lerp_float(edge_a, edge_b, v), 0.0f, 1.0f); return t * t * (3.0f - 2.0f * t); }\n");
    out.push_str("static double sk_math_min_f64(double a, double b) { return fmin(a, b); }\n");
    out.push_str("static double sk_math_max_f64(double a, double b) { return fmax(a, b); }\n");
    out.push_str("static double sk_math_clamp_f64(double v, double lo, double hi) { return v < lo ? lo : (v > hi ? hi : v); }\n");
    out.push_str("static double sk_math_sign_f64(double v) { return isnan(v) ? v : (double)((v > 0.0) - (v < 0.0)); }\n");
    out.push_str("static double sk_math_fract_f64(double v) { return v - floor(v); }\n");
    out.push_str("static double sk_math_lerp_f64(double a, double b, double t) { return a + (b - a) * t; }\n");
    out.push_str("static double sk_math_inverse_lerp_f64(double a, double b, double v) { return (v - a) / (b - a); }\n");
    out.push_str("static double sk_math_remap_f64(double v, double in_a, double in_b, double out_a, double out_b) { return sk_math_lerp_f64(out_a, out_b, sk_math_inverse_lerp_f64(in_a, in_b, v)); }\n");
    out.push_str("static double sk_math_smoothstep_f64(double edge_a, double edge_b, double v) { double t = sk_math_clamp_f64(sk_math_inverse_lerp_f64(edge_a, edge_b, v), 0.0, 1.0); return t * t * (3.0 - 2.0 * t); }\n");
    out.push_str("static float sk_math_normalize_angle(float radians) { float wrapped = fmodf(radians + (float)M_PI, 2.0f * (float)M_PI); if (wrapped < 0.0f) wrapped += 2.0f * (float)M_PI; return wrapped - (float)M_PI; }\n\n");
}

fn emit_bit_runtime(out: &mut String) {
    out.push_str(
        "static void sk_bit_panic(const char *operation, int64_t index, int64_t width) {\n",
    );
    out.push_str("    fprintf(stderr, \"Skadi bit runtime error [SC-RT-340]: %s index %lld is outside 0..%lld\\n\", operation, (long long)index, (long long)(width - 1));\n");
    out.push_str("    exit(1);\n}\n\n");

    for (suffix, c_type, unsigned_type, bits) in [
        ("i8", "int8_t", "uint8_t", 8),
        ("i16", "int16_t", "uint16_t", 16),
        ("i32", "int32_t", "uint32_t", 32),
        ("i64", "int64_t", "uint64_t", 64),
        ("u8", "uint8_t", "uint8_t", 8),
        ("u16", "uint16_t", "uint16_t", 16),
        ("u32", "uint32_t", "uint32_t", 32),
        ("u64", "uint64_t", "uint64_t", 64),
    ] {
        emit_bit_helpers_for(out, suffix, c_type, unsigned_type, bits);
    }
    out.push('\n');
}

pub(super) fn emit_numeric_runtime(out: &mut String, int_width: IntWidth) {
    out.push_str(
        "static void sk_numeric_panic(const char *message) {\n    fprintf(stderr, \"Skadi numeric runtime error [SC-RT-350]: %s\\n\", message);\n    exit(1);\n}\n\n",
    );

    let int_spec = match int_width {
        IntWidth::I8 => ("INT8_MIN", "INT8_MAX"),
        IntWidth::I16 => ("INT16_MIN", "INT16_MAX"),
        IntWidth::I32 => ("INT32_MIN", "INT32_MAX"),
        IntWidth::I64 => ("INT64_MIN", "INT64_MAX"),
    };
    for (suffix, c_type, min, max) in [
        ("int", "SkInt", int_spec.0, int_spec.1),
        ("i8", "int8_t", "INT8_MIN", "INT8_MAX"),
        ("i16", "int16_t", "INT16_MIN", "INT16_MAX"),
        ("i32", "int32_t", "INT32_MIN", "INT32_MAX"),
        ("i64", "int64_t", "INT64_MIN", "INT64_MAX"),
    ] {
        out.push_str(&format!(
            "static {c_type} sk_num_add_{suffix}({c_type} a, {c_type} b) {{ if ((b > 0 && a > {max} - b) || (b < 0 && a < {min} - b)) sk_numeric_panic(\"integer addition overflow\"); return ({c_type})(a + b); }}\n"
        ));
        out.push_str(&format!(
            "static {c_type} sk_num_sub_{suffix}({c_type} a, {c_type} b) {{ if ((b > 0 && a < {min} + b) || (b < 0 && a > {max} + b)) sk_numeric_panic(\"integer subtraction overflow\"); return ({c_type})(a - b); }}\n"
        ));
        out.push_str(&format!(
            "static {c_type} sk_num_mul_{suffix}({c_type} a, {c_type} b) {{ if (a == 0 || b == 0) return 0; if ((a == -1 && b == {min}) || (b == -1 && a == {min})) sk_numeric_panic(\"integer multiplication overflow\"); if (a > 0 ? (b > 0 ? a > {max} / b : b < {min} / a) : (b > 0 ? a < {min} / b : a < {max} / b)) sk_numeric_panic(\"integer multiplication overflow\"); return ({c_type})(a * b); }}\n"
        ));
        out.push_str(&format!(
            "static {c_type} sk_num_div_{suffix}({c_type} a, {c_type} b) {{ if (b == 0) sk_numeric_panic(\"integer division by zero\"); if (a == {min} && b == -1) sk_numeric_panic(\"integer division overflow\"); return ({c_type})(a / b); }}\n"
        ));
        out.push_str(&format!(
            "static {c_type} sk_num_mod_{suffix}({c_type} a, {c_type} b) {{ if (b == 0) sk_numeric_panic(\"integer remainder by zero\"); if (a == {min} && b == -1) return 0; return ({c_type})(a % b); }}\n"
        ));
        out.push_str(&format!(
            "static {c_type} sk_num_neg_{suffix}({c_type} value) {{ if (value == {min}) sk_numeric_panic(\"integer negation overflow\"); return ({c_type})(-value); }}\n"
        ));
        out.push_str(&format!(
            "static {c_type} sk_num_abs_{suffix}({c_type} value) {{ if (value == {min}) sk_numeric_panic(\"integer absolute value overflow\"); return ({c_type})(value < 0 ? -value : value); }}\n"
        ));
        out.push_str(&format!(
            "static {c_type} sk_num_pow_{suffix}({c_type} base, {c_type} exponent) {{ if (exponent < 0) sk_numeric_panic(\"negative integer exponent\"); {c_type} result = 1; while (exponent > 0) {{ if (exponent & 1) result = sk_num_mul_{suffix}(result, base); exponent = ({c_type})(exponent / 2); if (exponent > 0) base = sk_num_mul_{suffix}(base, base); }} return result; }}\n"
        ));
    }

    for (suffix, c_type, max) in [
        ("u8", "uint8_t", "UINT8_MAX"),
        ("u16", "uint16_t", "UINT16_MAX"),
        ("u32", "uint32_t", "UINT32_MAX"),
        ("u64", "uint64_t", "UINT64_MAX"),
    ] {
        out.push_str(&format!(
            "static {c_type} sk_num_abs_{suffix}({c_type} value) {{ return value; }}\n"
        ));
        out.push_str(&format!(
            "static {c_type} sk_num_add_{suffix}({c_type} a, {c_type} b) {{ if (a > {max} - b) sk_numeric_panic(\"integer addition overflow\"); return ({c_type})(a + b); }}\n"
        ));
        out.push_str(&format!(
            "static {c_type} sk_num_sub_{suffix}({c_type} a, {c_type} b) {{ if (a < b) sk_numeric_panic(\"integer subtraction overflow\"); return ({c_type})(a - b); }}\n"
        ));
        out.push_str(&format!(
            "static {c_type} sk_num_mul_{suffix}({c_type} a, {c_type} b) {{ if (b != 0 && a > {max} / b) sk_numeric_panic(\"integer multiplication overflow\"); return ({c_type})(a * b); }}\n"
        ));
        out.push_str(&format!(
            "static {c_type} sk_num_div_{suffix}({c_type} a, {c_type} b) {{ if (b == 0) sk_numeric_panic(\"integer division by zero\"); return ({c_type})(a / b); }}\n"
        ));
        out.push_str(&format!(
            "static {c_type} sk_num_mod_{suffix}({c_type} a, {c_type} b) {{ if (b == 0) sk_numeric_panic(\"integer remainder by zero\"); return ({c_type})(a % b); }}\n"
        ));
        out.push_str(&format!(
            "static {c_type} sk_num_pow_{suffix}({c_type} base, {c_type} exponent) {{ {c_type} result = 1; while (exponent > 0) {{ if (exponent & 1) result = sk_num_mul_{suffix}(result, base); exponent = ({c_type})(exponent / 2); if (exponent > 0) base = sk_num_mul_{suffix}(base, base); }} return result; }}\n"
        ));
    }
    out.push('\n');
}

fn emit_wrapping_runtime(out: &mut String) {
    for (suffix, signed_type, unsigned_type, signed_min, signed_max) in [
        ("i8", "int8_t", "uint8_t", "INT8_MIN", "INT8_MAX"),
        ("i16", "int16_t", "uint16_t", "INT16_MIN", "INT16_MAX"),
        ("i32", "int32_t", "uint32_t", "INT32_MIN", "INT32_MAX"),
        ("i64", "int64_t", "uint64_t", "INT64_MIN", "INT64_MAX"),
    ] {
        out.push_str(&format!(
            "static {signed_type} sk_wrap_bits_{suffix}({unsigned_type} bits) {{ if (bits <= ({unsigned_type}){signed_max}) return ({signed_type})bits; {unsigned_type} magnitude = ({unsigned_type})(~bits + ({unsigned_type})1); if (magnitude == ({unsigned_type}){signed_max} + ({unsigned_type})1) return {signed_min}; return ({signed_type})(-({signed_type})magnitude); }}\n"
        ));
        for (operation, operator) in [("add", "+"), ("sub", "-"), ("mul", "*")] {
            out.push_str(&format!(
                "static {signed_type} sk_wrap_{operation}_{suffix}({signed_type} a, {signed_type} b) {{ {unsigned_type} bits = ({unsigned_type})((uint64_t)({unsigned_type})a {operator} (uint64_t)({unsigned_type})b); return sk_wrap_bits_{suffix}(bits); }}\n"
            ));
        }
        out.push_str(&format!(
            "static {signed_type} sk_wrap_neg_{suffix}({signed_type} value) {{ {unsigned_type} bits = ({unsigned_type})(0ULL - (uint64_t)({unsigned_type})value); return sk_wrap_bits_{suffix}(bits); }}\n"
        ));
    }
    for (suffix, unsigned_type) in [
        ("u8", "uint8_t"),
        ("u16", "uint16_t"),
        ("u32", "uint32_t"),
        ("u64", "uint64_t"),
    ] {
        for (operation, operator) in [("add", "+"), ("sub", "-"), ("mul", "*")] {
            out.push_str(&format!(
                "static {unsigned_type} sk_wrap_{operation}_{suffix}({unsigned_type} a, {unsigned_type} b) {{ return ({unsigned_type})((uint64_t)a {operator} (uint64_t)b); }}\n"
            ));
        }
        out.push_str(&format!(
            "static {unsigned_type} sk_wrap_neg_{suffix}({unsigned_type} value) {{ return ({unsigned_type})(0ULL - (uint64_t)value); }}\n"
        ));
    }
    out.push('\n');
}

fn emit_bit_helpers_for(
    out: &mut String,
    suffix: &str,
    c_type: &str,
    unsigned_type: &str,
    bits: u32,
) {
    for (name, operator) in [("and", "&"), ("or", "|"), ("xor", "^")] {
        out.push_str(&format!(
            "static {c_type} sk_bit_{name}_{suffix}({c_type} a, {c_type} b) {{ return ({c_type})(({unsigned_type})a {operator} ({unsigned_type})b); }}\n"
        ));
    }
    out.push_str(&format!(
        "static {c_type} sk_bit_not_{suffix}({c_type} value) {{ return ({c_type})(~({unsigned_type})value); }}\n"
    ));
    out.push_str(&format!(
        "static {c_type} sk_bit_shift_left_{suffix}({c_type} value, int64_t index) {{ if (index < 0 || index >= {bits}) sk_bit_panic(\"bit_shift_left\", index, {bits}); return ({c_type})(({unsigned_type})value << index); }}\n"
    ));
    out.push_str(&format!(
        "static {c_type} sk_bit_shift_right_{suffix}({c_type} value, int64_t index) {{ if (index < 0 || index >= {bits}) sk_bit_panic(\"bit_shift_right\", index, {bits}); return ({c_type})(({unsigned_type})value >> index); }}\n"
    ));
    out.push_str(&format!(
        "static bool sk_bit_is_set_{suffix}({c_type} value, int64_t index) {{ if (index < 0 || index >= {bits}) sk_bit_panic(\"bit_is_set\", index, {bits}); return ((({unsigned_type})value >> index) & 1u) != 0; }}\n"
    ));
    for (name, operator) in [("set", "|"), ("clear", "&"), ("toggle", "^")] {
        let mask = if name == "clear" {
            format!("~(({unsigned_type})1u << index)")
        } else {
            format!("(({unsigned_type})1u << index)")
        };
        out.push_str(&format!(
            "static {c_type} sk_bit_{name}_{suffix}({c_type} value, int64_t index) {{ if (index < 0 || index >= {bits}) sk_bit_panic(\"bit_{name}\", index, {bits}); return ({c_type})(({unsigned_type})value {operator} {mask}); }}\n"
        ));
    }
    out.push_str(&format!(
        "static {c_type} sk_bit_write_{suffix}({c_type} value, int64_t index, bool enabled) {{ return enabled ? sk_bit_set_{suffix}(value, index) : sk_bit_clear_{suffix}(value, index); }}\n"
    ));
}

pub(super) fn emit_vector_declarations(out: &mut String) {
    out.push_str("typedef struct { float x; float y; } Vec2;\n");
    out.push_str("typedef struct { float x; float y; float z; } Vec3;\n");
    out.push_str("typedef struct { float x; float y; float z; float w; } Vec4;\n\n");
}

fn emit_vector_runtime(out: &mut String, include_length_helpers: bool) {
    for (name, suffix, fields) in [
        ("Vec2", "vec2", &["x", "y"][..]),
        ("Vec3", "vec3", &["x", "y", "z"][..]),
        ("Vec4", "vec4", &["x", "y", "z", "w"][..]),
    ] {
        for (operation, symbol) in [("add", "+"), ("sub", "-")] {
            out.push_str(&format!(
                "static {name} sk_{suffix}_{operation}({name} a, {name} b) {{ return ({name}){{"
            ));
            for (index, field) in fields.iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                out.push_str(&format!(".{field} = a.{field} {symbol} b.{field}"));
            }
            out.push_str("}; }\n");
        }
        for (operation, symbol) in [("scale", "*"), ("div", "/")] {
            out.push_str(&format!("static {name} sk_{suffix}_{operation}({name} value, float scalar) {{ return ({name}){{"));
            for (index, field) in fields.iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                out.push_str(&format!(".{field} = value.{field} {symbol} scalar"));
            }
            out.push_str("}; }\n");
        }
        out.push_str(&format!(
            "static {name} sk_{suffix}_neg({name} value) {{ return ({name}){{"
        ));
        for (index, field) in fields.iter().enumerate() {
            if index > 0 {
                out.push_str(", ");
            }
            out.push_str(&format!(".{field} = -value.{field}"));
        }
        out.push_str("}; }\n");
        out.push_str(&format!(
            "static float sk_{suffix}_dot({name} a, {name} b) {{ return "
        ));
        for (index, field) in fields.iter().enumerate() {
            if index > 0 {
                out.push_str(" + ");
            }
            out.push_str(&format!("a.{field} * b.{field}"));
        }
        out.push_str("; }\n");
        out.push_str(&format!("static float sk_{suffix}_length_sq({name} value) {{ return sk_{suffix}_dot(value, value); }}\n"));
        out.push_str(&format!("static float sk_{suffix}_distance_sq({name} a, {name} b) {{ return sk_{suffix}_length_sq(sk_{suffix}_sub(a, b)); }}\n"));
        if include_length_helpers {
            out.push_str(&format!("static float sk_{suffix}_length({name} value) {{ return sqrtf(sk_{suffix}_length_sq(value)); }}\n"));
            out.push_str(&format!("static {name} sk_{suffix}_normalize({name} value) {{ float magnitude = sk_{suffix}_length(value); return magnitude > 0.0f ? sk_{suffix}_div(value, magnitude) : ({name}){{0}}; }}\n"));
            out.push_str(&format!("static float sk_{suffix}_distance({name} a, {name} b) {{ return sk_{suffix}_length(sk_{suffix}_sub(a, b)); }}\n"));
        }
        out.push('\n');
    }
    out.push_str("static Vec3 sk_vec3_cross(Vec3 a, Vec3 b) { return (Vec3){.x = a.y * b.z - a.z * b.y, .y = a.z * b.x - a.x * b.z, .z = a.x * b.y - a.y * b.x}; }\n\n");
}

pub(super) fn emit_time_runtime(out: &mut String, target: CTarget) {
    if target == CTarget::EspIdf {
        emit_esp_idf_time_runtime(out);
        return;
    }
    out.push_str("static void sk_time_panic(const char *message) {\n");
    out.push_str("    fprintf(stderr, \"Skadi time runtime error [SC-RT-320]: %s\\n\", message ? message : \"unknown\");\n");
    out.push_str("    abort();\n");
    out.push_str("}\n\n");
    out.push_str("static int64_t sk_time_now(void) {\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    LARGE_INTEGER frequency;\n");
    out.push_str("    LARGE_INTEGER counter;\n");
    out.push_str("    if (!QueryPerformanceFrequency(&frequency) || frequency.QuadPart <= 0) sk_time_panic(\"monotonic clock frequency query failed\");\n");
    out.push_str("    if (!QueryPerformanceCounter(&counter)) sk_time_panic(\"monotonic clock query failed\");\n");
    out.push_str("    return (int64_t)(((long double)counter.QuadPart * 1000000000.0L) / (long double)frequency.QuadPart);\n");
    out.push_str("#else\n");
    out.push_str("    struct timespec value;\n");
    out.push_str("    if (clock_gettime(CLOCK_MONOTONIC, &value) != 0) sk_time_panic(\"monotonic clock query failed\");\n");
    out.push_str("    return ((int64_t)value.tv_sec * 1000000000LL) + (int64_t)value.tv_nsec;\n");
    out.push_str("#endif\n");
    out.push_str("}\n\n");
    out.push_str("static int64_t sk_time_elapsed(int64_t started_at) {\n");
    out.push_str("    int64_t finished_at = sk_time_now();\n");
    out.push_str("    return finished_at >= started_at ? finished_at - started_at : 0;\n");
    out.push_str("}\n\n");
    out.push_str("static int64_t sk_time_sleep(int64_t duration_ns) {\n");
    out.push_str("    if (duration_ns <= 0) return 0;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    uint64_t remaining_ms = ((uint64_t)duration_ns + 999999ULL) / 1000000ULL;\n");
    out.push_str("    while (remaining_ms > 0) {\n");
    out.push_str("        DWORD chunk = remaining_ms > 0xFFFFFFFEULL ? 0xFFFFFFFEUL : (DWORD)remaining_ms;\n");
    out.push_str("        Sleep(chunk);\n");
    out.push_str("        remaining_ms -= chunk;\n");
    out.push_str("    }\n");
    out.push_str("#else\n");
    out.push_str("    struct timespec request;\n");
    out.push_str("    request.tv_sec = (time_t)(duration_ns / 1000000000LL);\n");
    out.push_str("    request.tv_nsec = (long)(duration_ns % 1000000000LL);\n");
    out.push_str("    while (nanosleep(&request, &request) != 0) {\n");
    out.push_str("        if (errno != EINTR) sk_time_panic(\"sleep failed\");\n");
    out.push_str("    }\n");
    out.push_str("#endif\n");
    out.push_str("    return 0;\n");
    out.push_str("}\n\n");
}

fn emit_esp_idf_time_runtime(out: &mut String) {
    out.push_str(
        r#"static void sk_time_panic(const char *message) {
    fprintf(stderr, "Skadi time runtime error [SC-RT-320]: %s\n", message ? message : "unknown");
    abort();
}

static int64_t sk_time_now(void) {
    return esp_timer_get_time() * 1000LL;
}

static int64_t sk_time_elapsed(int64_t started_at) {
    int64_t finished_at = sk_time_now();
    return finished_at >= started_at ? finished_at - started_at : 0;
}

static int64_t sk_time_sleep(int64_t duration_ns) {
    if (duration_ns <= 0) return 0;
    uint64_t millis = ((uint64_t)duration_ns + 999999ULL) / 1000000ULL;
    TickType_t ticks = pdMS_TO_TICKS(millis);
    if (ticks == 0) ticks = 1;
    vTaskDelay(ticks);
    return 0;
}

"#,
    );
}

fn map_function_name(name: &str) -> String {
    let name = name
        .rsplit_once('.')
        .map(|(_, unqualified)| unqualified)
        .unwrap_or(name);
    if name == "main" {
        "skadi_user_main".to_string()
    } else {
        format!("sk_user_fn_{name}")
    }
}

fn call_function_name(name: &str, declared: &HashMap<String, String>) -> String {
    let short = name.rsplit('.').next().unwrap_or(name);
    let decoded = super::names::display_name(short);
    let short = if !declared.contains_key(&format!("\0skadi:fn:{short}"))
        && declared.contains_key(&format!("\0skadi:fn:{decoded}"))
    {
        decoded.as_str()
    } else {
        short
    };
    if declared.contains_key(&format!("\0skadi:external:{short}")) {
        short.to_string()
    } else {
        map_function_name(short)
    }
}

fn has_user_main(program: &Program) -> bool {
    program
        .statements
        .iter()
        .any(|stmt| matches!(stmt, Statement::FunctionDef { name, .. } if name == "main"))
}

fn function_uses_memory_surface(stmt: &Statement) -> bool {
    match stmt {
        Statement::FunctionDef { params, body, .. } => {
            params
                .iter()
                .any(|param| param.param_type.as_deref() == Some("Memory"))
                || statement_list_uses_memory_surface(&body.statements)
        }
        Statement::StructDecl { methods, .. } => methods.iter().any(|method| {
            method
                .params
                .iter()
                .any(|param| param.param_type.as_deref() == Some("Memory"))
                || statement_list_uses_memory_surface(&method.body.statements)
        }),
        _ => false,
    }
}

fn statement_list_uses_memory_surface(statements: &[Statement]) -> bool {
    statements.iter().any(statement_uses_memory_surface)
}

fn statement_uses_memory_surface(stmt: &Statement) -> bool {
    match stmt {
        Statement::MemoryDecl { .. }
        | Statement::PlaceIn { .. }
        | Statement::MemoryClear { .. } => true,
        Statement::FunctionDef { .. } | Statement::StructDecl { .. } => {
            function_uses_memory_surface(stmt)
        }
        Statement::IfStatement {
            then_block,
            else_block,
            ..
        } => {
            statement_list_uses_memory_surface(&then_block.statements)
                || else_block
                    .as_ref()
                    .map(|block| statement_list_uses_memory_surface(&block.statements))
                    .unwrap_or(false)
        }
        Statement::ForLoop { body, .. }
        | Statement::WhileLoop { body, .. }
        | Statement::LoopStatement { body, .. } => {
            statement_list_uses_memory_surface(&body.statements)
        }
        Statement::WhenBlock {
            cases, else_block, ..
        } => {
            cases
                .iter()
                .any(|(_, block)| statement_list_uses_memory_surface(&block.statements))
                || else_block
                    .as_ref()
                    .map(|block| statement_list_uses_memory_surface(&block.statements))
                    .unwrap_or(false)
        }
        Statement::OnBlock { body, .. } => statement_list_uses_memory_surface(&body.statements),
        Statement::DangerAssignOnError { on_error, .. }
        | Statement::DangerCallOnError { on_error, .. }
        | Statement::ListPopOnError { on_error, .. } => {
            statement_list_uses_memory_surface(&on_error.statements)
        }
        Statement::BlockStatement { statements, .. }
        | Statement::OnErrorBlock { statements, .. } => {
            statement_list_uses_memory_surface(statements)
        }
        _ => false,
    }
}

fn expression_uses_task_surface(expr: &Expression) -> bool {
    match expr {
        Expression::RunTask { .. }
        | Expression::WaitTask { .. }
        | Expression::Stopping
        | Expression::TimedOut => true,
        Expression::Call { args, .. } => args.iter().any(expression_uses_task_surface),
        Expression::BinaryOp { left, right, .. } => {
            expression_uses_task_surface(left)
                || right
                    .as_deref()
                    .map(expression_uses_task_surface)
                    .unwrap_or(false)
        }
        Expression::Index { base, index } => {
            expression_uses_task_surface(base) || expression_uses_task_surface(index)
        }
        Expression::ListLiteral(items) => items.iter().any(expression_uses_task_surface),
        Expression::StructConstruction { fields } => fields
            .values()
            .any(|value| expression_uses_task_surface(value)),
        Expression::VariableReference(_)
        | Expression::EditBorrow(_)
        | Expression::ViewBorrow(_)
        | Expression::Move(_)
        | Expression::MemberAccess { .. }
        | Expression::LiteralInt(_)
        | Expression::LiteralFloat(_)
        | Expression::LiteralBool(_)
        | Expression::LiteralChar(_)
        | Expression::LiteralString(_)
        | Expression::LiteralDuration { .. }
        | Expression::LiteralByteSize { .. }
        | Expression::LiteralAngle { .. } => false,
    }
}

fn statement_uses_task_surface(stmt: &Statement) -> bool {
    match stmt {
        Statement::VarDecl {
            declared_type,
            value,
            on_error,
            ..
        } => {
            declared_type
                .as_deref()
                .map(|ty| ty == "Task" || ty.starts_with("Task("))
                .unwrap_or(false)
                || expression_uses_task_surface(value)
                || on_error
                    .as_deref()
                    .is_some_and(|block| statement_list_uses_task_surface(&block.statements))
        }
        Statement::StopTask { .. } => true,
        Statement::Assignment { value, .. }
        | Statement::FieldAssignment { value, .. }
        | Statement::ListPush { value, .. } => expression_uses_task_surface(value),
        Statement::IndexAssignment { index, value, .. } => {
            expression_uses_task_surface(index) || expression_uses_task_surface(value)
        }
        Statement::ReturnStatement { value, .. } => value
            .as_deref()
            .map(expression_uses_task_surface)
            .unwrap_or(false),
        Statement::ExpressionStatement { expr, .. } => expression_uses_task_surface(expr),
        Statement::FunctionDef { params, body, .. } => {
            params.iter().any(|param| {
                param
                    .param_type
                    .as_deref()
                    .map(|ty| ty == "Task" || ty.starts_with("Task("))
                    .unwrap_or(false)
            }) || statement_list_uses_task_surface(&body.statements)
        }
        Statement::StructDecl {
            fields, methods, ..
        } => {
            fields
                .iter()
                .any(|field| field.field_type == "Task" || field.field_type.starts_with("Task("))
                || methods
                    .iter()
                    .any(|method| statement_list_uses_task_surface(&method.body.statements))
        }
        Statement::IfStatement {
            condition,
            then_block,
            else_block,
            ..
        } => {
            expression_uses_task_surface(condition)
                || statement_list_uses_task_surface(&then_block.statements)
                || else_block
                    .as_ref()
                    .map(|block| statement_list_uses_task_surface(&block.statements))
                    .unwrap_or(false)
        }
        Statement::ForLoop {
            initialization,
            condition,
            update,
            body,
            ..
        } => {
            initialization
                .as_deref()
                .map(expression_uses_task_surface)
                .unwrap_or(false)
                || condition
                    .as_deref()
                    .map(expression_uses_task_surface)
                    .unwrap_or(false)
                || update
                    .as_deref()
                    .map(expression_uses_task_surface)
                    .unwrap_or(false)
                || statement_list_uses_task_surface(&body.statements)
        }
        Statement::WhenBlock {
            when_expression,
            cases,
            else_block,
            ..
        } => {
            expression_uses_task_surface(when_expression)
                || cases.iter().any(|(exprs, block)| {
                    exprs.iter().any(expression_uses_task_surface)
                        || statement_list_uses_task_surface(&block.statements)
                })
                || else_block
                    .as_ref()
                    .map(|block| statement_list_uses_task_surface(&block.statements))
                    .unwrap_or(false)
        }
        Statement::WhileLoop {
            condition, body, ..
        } => {
            expression_uses_task_surface(condition)
                || statement_list_uses_task_surface(&body.statements)
        }
        Statement::LoopStatement { body, .. } | Statement::OnBlock { body, .. } => {
            statement_list_uses_task_surface(&body.statements)
        }
        Statement::PlaceIn { body, on_error, .. } => {
            statement_list_uses_task_surface(&body.statements)
                || on_error
                    .as_ref()
                    .map(|block| statement_list_uses_task_surface(&block.statements))
                    .unwrap_or(false)
        }
        Statement::MemoryDecl { on_error, .. } => on_error
            .as_ref()
            .map(|block| statement_list_uses_task_surface(&block.statements))
            .unwrap_or(false),
        Statement::DangerAssignOnError { on_error, .. }
        | Statement::DangerCallOnError { on_error, .. }
        | Statement::ListPopOnError { on_error, .. } => {
            statement_list_uses_task_surface(&on_error.statements)
        }
        Statement::BlockStatement { statements, .. }
        | Statement::OnErrorBlock { statements, .. } => {
            statement_list_uses_task_surface(statements)
        }
        Statement::MemoryClear { .. }
        | Statement::ReturnError { .. }
        | Statement::IncDec { .. }
        | Statement::BreakStatement { .. }
        | Statement::ContinueStatement { .. }
        | Statement::PassStatement { .. }
        | Statement::LabelDecl { .. }
        | Statement::TagDecl { .. } => false,
    }
}

fn statement_list_uses_task_surface(statements: &[Statement]) -> bool {
    statements.iter().any(statement_uses_task_surface)
}

fn expression_uses_deferred_task_surface(expr: &Expression) -> bool {
    match expr {
        Expression::Call { name, args } => {
            name == "channel"
                || name.ends_with(".send")
                || name.ends_with(".receive")
                || name.ends_with(".send_for")
                || name.ends_with(".receive_for")
                || args.iter().any(expression_uses_deferred_task_surface)
        }
        Expression::RunTask { args, .. } => args.iter().any(expression_uses_deferred_task_surface),
        Expression::WaitTask { .. } | Expression::Stopping | Expression::TimedOut => false,
        Expression::BinaryOp { left, right, .. } => {
            expression_uses_deferred_task_surface(left)
                || right
                    .as_deref()
                    .map(expression_uses_deferred_task_surface)
                    .unwrap_or(false)
        }
        Expression::Index { base, index } => {
            expression_uses_deferred_task_surface(base)
                || expression_uses_deferred_task_surface(index)
        }
        Expression::ListLiteral(items) => items.iter().any(expression_uses_deferred_task_surface),
        Expression::StructConstruction { fields } => fields
            .values()
            .any(|value| expression_uses_deferred_task_surface(value)),
        _ => false,
    }
}

fn statement_uses_deferred_task_surface(stmt: &Statement) -> bool {
    match stmt {
        Statement::VarDecl {
            declared_type,
            value,
            on_error,
            ..
        } => {
            declared_type
                .as_deref()
                .map(|ty| ty.starts_with("Channel("))
                .unwrap_or(false)
                || expression_uses_deferred_task_surface(value)
                || on_error.as_deref().is_some_and(|block| {
                    block
                        .statements
                        .iter()
                        .any(statement_uses_deferred_task_surface)
                })
        }
        Statement::StopTask { .. } => false,
        Statement::Assignment { value, .. }
        | Statement::FieldAssignment { value, .. }
        | Statement::ListPush { value, .. } => expression_uses_deferred_task_surface(value),
        Statement::IndexAssignment { index, value, .. } => {
            expression_uses_deferred_task_surface(index)
                || expression_uses_deferred_task_surface(value)
        }
        Statement::ReturnStatement { value, .. } => value
            .as_deref()
            .map(expression_uses_deferred_task_surface)
            .unwrap_or(false),
        Statement::ExpressionStatement { expr, .. } => expression_uses_deferred_task_surface(expr),
        Statement::FunctionDef { params, body, .. } => {
            params.iter().any(|param| {
                param
                    .param_type
                    .as_deref()
                    .map(|ty| ty.starts_with("Channel("))
                    .unwrap_or(false)
            }) || body
                .statements
                .iter()
                .any(statement_uses_deferred_task_surface)
        }
        Statement::StructDecl {
            fields, methods, ..
        } => {
            fields
                .iter()
                .any(|field| field.field_type.starts_with("Channel("))
                || methods.iter().any(|method| {
                    method
                        .body
                        .statements
                        .iter()
                        .any(statement_uses_deferred_task_surface)
                })
        }
        Statement::IfStatement {
            condition,
            then_block,
            else_block,
            ..
        } => {
            expression_uses_deferred_task_surface(condition)
                || then_block
                    .statements
                    .iter()
                    .any(statement_uses_deferred_task_surface)
                || else_block
                    .as_ref()
                    .map(|block| {
                        block
                            .statements
                            .iter()
                            .any(statement_uses_deferred_task_surface)
                    })
                    .unwrap_or(false)
        }
        Statement::ForLoop {
            initialization,
            condition,
            update,
            body,
            ..
        } => {
            initialization
                .as_deref()
                .map(expression_uses_deferred_task_surface)
                .unwrap_or(false)
                || condition
                    .as_deref()
                    .map(expression_uses_deferred_task_surface)
                    .unwrap_or(false)
                || update
                    .as_deref()
                    .map(expression_uses_deferred_task_surface)
                    .unwrap_or(false)
                || body
                    .statements
                    .iter()
                    .any(statement_uses_deferred_task_surface)
        }
        Statement::WhenBlock {
            when_expression,
            cases,
            else_block,
            ..
        } => {
            expression_uses_deferred_task_surface(when_expression)
                || cases.iter().any(|(expressions, block)| {
                    expressions
                        .iter()
                        .any(expression_uses_deferred_task_surface)
                        || block
                            .statements
                            .iter()
                            .any(statement_uses_deferred_task_surface)
                })
                || else_block
                    .as_ref()
                    .map(|block| {
                        block
                            .statements
                            .iter()
                            .any(statement_uses_deferred_task_surface)
                    })
                    .unwrap_or(false)
        }
        Statement::WhileLoop {
            condition, body, ..
        } => {
            expression_uses_deferred_task_surface(condition)
                || body
                    .statements
                    .iter()
                    .any(statement_uses_deferred_task_surface)
        }
        Statement::LoopStatement { body, .. } | Statement::OnBlock { body, .. } => body
            .statements
            .iter()
            .any(statement_uses_deferred_task_surface),
        Statement::PlaceIn { body, on_error, .. } => {
            body.statements
                .iter()
                .any(statement_uses_deferred_task_surface)
                || on_error
                    .as_ref()
                    .map(|block| {
                        block
                            .statements
                            .iter()
                            .any(statement_uses_deferred_task_surface)
                    })
                    .unwrap_or(false)
        }
        Statement::MemoryDecl { on_error, .. } => on_error
            .as_ref()
            .map(|block| {
                block
                    .statements
                    .iter()
                    .any(statement_uses_deferred_task_surface)
            })
            .unwrap_or(false),
        Statement::DangerAssignOnError { on_error, .. }
        | Statement::DangerCallOnError { on_error, .. }
        | Statement::ListPopOnError { on_error, .. } => on_error
            .statements
            .iter()
            .any(statement_uses_deferred_task_surface),
        Statement::BlockStatement { statements, .. }
        | Statement::OnErrorBlock { statements, .. } => {
            statements.iter().any(statement_uses_deferred_task_surface)
        }
        _ => false,
    }
}

fn statement_list_uses_deferred_task_surface(statements: &[Statement]) -> bool {
    statements.iter().any(statement_uses_deferred_task_surface)
}

fn expression_has_non_static_channel_capacity(expression: &Expression) -> bool {
    matches!(
        expression,
        Expression::Call { name, args }
            if name == "channel"
                && !matches!(args.as_slice(), [Expression::LiteralInt(value)] if *value > 0)
    )
}

fn expression_uses_gpio_interrupt(expression: &Expression) -> bool {
    matches!(expression, Expression::Call { name, .. } if name == "interrupts.gpio")
}

pub fn ensure_codegen_supported(program: &Program) -> Result<(), String> {
    ensure_codegen_supported_with_options(program, CodegenOptions::default())
}

pub fn ensure_codegen_supported_with_options(
    program: &Program,
    options: CodegenOptions,
) -> Result<(), String> {
    for statement in &program.statements {
        if let Statement::StructDecl { name, fields, .. } = statement
            && fields
                .iter()
                .any(|field| list_elem_from_decl(&field.field_type).is_some())
        {
            return Err(format!(
                "[SC-CG-301] nested List fields in '{name}' require recursive container lowering, which is not implemented yet."
            ));
        }
    }
    if options.target == CTarget::EspIdf {
        if options.embedded.allocation == RuntimeAllocation::Static {
            let fields = super::lists::text_fields(program);
            fn dynamic_channel(
                statement: &Statement,
                fields: &HashMap<String, Vec<String>>,
            ) -> bool {
                match statement {
                    Statement::VarDecl {
                        declared_type,
                        on_error,
                        ..
                    } => {
                        declared_type
                            .as_deref()
                            .and_then(channel_elem_from_decl)
                            .is_some_and(|element| {
                                is_text_type(element)
                                    || fields.get(element).is_some_and(|fields| !fields.is_empty())
                            })
                            || on_error.as_ref().is_some_and(|body| {
                                body.statements
                                    .iter()
                                    .any(|statement| dynamic_channel(statement, fields))
                            })
                    }
                    Statement::FunctionDef { body, .. }
                    | Statement::LoopStatement { body, .. }
                    | Statement::WhileLoop { body, .. }
                    | Statement::ForLoop { body, .. } => body
                        .statements
                        .iter()
                        .any(|statement| dynamic_channel(statement, fields)),
                    Statement::PlaceIn { body, on_error, .. } => {
                        body.statements
                            .iter()
                            .any(|statement| dynamic_channel(statement, fields))
                            || on_error.as_ref().is_some_and(|body| {
                                body.statements
                                    .iter()
                                    .any(|statement| dynamic_channel(statement, fields))
                            })
                    }
                    Statement::IfStatement {
                        then_block,
                        else_block,
                        ..
                    } => {
                        then_block
                            .statements
                            .iter()
                            .any(|statement| dynamic_channel(statement, fields))
                            || else_block.as_ref().is_some_and(|body| {
                                body.statements
                                    .iter()
                                    .any(|statement| dynamic_channel(statement, fields))
                            })
                    }
                    Statement::StructDecl { methods, .. } => methods.iter().any(|method| {
                        method
                            .body
                            .statements
                            .iter()
                            .any(|statement| dynamic_channel(statement, fields))
                    }),
                    Statement::WhenBlock {
                        cases, else_block, ..
                    } => {
                        cases.iter().any(|(_, body)| {
                            body.statements
                                .iter()
                                .any(|statement| dynamic_channel(statement, fields))
                        }) || else_block.as_ref().is_some_and(|body| {
                            body.statements
                                .iter()
                                .any(|statement| dynamic_channel(statement, fields))
                        })
                    }
                    Statement::DangerAssignOnError { on_error, .. }
                    | Statement::DangerCallOnError { on_error, .. }
                    | Statement::ListPopOnError { on_error, .. } => on_error
                        .statements
                        .iter()
                        .any(|statement| dynamic_channel(statement, fields)),
                    Statement::BlockStatement { statements, .. }
                    | Statement::OnErrorBlock { statements, .. } => statements
                        .iter()
                        .any(|statement| dynamic_channel(statement, fields)),
                    _ => false,
                }
            }
            if program
                .statements
                .iter()
                .any(|statement| dynamic_channel(statement, &fields))
            {
                return Err("[SC-CG-303] static ESP-IDF channels require fixed-size payloads without Text/Path; owned text snapshots require dynamic allocation.".to_string());
            }
        }
        if options.debug_probes {
            return Err(
                "[SC-CG-303] debug probes are not supported by target 'esp32-idf'; use a host target for the current debugger."
                    .to_string(),
            );
        }
        let (uses_fs_list, uses_fs_is_dir, _) = program_uses_fs_runtime(program);
        let uses_unsupported_io = program
            .statements
            .iter()
            .any(|statement| stmt_uses_expression(statement, expression_uses_esp_unsupported_io));
        if program_uses_args_runtime(program)
            || uses_fs_list
            || uses_fs_is_dir
            || uses_unsupported_io
        {
            return Err(
                "[SC-CG-303] target 'esp32-idf' does not support args, input, file I/O, or directory inspection yet; use output and a declared native board adapter."
                    .to_string(),
            );
        }
        if program_uses_visual_runtime(program) {
            return Err(
                "[SC-CG-303] Canvas and Window do not have an ESP-IDF backend yet; use a declared native display adapter."
                    .to_string(),
            );
        }
        if options.embedded.allocation == RuntimeAllocation::Static
            && program.statements.iter().any(|statement| {
                stmt_uses_expression(statement, expression_has_non_static_channel_capacity)
            })
        {
            return Err(
                "[SC-CG-304] static embedded allocation requires channel capacity to be a positive integer literal."
                    .to_string(),
            );
        }
    } else {
        if options.embedded.allocation == RuntimeAllocation::Static {
            return Err(
                "[SC-CG-303] static Task/Channel allocation is currently available only for target 'esp32-idf'."
                    .to_string(),
            );
        }
        if program
            .statements
            .iter()
            .any(|statement| stmt_uses_expression(statement, expression_uses_gpio_interrupt))
        {
            return Err(
                "[SC-CG-303] interrupts.gpio currently requires target 'esp32-idf'.".to_string(),
            );
        }
    }

    fn literal_fits(value: i128, width: IntWidth) -> bool {
        match width {
            IntWidth::I8 => i8::try_from(value).is_ok(),
            IntWidth::I16 => i16::try_from(value).is_ok(),
            IntWidth::I32 => i32::try_from(value).is_ok(),
            IntWidth::I64 => i64::try_from(value).is_ok(),
        }
    }

    fn validate_int_expression(expr: &Expression, width: IntWidth) -> Result<(), String> {
        if let Some(value) = signed_integer_literal(expr) {
            return if literal_fits(value, width) {
                Ok(())
            } else {
                Err(format!(
                    "[SC-CG-302] Int literal {} does not fit configured {:?}; use an explicit fixed-width type or widen [numeric] int.",
                    value, width
                ))
            };
        }
        match expr {
            Expression::LiteralInt(value) if !literal_fits(*value, width) => Err(format!(
                "[SC-CG-302] Int literal {} does not fit configured {:?}; use an explicit fixed-width type or widen [numeric] int.",
                value, width
            )),
            Expression::Call { args, .. } | Expression::ListLiteral(args) => {
                for arg in args {
                    validate_int_expression(arg, width)?;
                }
                Ok(())
            }
            Expression::Index { base, index } => {
                validate_int_expression(base, width)?;
                validate_int_expression(index, width)
            }
            Expression::BinaryOp { left, right, .. } => {
                validate_int_expression(left, width)?;
                if let Some(right) = right {
                    validate_int_expression(right, width)?;
                }
                Ok(())
            }
            Expression::StructConstruction { fields } => {
                for value in fields.values() {
                    validate_int_expression(value, width)?;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn validate_statements(
        statements: &[Statement],
        width: IntWidth,
        inherited_ints: &HashSet<String>,
    ) -> Result<(), String> {
        let mut int_names = inherited_ints.clone();
        for statement in statements {
            match statement {
                Statement::VarDecl {
                    name,
                    declared_type,
                    value,
                    ..
                } => {
                    let is_int = declared_type
                        .as_deref()
                        .map(normalize_type_token)
                        .is_none_or(|ty| ty == "Int" || ty == "Int List");
                    if is_int {
                        validate_int_expression(value, width)?;
                        int_names.insert(name.clone());
                    }
                }
                Statement::Assignment { target, value, .. } if int_names.contains(target) => {
                    validate_int_expression(value, width)?;
                }
                Statement::IndexAssignment { target, value, .. } if int_names.contains(target) => {
                    validate_int_expression(value, width)?;
                }
                Statement::FunctionDef {
                    params,
                    body,
                    returns,
                    ..
                } => {
                    let mut function_ints = HashSet::new();
                    for param in params {
                        if param
                            .param_type
                            .as_deref()
                            .map(normalize_type_token)
                            .is_none_or(|ty| ty == "Int" || ty == "Int List")
                        {
                            function_ints.insert(param.name.clone());
                        }
                    }
                    validate_statements(&body.statements, width, &function_ints)?;
                    if returns.as_deref().map(normalize_type_token).as_deref() == Some("Int") {
                        for nested in &body.statements {
                            if let Statement::ReturnStatement {
                                value: Some(value), ..
                            } = nested
                            {
                                validate_int_expression(value, width)?;
                            }
                        }
                    }
                }
                Statement::StructDecl { methods, .. } => {
                    for method in methods {
                        validate_statements(&method.body.statements, width, &HashSet::new())?;
                    }
                }
                Statement::IfStatement {
                    then_block,
                    else_block,
                    ..
                } => {
                    validate_statements(&then_block.statements, width, &int_names)?;
                    if let Some(else_block) = else_block {
                        validate_statements(&else_block.statements, width, &int_names)?;
                    }
                }
                Statement::ForLoop { body, .. }
                | Statement::WhileLoop { body, .. }
                | Statement::LoopStatement { body, .. }
                | Statement::OnBlock { body, .. }
                | Statement::PlaceIn { body, .. } => {
                    validate_statements(&body.statements, width, &int_names)?;
                }
                Statement::WhenBlock {
                    cases, else_block, ..
                } => {
                    for (_, block) in cases {
                        validate_statements(&block.statements, width, &int_names)?;
                    }
                    if let Some(block) = else_block {
                        validate_statements(&block.statements, width, &int_names)?;
                    }
                }
                Statement::BlockStatement { statements, .. }
                | Statement::OnErrorBlock { statements, .. } => {
                    validate_statements(statements, width, &int_names)?;
                }
                _ => {}
            }
        }
        Ok(())
    }

    validate_statements(&program.statements, options.int_width, &HashSet::new())
}

fn collect_task_entries_from_expression(expr: &Expression, entries: &mut HashSet<String>) {
    match expr {
        Expression::RunTask { call_name, args } => {
            entries.insert(call_name.clone());
            for arg in args {
                collect_task_entries_from_expression(arg, entries);
            }
        }
        Expression::Call { args, .. } | Expression::ListLiteral(args) => {
            for arg in args {
                collect_task_entries_from_expression(arg, entries);
            }
        }
        Expression::Index { base, index } => {
            collect_task_entries_from_expression(base, entries);
            collect_task_entries_from_expression(index, entries);
        }
        Expression::BinaryOp { left, right, .. } => {
            collect_task_entries_from_expression(left, entries);
            if let Some(right) = right {
                collect_task_entries_from_expression(right, entries);
            }
        }
        Expression::StructConstruction { fields } => {
            for value in fields.values() {
                collect_task_entries_from_expression(value, entries);
            }
        }
        _ => {}
    }
}

fn collect_task_entries_from_statements(statements: &[Statement], entries: &mut HashSet<String>) {
    for stmt in statements {
        match stmt {
            Statement::VarDecl {
                value, on_error, ..
            } => {
                collect_task_entries_from_expression(value, entries);
                if let Some(on_error) = on_error {
                    collect_task_entries_from_statements(&on_error.statements, entries);
                }
            }
            Statement::IndexAssignment { index, value, .. } => {
                collect_task_entries_from_expression(index, entries);
                collect_task_entries_from_expression(value, entries);
            }
            Statement::Assignment { value, .. }
            | Statement::FieldAssignment { value, .. }
            | Statement::ListPush { value, .. }
            | Statement::ExpressionStatement { expr: value, .. } => {
                collect_task_entries_from_expression(value, entries);
            }
            Statement::ReturnStatement {
                value: Some(value), ..
            } => collect_task_entries_from_expression(value, entries),
            Statement::FunctionDef { body, .. } => {
                collect_task_entries_from_statements(&body.statements, entries)
            }
            Statement::StructDecl { methods, .. } => {
                for method in methods {
                    collect_task_entries_from_statements(&method.body.statements, entries);
                }
            }
            Statement::IfStatement {
                condition,
                then_block,
                else_block,
                ..
            } => {
                collect_task_entries_from_expression(condition, entries);
                collect_task_entries_from_statements(&then_block.statements, entries);
                if let Some(else_block) = else_block {
                    collect_task_entries_from_statements(&else_block.statements, entries);
                }
            }
            Statement::ForLoop {
                initialization,
                condition,
                update,
                body,
                ..
            } => {
                if let Some(expression) = initialization {
                    collect_task_entries_from_expression(expression, entries);
                }
                if let Some(expression) = condition {
                    collect_task_entries_from_expression(expression, entries);
                }
                if let Some(expression) = update {
                    collect_task_entries_from_expression(expression, entries);
                }
                collect_task_entries_from_statements(&body.statements, entries);
            }
            Statement::WhileLoop {
                condition, body, ..
            } => {
                collect_task_entries_from_expression(condition, entries);
                collect_task_entries_from_statements(&body.statements, entries);
            }
            Statement::LoopStatement { body, .. } | Statement::OnBlock { body, .. } => {
                collect_task_entries_from_statements(&body.statements, entries)
            }
            Statement::WhenBlock {
                when_expression,
                cases,
                else_block,
                ..
            } => {
                collect_task_entries_from_expression(when_expression, entries);
                for (expressions, block) in cases {
                    for expression in expressions {
                        collect_task_entries_from_expression(expression, entries);
                    }
                    collect_task_entries_from_statements(&block.statements, entries);
                }
                if let Some(else_block) = else_block {
                    collect_task_entries_from_statements(&else_block.statements, entries);
                }
            }
            Statement::PlaceIn { body, on_error, .. } => {
                collect_task_entries_from_statements(&body.statements, entries);
                if let Some(on_error) = on_error {
                    collect_task_entries_from_statements(&on_error.statements, entries);
                }
            }
            Statement::MemoryDecl {
                on_error: Some(on_error),
                ..
            } => collect_task_entries_from_statements(&on_error.statements, entries),
            Statement::DangerAssignOnError { args, on_error, .. }
            | Statement::DangerCallOnError { args, on_error, .. } => {
                for arg in args {
                    collect_task_entries_from_expression(arg, entries);
                }
                collect_task_entries_from_statements(&on_error.statements, entries);
            }
            Statement::ListPopOnError { on_error, .. } => {
                collect_task_entries_from_statements(&on_error.statements, entries)
            }
            Statement::BlockStatement { statements, .. }
            | Statement::OnErrorBlock { statements, .. } => {
                collect_task_entries_from_statements(statements, entries)
            }
            _ => {}
        }
    }
}

pub(super) fn collect_task_entries(program: &Program) -> HashSet<String> {
    let mut entries = HashSet::new();
    collect_task_entries_from_statements(&program.statements, &mut entries);
    entries
}

pub(super) fn emit_task_runtime(out: &mut String, options: CodegenOptions) {
    if options.target == CTarget::EspIdf {
        emit_esp_idf_task_runtime(out);
    } else {
        emit_desktop_task_runtime(out);
    }
}

fn emit_esp_idf_task_runtime(out: &mut String) {
    out.push_str(
        r#"typedef TaskHandle_t SkPlatformThread;

typedef struct SkTask SkTask;
typedef void (*SkTaskEntry)(SkTask *task, void *context);
typedef void (*SkTaskWake)(void *context);

struct SkTask {
    SkPlatformThread thread;
    void *context;
    bool started;
    bool joined;
    volatile bool stop_requested;
    volatile bool completed;
    size_t active_controls;
    SemaphoreHandle_t completion;
    portMUX_TYPE lock;
    void *wait_context;
    SkTaskWake wake_wait;
#if SKADI_STATIC_RUNTIME
    StaticTask_t task_buffer;
    StaticSemaphore_t completion_buffer;
    StackType_t stack[SKADI_TASK_STACK_BYTES] __attribute__((aligned(portBYTE_ALIGNMENT)));
    SkTaskEntry entry;
#endif
};

static SK_THREAD_LOCAL SkTask *sk_current_task = NULL;
static SK_THREAD_LOCAL bool sk_operation_timed_out_state = false;

static bool sk_operation_timed_out(void) {
    return sk_operation_timed_out_state;
}

#if !SKADI_STATIC_RUNTIME
typedef struct {
    SkTask *task;
    SkTaskEntry entry;
} SkTaskLaunch;
#endif

static void sk_task_panic(const char *code, const char *message) {
    fprintf(stderr, "Runtime error: [%s] %s\n", code, message);
    abort();
}

static void sk_task_platform_entry(void *raw) {
#if SKADI_STATIC_RUNTIME
    SkTask *task = (SkTask*)raw;
    SkTaskEntry entry = task->entry;
#else
    SkTaskLaunch *launch = (SkTaskLaunch*)raw;
    SkTask *task = launch->task;
    SkTaskEntry entry = launch->entry;
    free(launch);
#endif
    sk_current_task = task;
    entry(task, task->context);
    taskENTER_CRITICAL(&task->lock);
    task->completed = true;
    taskEXIT_CRITICAL(&task->lock);
    for (;;) {
        taskENTER_CRITICAL(&task->lock);
        bool controls_finished = task->active_controls == 0;
        taskEXIT_CRITICAL(&task->lock);
        if (controls_finished) break;
        taskYIELD();
    }
    xSemaphoreGive(task->completion);
    sk_current_task = NULL;
    vTaskSuspend(NULL);
}

static bool sk_task_start(SkTask *task, SkTaskEntry entry, void *context) {
    if (!task || !entry || !context) return false;
    memset(task, 0, sizeof(*task));
    task->context = context;
    task->lock = (portMUX_TYPE)portMUX_INITIALIZER_UNLOCKED;
#if SKADI_STATIC_RUNTIME
    task->completion = xSemaphoreCreateBinaryStatic(&task->completion_buffer);
    task->entry = entry;
#else
    task->completion = xSemaphoreCreateBinary();
#endif
    if (!task->completion) return false;
#if SKADI_STATIC_RUNTIME
    task->thread = xTaskCreateStaticPinnedToCore(
        sk_task_platform_entry,
        "skadi-task",
        SKADI_TASK_STACK_BYTES,
        task,
        SKADI_TASK_PRIORITY,
        task->stack,
        &task->task_buffer,
        SKADI_TASK_CORE
    );
    if (!task->thread) { task->completion = NULL; return false; }
#else
    SkTaskLaunch *launch = (SkTaskLaunch*)malloc(sizeof(SkTaskLaunch));
    if (!launch) { vSemaphoreDelete(task->completion); task->completion = NULL; return false; }
    launch->task = task;
    launch->entry = entry;
    BaseType_t created = xTaskCreatePinnedToCore(
        sk_task_platform_entry,
        "skadi-task",
        SKADI_TASK_STACK_BYTES,
        launch,
        SKADI_TASK_PRIORITY,
        &task->thread,
        SKADI_TASK_CORE
    );
    if (created != pdPASS) {
        free(launch);
        vSemaphoreDelete(task->completion);
        task->completion = NULL;
        return false;
    }
#endif
    task->started = true;
    return true;
}

static void sk_task_request_stop(SkTask *task) {
    if (!task || !task->started || task->joined) sk_task_panic("SC-RT-303", "invalid task state at stop");
    taskENTER_CRITICAL(&task->lock);
    task->stop_requested = true;
    TaskHandle_t thread = task->thread;
    bool should_abort = !task->completed && thread != NULL;
    if (should_abort) task->active_controls += 1;
    taskEXIT_CRITICAL(&task->lock);
    if (should_abort) {
        xTaskAbortDelay(thread);
        taskENTER_CRITICAL(&task->lock);
        task->active_controls -= 1;
        taskEXIT_CRITICAL(&task->lock);
    }
}

static bool sk_task_register_wait(void *context, SkTaskWake wake_wait) {
    SkTask *task = sk_current_task;
    if (!task) return true;
    taskENTER_CRITICAL(&task->lock);
    bool registered = !task->stop_requested;
    if (registered) { task->wait_context = context; task->wake_wait = wake_wait; }
    taskEXIT_CRITICAL(&task->lock);
    return registered;
}

static bool sk_task_finish_wait(void *context) {
    SkTask *task = sk_current_task;
    if (!task) return true;
    taskENTER_CRITICAL(&task->lock);
    bool active = !task->stop_requested;
    if (task->wait_context == context) { task->wait_context = NULL; task->wake_wait = NULL; }
    taskEXIT_CRITICAL(&task->lock);
    return active;
}

static bool sk_task_is_stopping(void) {
    SkTask *task = sk_current_task;
    if (!task) sk_task_panic("SC-RT-303", "stopping evaluated outside task context");
    taskENTER_CRITICAL(&task->lock);
    bool requested = task->stop_requested;
    taskEXIT_CRITICAL(&task->lock);
    return requested;
}

static void sk_task_join(SkTask *task) {
    if (!task || !task->started || task->joined) sk_task_panic("SC-RT-303", "invalid task state at wait");
    if (xSemaphoreTake(task->completion, portMAX_DELAY) != pdTRUE)
        sk_task_panic("SC-RT-302", "task join failed");
    vTaskDelete(task->thread);
    task->thread = NULL;
#if !SKADI_STATIC_RUNTIME
    vSemaphoreDelete(task->completion);
#endif
    task->completion = NULL;
    task->joined = true;
}

static bool sk_task_join_for(SkTask *task, int64_t timeout_ns) {
    if (!task || !task->started || task->joined) sk_task_panic("SC-RT-303", "invalid task state at timed wait");
    if (timeout_ns < 0) timeout_ns = 0;
    uint64_t millis = ((uint64_t)timeout_ns + 999999ULL) / 1000000ULL;
    TickType_t ticks = timeout_ns == 0 ? 0 : pdMS_TO_TICKS(millis);
    if (timeout_ns > 0 && ticks == 0) ticks = 1;
    if (xSemaphoreTake(task->completion, ticks) != pdTRUE) return false;
    vTaskDelete(task->thread);
    task->thread = NULL;
#if !SKADI_STATIC_RUNTIME
    vSemaphoreDelete(task->completion);
#endif
    task->completion = NULL;
    task->joined = true;
    return true;
}

static void sk_task_release_context(SkTask *task) {
    if (!task || !task->joined || !task->context) sk_task_panic("SC-RT-303", "invalid task state at context release");
#if !SKADI_STATIC_RUNTIME
    free(task->context);
#endif
    task->context = NULL;
}

"#,
    );
}

fn emit_desktop_task_runtime(out: &mut String) {
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("typedef HANDLE SkPlatformThread;\n");
    out.push_str("#else\n");
    out.push_str("typedef pthread_t SkPlatformThread;\n");
    out.push_str("#endif\n\n");
    out.push_str("typedef struct SkTask SkTask;\n");
    out.push_str("typedef void (*SkTaskEntry)(SkTask *task, void *context);\n\n");
    out.push_str("typedef void (*SkTaskWake)(void *context);\n\n");
    out.push_str("struct SkTask {\n");
    out.push_str("    SkPlatformThread thread;\n");
    out.push_str("    void *context;\n");
    out.push_str("    bool started;\n");
    out.push_str("    bool joined;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    CRITICAL_SECTION stop_lock;\n");
    out.push_str("    volatile LONG stop_requested;\n");
    out.push_str("#else\n");
    out.push_str("    pthread_mutex_t stop_mutex;\n");
    out.push_str("    pthread_cond_t completed_cv;\n");
    out.push_str("    bool stop_requested;\n");
    out.push_str("    bool completed;\n");
    out.push_str("#endif\n");
    out.push_str("    void *wait_context;\n");
    out.push_str("    SkTaskWake wake_wait;\n");
    out.push_str("};\n\n");
    out.push_str("static SK_THREAD_LOCAL SkTask *sk_current_task = NULL;\n");
    out.push_str("static SK_THREAD_LOCAL bool sk_operation_timed_out_state = false;\n\n");
    out.push_str("static bool sk_operation_timed_out(void) {\n");
    out.push_str("    return sk_operation_timed_out_state;\n");
    out.push_str("}\n\n");
    out.push_str("typedef struct {\n");
    out.push_str("    SkTask *task;\n");
    out.push_str("    SkTaskEntry entry;\n");
    out.push_str("} SkTaskLaunch;\n\n");
    out.push_str("static void sk_task_panic(const char *code, const char *message);\n\n");
    out.push_str("static void sk_task_mark_completed(SkTask *task) {\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    (void)task;\n");
    out.push_str("#else\n");
    out.push_str("    if (pthread_mutex_lock(&task->stop_mutex) != 0) sk_task_panic(\"SC-RT-305\", \"task completion synchronization failed\");\n");
    out.push_str("    task->completed = true;\n");
    out.push_str("    if (pthread_cond_broadcast(&task->completed_cv) != 0) sk_task_panic(\"SC-RT-305\", \"task completion notification failed\");\n");
    out.push_str("    if (pthread_mutex_unlock(&task->stop_mutex) != 0) sk_task_panic(\"SC-RT-305\", \"task completion synchronization failed\");\n");
    out.push_str("#endif\n");
    out.push_str("}\n\n");
    out.push_str("static void sk_task_panic(const char *code, const char *message) {\n");
    out.push_str("    fprintf(stderr, \"Runtime error: [%s] %s\\n\", code, message);\n");
    out.push_str("    exit(1);\n");
    out.push_str("}\n\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("static DWORD WINAPI sk_task_platform_entry(LPVOID raw) {\n");
    out.push_str("    SkTaskLaunch *launch = (SkTaskLaunch*)raw;\n");
    out.push_str("    SkTask *task = launch->task;\n");
    out.push_str("    SkTaskEntry entry = launch->entry;\n");
    out.push_str("    free(launch);\n");
    out.push_str("    sk_current_task = task;\n");
    out.push_str("    entry(task, task->context);\n");
    out.push_str("    sk_task_mark_completed(task);\n");
    out.push_str("    sk_current_task = NULL;\n");
    out.push_str("    return 0;\n");
    out.push_str("}\n");
    out.push_str("#else\n");
    out.push_str("static void* sk_task_platform_entry(void *raw) {\n");
    out.push_str("    SkTaskLaunch *launch = (SkTaskLaunch*)raw;\n");
    out.push_str("    SkTask *task = launch->task;\n");
    out.push_str("    SkTaskEntry entry = launch->entry;\n");
    out.push_str("    free(launch);\n");
    out.push_str("    sk_current_task = task;\n");
    out.push_str("    entry(task, task->context);\n");
    out.push_str("    sk_task_mark_completed(task);\n");
    out.push_str("    sk_current_task = NULL;\n");
    out.push_str("    return NULL;\n");
    out.push_str("}\n");
    out.push_str("#endif\n\n");
    out.push_str("static bool sk_task_start(SkTask *task, SkTaskEntry entry, void *context) {\n");
    out.push_str("    if (!task || !entry || !context) return false;\n");
    out.push_str("    task->context = context;\n");
    out.push_str("    task->started = false;\n");
    out.push_str("    task->joined = false;\n");
    out.push_str("    task->wait_context = NULL;\n");
    out.push_str("    task->wake_wait = NULL;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    InitializeCriticalSection(&task->stop_lock);\n");
    out.push_str("    task->stop_requested = 0;\n");
    out.push_str("#else\n");
    out.push_str("    task->stop_requested = false;\n");
    out.push_str("    task->completed = false;\n");
    out.push_str("    if (pthread_mutex_init(&task->stop_mutex, NULL) != 0) return false;\n");
    out.push_str("    if (pthread_cond_init(&task->completed_cv, NULL) != 0) { pthread_mutex_destroy(&task->stop_mutex); return false; }\n");
    out.push_str("#endif\n");
    out.push_str("    SkTaskLaunch *launch = (SkTaskLaunch*)malloc(sizeof(SkTaskLaunch));\n");
    out.push_str("    if (!launch) {\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("        DeleteCriticalSection(&task->stop_lock);\n");
    out.push_str("#else\n");
    out.push_str("        pthread_cond_destroy(&task->completed_cv); pthread_mutex_destroy(&task->stop_mutex);\n");
    out.push_str("#endif\n");
    out.push_str("        return false;\n");
    out.push_str("    }\n");
    out.push_str("    launch->task = task;\n");
    out.push_str("    launch->entry = entry;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str(
        "    task->thread = CreateThread(NULL, 0, sk_task_platform_entry, launch, 0, NULL);\n",
    );
    out.push_str("    if (!task->thread) { free(launch); DeleteCriticalSection(&task->stop_lock); return false; }\n");
    out.push_str("#else\n");
    out.push_str("    if (pthread_create(&task->thread, NULL, sk_task_platform_entry, launch) != 0) { free(launch); pthread_cond_destroy(&task->completed_cv); pthread_mutex_destroy(&task->stop_mutex); return false; }\n");
    out.push_str("#endif\n");
    out.push_str("    task->started = true;\n");
    out.push_str("    return true;\n");
    out.push_str("}\n\n");
    out.push_str("static void sk_task_request_stop(SkTask *task) {\n");
    out.push_str("    if (!task || !task->started || task->joined) sk_task_panic(\"SC-RT-303\", \"invalid task state at stop\");\n");
    out.push_str("    void *wait_context = NULL;\n");
    out.push_str("    SkTaskWake wake_wait = NULL;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    EnterCriticalSection(&task->stop_lock);\n");
    out.push_str("    InterlockedExchange(&task->stop_requested, 1);\n");
    out.push_str("    wait_context = task->wait_context;\n");
    out.push_str("    wake_wait = task->wake_wait;\n");
    out.push_str("    LeaveCriticalSection(&task->stop_lock);\n");
    out.push_str("#else\n");
    out.push_str("    if (pthread_mutex_lock(&task->stop_mutex) != 0) sk_task_panic(\"SC-RT-304\", \"task stop synchronization failed\");\n");
    out.push_str("    task->stop_requested = true;\n");
    out.push_str("    wait_context = task->wait_context;\n");
    out.push_str("    wake_wait = task->wake_wait;\n");
    out.push_str("    if (pthread_mutex_unlock(&task->stop_mutex) != 0) sk_task_panic(\"SC-RT-304\", \"task stop synchronization failed\");\n");
    out.push_str("#endif\n");
    out.push_str("    if (wake_wait && wait_context) wake_wait(wait_context);\n");
    out.push_str("}\n\n");
    out.push_str("static bool sk_task_register_wait(void *context, SkTaskWake wake_wait) {\n");
    out.push_str("    SkTask *task = sk_current_task;\n");
    out.push_str("    if (!task) return true;\n");
    out.push_str("    bool registered = false;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    EnterCriticalSection(&task->stop_lock);\n");
    out.push_str("    if (InterlockedCompareExchange(&task->stop_requested, 0, 0) == 0) { task->wait_context = context; task->wake_wait = wake_wait; registered = true; }\n");
    out.push_str("    LeaveCriticalSection(&task->stop_lock);\n");
    out.push_str("#else\n");
    out.push_str("    if (pthread_mutex_lock(&task->stop_mutex) != 0) sk_task_panic(\"SC-RT-304\", \"task wait registration failed\");\n");
    out.push_str("    if (!task->stop_requested) { task->wait_context = context; task->wake_wait = wake_wait; registered = true; }\n");
    out.push_str("    if (pthread_mutex_unlock(&task->stop_mutex) != 0) sk_task_panic(\"SC-RT-304\", \"task wait registration failed\");\n");
    out.push_str("#endif\n");
    out.push_str("    return registered;\n");
    out.push_str("}\n\n");
    out.push_str("static bool sk_task_finish_wait(void *context) {\n");
    out.push_str("    SkTask *task = sk_current_task;\n");
    out.push_str("    if (!task) return true;\n");
    out.push_str("    bool active = true;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    EnterCriticalSection(&task->stop_lock);\n");
    out.push_str("    active = InterlockedCompareExchange(&task->stop_requested, 0, 0) == 0;\n");
    out.push_str("    if (task->wait_context == context) { task->wait_context = NULL; task->wake_wait = NULL; }\n");
    out.push_str("    LeaveCriticalSection(&task->stop_lock);\n");
    out.push_str("#else\n");
    out.push_str("    if (pthread_mutex_lock(&task->stop_mutex) != 0) sk_task_panic(\"SC-RT-304\", \"task wait completion failed\");\n");
    out.push_str("    active = !task->stop_requested;\n");
    out.push_str("    if (task->wait_context == context) { task->wait_context = NULL; task->wake_wait = NULL; }\n");
    out.push_str("    if (pthread_mutex_unlock(&task->stop_mutex) != 0) sk_task_panic(\"SC-RT-304\", \"task wait completion failed\");\n");
    out.push_str("#endif\n");
    out.push_str("    return active;\n");
    out.push_str("}\n\n");
    out.push_str("static bool sk_task_is_stopping(void) {\n");
    out.push_str("    SkTask *task = sk_current_task;\n");
    out.push_str("    if (!task) sk_task_panic(\"SC-RT-303\", \"stopping evaluated outside task context\");\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    return InterlockedCompareExchange(&task->stop_requested, 0, 0) != 0;\n");
    out.push_str("#else\n");
    out.push_str("    if (pthread_mutex_lock(&task->stop_mutex) != 0) sk_task_panic(\"SC-RT-304\", \"task stop synchronization failed\");\n");
    out.push_str("    bool requested = task->stop_requested;\n");
    out.push_str("    if (pthread_mutex_unlock(&task->stop_mutex) != 0) sk_task_panic(\"SC-RT-304\", \"task stop synchronization failed\");\n");
    out.push_str("    return requested;\n");
    out.push_str("#endif\n");
    out.push_str("}\n\n");
    out.push_str("static void sk_task_join(SkTask *task) {\n");
    out.push_str("    if (!task || !task->started || task->joined) sk_task_panic(\"SC-RT-303\", \"invalid task state at wait\");\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    if (WaitForSingleObject(task->thread, INFINITE) != WAIT_OBJECT_0) sk_task_panic(\"SC-RT-302\", \"task join failed\");\n");
    out.push_str("    CloseHandle(task->thread);\n");
    out.push_str("    DeleteCriticalSection(&task->stop_lock);\n");
    out.push_str("#else\n");
    out.push_str("    if (pthread_join(task->thread, NULL) != 0) sk_task_panic(\"SC-RT-302\", \"task join failed\");\n");
    out.push_str("    if (pthread_cond_destroy(&task->completed_cv) != 0) sk_task_panic(\"SC-RT-305\", \"task completion synchronization teardown failed\");\n");
    out.push_str("    if (pthread_mutex_destroy(&task->stop_mutex) != 0) sk_task_panic(\"SC-RT-304\", \"task stop synchronization teardown failed\");\n");
    out.push_str("#endif\n");
    out.push_str("    task->joined = true;\n");
    out.push_str("}\n\n");
    out.push_str("static bool sk_task_join_for(SkTask *task, int64_t timeout_ns) {\n");
    out.push_str("    if (!task || !task->started || task->joined) sk_task_panic(\"SC-RT-303\", \"invalid task state at timed wait\");\n");
    out.push_str("    if (timeout_ns < 0) timeout_ns = 0;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    uint64_t rounded_ms = timeout_ns == 0 ? 0 : ((uint64_t)timeout_ns + 999999ULL) / 1000000ULL;\n");
    out.push_str("    ULONGLONG deadline = GetTickCount64() + rounded_ms;\n");
    out.push_str("    for (;;) {\n");
    out.push_str("        ULONGLONG now = GetTickCount64();\n");
    out.push_str(
        "        uint64_t remaining = now >= deadline ? 0 : (uint64_t)(deadline - now);\n",
    );
    out.push_str("        DWORD timeout_ms = remaining >= (uint64_t)(INFINITE - 1) ? INFINITE - 1 : (DWORD)remaining;\n");
    out.push_str("        DWORD result = WaitForSingleObject(task->thread, timeout_ms);\n");
    out.push_str("        if (result == WAIT_OBJECT_0) break;\n");
    out.push_str(
        "        if (result == WAIT_TIMEOUT && GetTickCount64() >= deadline) return false;\n",
    );
    out.push_str("        if (result != WAIT_TIMEOUT) sk_task_panic(\"SC-RT-302\", \"timed task wait failed\");\n");
    out.push_str("    }\n");
    out.push_str("#else\n");
    out.push_str("    struct timespec deadline;\n");
    out.push_str("    if (clock_gettime(CLOCK_REALTIME, &deadline) != 0) sk_task_panic(\"SC-RT-305\", \"task deadline clock read failed\");\n");
    out.push_str("    deadline.tv_sec += (time_t)(timeout_ns / 1000000000LL);\n");
    out.push_str("    deadline.tv_nsec += (long)(timeout_ns % 1000000000LL);\n");
    out.push_str("    if (deadline.tv_nsec >= 1000000000L) { deadline.tv_sec += 1; deadline.tv_nsec -= 1000000000L; }\n");
    out.push_str("    if (pthread_mutex_lock(&task->stop_mutex) != 0) sk_task_panic(\"SC-RT-305\", \"task completion synchronization failed\");\n");
    out.push_str("    while (!task->completed) {\n");
    out.push_str(
        "        if (timeout_ns == 0) { pthread_mutex_unlock(&task->stop_mutex); return false; }\n",
    );
    out.push_str("        int wait_result = pthread_cond_timedwait(&task->completed_cv, &task->stop_mutex, &deadline);\n");
    out.push_str("        if (wait_result == ETIMEDOUT && !task->completed) { pthread_mutex_unlock(&task->stop_mutex); return false; }\n");
    out.push_str("        if (wait_result != 0 && wait_result != ETIMEDOUT) { pthread_mutex_unlock(&task->stop_mutex); sk_task_panic(\"SC-RT-305\", \"timed task wait failed\"); }\n");
    out.push_str("    }\n");
    out.push_str("    if (pthread_mutex_unlock(&task->stop_mutex) != 0) sk_task_panic(\"SC-RT-305\", \"task completion synchronization failed\");\n");
    out.push_str("#endif\n");
    out.push_str("    sk_task_join(task);\n");
    out.push_str("    return true;\n");
    out.push_str("}\n\n");
    out.push_str("static void sk_task_release_context(SkTask *task) {\n");
    out.push_str("    if (!task || !task->joined || !task->context) sk_task_panic(\"SC-RT-303\", \"invalid task state at context release\");\n");
    out.push_str("    free(task->context);\n");
    out.push_str("    task->context = NULL;\n");
    out.push_str("}\n\n");
}

pub(super) fn emit_channel_runtime(out: &mut String, options: CodegenOptions) {
    if options.target == CTarget::EspIdf {
        emit_esp_idf_channel_runtime(out);
    } else {
        emit_desktop_channel_runtime(out, false);
    }
}

pub(super) fn emit_unicode_channel_runtime(out: &mut String) {
    emit_desktop_channel_runtime(out, true);
}

fn emit_esp_idf_channel_runtime(out: &mut String) {
    out.push_str(
        r#"typedef enum {
    SK_CHANNEL_OK = 0,
    SK_CHANNEL_CLOSED = 1,
    SK_CHANNEL_CANCELLED = 2,
    SK_CHANNEL_TIMED_OUT = 3,
    SK_CHANNEL_NO_MEMORY = 4
} SkChannelStatus;

typedef struct SkChannel {
    void (*drop_value)(void*);
    QueueHandle_t queue;
    size_t capacity;
    size_t element_size;
    volatile bool closed;
    size_t active_senders;
    portMUX_TYPE lock;
    bool owns_storage;
} SkChannel;

static void sk_channel_panic(const char *code, const char *message) {
    fprintf(stderr, "Runtime error: [%s] %s\n", code, message);
    abort();
}

static TickType_t sk_channel_timeout_ticks(int64_t timeout_ns) {
    if (timeout_ns < 0) return portMAX_DELAY;
    if (timeout_ns == 0) return 0;
    uint64_t millis = ((uint64_t)timeout_ns + 999999ULL) / 1000000ULL;
    TickType_t ticks = pdMS_TO_TICKS(millis);
    return ticks == 0 ? 1 : ticks;
}

#ifndef SKADI_CHANNEL_POLL_TICKS
#define SKADI_CHANNEL_POLL_TICKS 1
#endif

static TickType_t sk_channel_wait_slice(TickType_t remaining) {
    TickType_t slice = SKADI_CHANNEL_POLL_TICKS == 0 ? 1 : SKADI_CHANNEL_POLL_TICKS;
    return remaining == portMAX_DELAY || remaining > slice ? slice : remaining;
}

static SkChannel* sk_channel_create(int64_t capacity_value, size_t element_size) {
    if (capacity_value <= 0 || element_size == 0 || (uint64_t)capacity_value > SIZE_MAX / element_size)
        sk_channel_panic("SC-RT-312", "channel capacity must be positive and fit addressable memory");
    SkChannel *channel = (SkChannel*)calloc(1, sizeof(SkChannel));
    if (!channel) sk_channel_panic("SC-RT-311", "channel allocation failed");
    channel->capacity = (size_t)capacity_value;
    channel->element_size = element_size;
    channel->lock = (portMUX_TYPE)portMUX_INITIALIZER_UNLOCKED;
    channel->owns_storage = true;
    channel->queue = xQueueCreate((UBaseType_t)channel->capacity, (UBaseType_t)element_size);
    if (!channel->queue) { free(channel); sk_channel_panic("SC-RT-311", "channel queue allocation failed"); }
    return channel;
}

static SkChannel* sk_channel_create_static(
    SkChannel *channel,
    StaticQueue_t *queue_storage,
    uint8_t *item_storage,
    int64_t capacity_value,
    size_t element_size
) {
    if (!channel || !queue_storage || !item_storage || capacity_value <= 0 || element_size == 0
        || (uint64_t)capacity_value > SIZE_MAX / element_size)
        sk_channel_panic("SC-RT-312", "static channel capacity must be positive and fit addressable memory");
    memset(channel, 0, sizeof(*channel));
    channel->capacity = (size_t)capacity_value;
    channel->element_size = element_size;
    channel->lock = (portMUX_TYPE)portMUX_INITIALIZER_UNLOCKED;
    channel->owns_storage = false;
    channel->queue = xQueueCreateStatic(
        (UBaseType_t)channel->capacity,
        (UBaseType_t)element_size,
        item_storage,
        queue_storage
    );
    if (!channel->queue) sk_channel_panic("SC-RT-311", "static channel creation failed");
    return channel;
}

static void sk_channel_wake_waiters(void *context) {
    (void)context;
}

static bool sk_channel_begin_send(SkChannel *channel) {
    taskENTER_CRITICAL(&channel->lock);
    bool allowed = !channel->closed;
    if (allowed) channel->active_senders += 1;
    taskEXIT_CRITICAL(&channel->lock);
    return allowed;
}

static void sk_channel_finish_send(SkChannel *channel) {
    taskENTER_CRITICAL(&channel->lock);
    channel->active_senders -= 1;
    taskEXIT_CRITICAL(&channel->lock);
}

static bool SK_INTERRUPT_ATTR sk_channel_begin_send_from_isr(SkChannel *channel) {
    taskENTER_CRITICAL_ISR(&channel->lock);
    bool allowed = !channel->closed;
    if (allowed) channel->active_senders += 1;
    taskEXIT_CRITICAL_ISR(&channel->lock);
    return allowed;
}

static void SK_INTERRUPT_ATTR sk_channel_finish_send_from_isr(SkChannel *channel) {
    taskENTER_CRITICAL_ISR(&channel->lock);
    channel->active_senders -= 1;
    taskEXIT_CRITICAL_ISR(&channel->lock);
}

static bool sk_channel_is_closed(SkChannel *channel) {
    taskENTER_CRITICAL(&channel->lock);
    bool closed = channel->closed;
    taskEXIT_CRITICAL(&channel->lock);
    return closed;
}

static bool sk_channel_payload_can_try_send(SkChannel *channel) {
    if (!channel || xPortInIsrContext()) return false;
    // Queue capacity is rechecked by xQueueSend; no new RTOS queue API here.
    return !sk_channel_is_closed(channel);
}

static SkChannelStatus sk_channel_send_raw(SkChannel *channel, const void *value, int64_t timeout_ns) {
    if (!channel || !value) sk_channel_panic("SC-RT-313", "invalid channel send state");
    TickType_t timeout = sk_channel_timeout_ticks(timeout_ns);
    TickType_t started = xTaskGetTickCount();
    for (;;) {
        if (!sk_channel_begin_send(channel)) return SK_CHANNEL_CLOSED;
        BaseType_t sent = xQueueSend(channel->queue, value, 0);
        sk_channel_finish_send(channel);
        if (sent == pdTRUE) return SK_CHANNEL_OK;
        if (timeout == 0) return SK_CHANNEL_TIMED_OUT;
        TickType_t elapsed = xTaskGetTickCount() - started;
        if (timeout != portMAX_DELAY && elapsed >= timeout) return SK_CHANNEL_TIMED_OUT;
        TickType_t remaining = timeout == portMAX_DELAY ? portMAX_DELAY : timeout - elapsed;
        if (!sk_task_register_wait(channel, sk_channel_wake_waiters)) return SK_CHANNEL_CANCELLED;
        vTaskDelay(sk_channel_wait_slice(remaining));
        if (!sk_task_finish_wait(channel)) return SK_CHANNEL_CANCELLED;
    }
}

static SkChannelStatus sk_channel_receive_raw(SkChannel *channel, void *out_value, int64_t timeout_ns) {
    if (!channel || !out_value) sk_channel_panic("SC-RT-313", "invalid channel receive state");
    TickType_t timeout = sk_channel_timeout_ticks(timeout_ns);
    TickType_t started = xTaskGetTickCount();
    for (;;) {
        BaseType_t received = xQueueReceive(channel->queue, out_value, 0);
        if (received == pdTRUE) return SK_CHANNEL_OK;
        if (sk_channel_is_closed(channel)) return SK_CHANNEL_CLOSED;
        if (timeout == 0) return SK_CHANNEL_TIMED_OUT;
        TickType_t elapsed = xTaskGetTickCount() - started;
        if (timeout != portMAX_DELAY && elapsed >= timeout) return SK_CHANNEL_TIMED_OUT;
        TickType_t remaining = timeout == portMAX_DELAY ? portMAX_DELAY : timeout - elapsed;
        if (!sk_task_register_wait(channel, sk_channel_wake_waiters)) return SK_CHANNEL_CANCELLED;
        vTaskDelay(sk_channel_wait_slice(remaining));
        if (!sk_task_finish_wait(channel)) return SK_CHANNEL_CANCELLED;
    }
}

static bool SK_INTERRUPT_ATTR sk_channel_try_send_raw(SkChannel *channel, const void *value) {
    if (!channel || !value) return false;
    if (xPortInIsrContext()) {
        if (!sk_channel_begin_send_from_isr(channel)) return false;
        BaseType_t higher_priority_woken = pdFALSE;
        BaseType_t sent = xQueueSendFromISR(channel->queue, value, &higher_priority_woken);
        sk_channel_finish_send_from_isr(channel);
        if (higher_priority_woken == pdTRUE) portYIELD_FROM_ISR();
        return sent == pdTRUE;
    }
    if (!sk_channel_begin_send(channel)) return false;
    BaseType_t sent = xQueueSend(channel->queue, value, 0);
    sk_channel_finish_send(channel);
    return sent == pdTRUE;
}

static bool sk_channel_close(SkChannel *channel) {
    if (!channel) return false;
    taskENTER_CRITICAL(&channel->lock);
    bool changed = !channel->closed;
    channel->closed = true;
    taskEXIT_CRITICAL(&channel->lock);
    while (changed) {
        taskENTER_CRITICAL(&channel->lock);
        bool senders_finished = channel->active_senders == 0;
        taskEXIT_CRITICAL(&channel->lock);
        if (senders_finished) break;
        taskYIELD();
    }
    return changed;
}

static void sk_channel_destroy(SkChannel *channel) {
    if (!channel) return;
    if (channel->drop_value) {
        _Alignas(max_align_t) unsigned char value[channel->element_size];
        while (xQueueReceive(channel->queue, value, 0) == pdTRUE) channel->drop_value(value);
    }
    vQueueDelete(channel->queue);
    if (channel->owns_storage) free(channel);
}

static SkChannel* sk_channel_move(SkChannel **source) {
    if (!source) return NULL;
    SkChannel *result = *source;
    *source = NULL;
    return result;
}

"#,
    );
}

fn emit_desktop_channel_runtime(out: &mut String, leased: bool) {
    out.push_str("typedef enum {\n");
    out.push_str("    SK_CHANNEL_OK = 0,\n");
    out.push_str("    SK_CHANNEL_CLOSED = 1,\n");
    out.push_str("    SK_CHANNEL_CANCELLED = 2,\n");
    out.push_str("    SK_CHANNEL_TIMED_OUT = 3,\n    SK_CHANNEL_NO_MEMORY = 4\n");
    out.push_str("} SkChannelStatus;\n\n");
    out.push_str("typedef struct SkChannel {\n");
    if leased { out.push_str("    size_t references;\n"); }
    out.push_str("    void (*drop_value)(void*);\n");
    out.push_str("    unsigned char *buffer;\n");
    out.push_str("    size_t capacity;\n");
    out.push_str("    size_t element_size;\n");
    out.push_str("    size_t head;\n");
    out.push_str("    size_t tail;\n");
    out.push_str("    size_t count;\n");
    out.push_str("    bool closed;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    CRITICAL_SECTION lock;\n");
    out.push_str("    CONDITION_VARIABLE not_empty;\n");
    out.push_str("    CONDITION_VARIABLE not_full;\n");
    out.push_str("#else\n");
    out.push_str("    pthread_mutex_t lock;\n");
    out.push_str("    pthread_cond_t not_empty;\n");
    out.push_str("    pthread_cond_t not_full;\n");
    out.push_str("#endif\n");
    out.push_str("} SkChannel;\n\n");
    out.push_str("static void sk_channel_panic(const char *code, const char *message) {\n");
    out.push_str("    fprintf(stderr, \"Runtime error: [%s] %s\\n\", code, message);\n");
    out.push_str("    exit(1);\n");
    out.push_str("}\n\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("static DWORD sk_channel_remaining_millis(ULONGLONG deadline) {\n");
    out.push_str("    ULONGLONG now = GetTickCount64();\n");
    out.push_str("    if (now >= deadline) return 0;\n");
    out.push_str("    ULONGLONG remaining = deadline - now;\n");
    out.push_str(
        "    return remaining >= (ULONGLONG)(INFINITE - 1) ? INFINITE - 1 : (DWORD)remaining;\n",
    );
    out.push_str("}\n");
    out.push_str("#else\n");
    out.push_str("static struct timespec sk_channel_deadline(int64_t timeout_ns) {\n");
    out.push_str("    struct timespec deadline;\n");
    out.push_str("    if (clock_gettime(CLOCK_REALTIME, &deadline) != 0) sk_channel_panic(\"SC-RT-313\", \"channel clock read failed\");\n");
    out.push_str("    deadline.tv_sec += (time_t)(timeout_ns / 1000000000LL);\n");
    out.push_str("    deadline.tv_nsec += (long)(timeout_ns % 1000000000LL);\n");
    out.push_str("    if (deadline.tv_nsec >= 1000000000L) { deadline.tv_sec += 1; deadline.tv_nsec -= 1000000000L; }\n");
    out.push_str("    return deadline;\n");
    out.push_str("}\n");
    out.push_str("#endif\n\n");
    out.push_str(
        "static SkChannel* sk_channel_create(int64_t capacity_value, size_t element_size) {\n",
    );
    out.push_str("    if (capacity_value <= 0 || element_size == 0 || (uint64_t)capacity_value > SIZE_MAX / element_size) sk_channel_panic(\"SC-RT-312\", \"channel capacity must be positive and fit addressable memory\");\n");
    out.push_str("    SkChannel *channel = (SkChannel*)calloc(1, sizeof(SkChannel));\n");
    out.push_str(
        "    if (!channel) sk_channel_panic(\"SC-RT-311\", \"channel allocation failed\");\n",
    );
    out.push_str("    channel->capacity = (size_t)capacity_value;\n");
    out.push_str("    channel->element_size = element_size;\n");
    if leased { out.push_str("    channel->references = 1;\n"); }
    out.push_str(
        "    channel->buffer = (unsigned char*)calloc(channel->capacity, element_size);\n",
    );
    out.push_str("    if (!channel->buffer) { free(channel); sk_channel_panic(\"SC-RT-311\", \"channel buffer allocation failed\"); }\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    InitializeCriticalSection(&channel->lock);\n");
    out.push_str("    InitializeConditionVariable(&channel->not_empty);\n");
    out.push_str("    InitializeConditionVariable(&channel->not_full);\n");
    out.push_str("#else\n");
    out.push_str("    if (pthread_mutex_init(&channel->lock, NULL) != 0) { free(channel->buffer); free(channel); sk_channel_panic(\"SC-RT-313\", \"channel mutex initialization failed\"); }\n");
    out.push_str("    if (pthread_cond_init(&channel->not_empty, NULL) != 0) { pthread_mutex_destroy(&channel->lock); free(channel->buffer); free(channel); sk_channel_panic(\"SC-RT-313\", \"channel condition initialization failed\"); }\n");
    out.push_str("    if (pthread_cond_init(&channel->not_full, NULL) != 0) { pthread_cond_destroy(&channel->not_empty); pthread_mutex_destroy(&channel->lock); free(channel->buffer); free(channel); sk_channel_panic(\"SC-RT-313\", \"channel condition initialization failed\"); }\n");
    out.push_str("#endif\n");
    out.push_str("    return channel;\n");
    out.push_str("}\n\n");
    out.push_str("static void sk_channel_wake_waiters(void *context) {\n");
    out.push_str("    SkChannel *channel = (SkChannel*)context;\n");
    out.push_str("    if (!channel) return;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    EnterCriticalSection(&channel->lock);\n");
    out.push_str("    WakeAllConditionVariable(&channel->not_empty);\n");
    out.push_str("    WakeAllConditionVariable(&channel->not_full);\n");
    out.push_str("    LeaveCriticalSection(&channel->lock);\n");
    out.push_str("#else\n");
    out.push_str("    if (pthread_mutex_lock(&channel->lock) != 0) sk_channel_panic(\"SC-RT-313\", \"channel cancellation lock failed\");\n");
    out.push_str("    pthread_cond_broadcast(&channel->not_empty);\n");
    out.push_str("    pthread_cond_broadcast(&channel->not_full);\n");
    out.push_str("    if (pthread_mutex_unlock(&channel->lock) != 0) sk_channel_panic(\"SC-RT-313\", \"channel cancellation unlock failed\");\n");
    out.push_str("#endif\n");
    out.push_str("}\n\n");
    out.push_str(
        "static SkChannelStatus sk_channel_send_raw(SkChannel *channel, const void *value, int64_t timeout_ns) {\n",
    );
    out.push_str("    if (!channel || !value) sk_channel_panic(\"SC-RT-313\", \"invalid channel send state\");\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    ULONGLONG deadline = 0;\n");
    out.push_str("    if (timeout_ns >= 0) { ULONGLONG millis = (ULONGLONG)(timeout_ns / 1000000LL) + (timeout_ns % 1000000LL != 0); deadline = GetTickCount64() + millis; }\n");
    out.push_str("    EnterCriticalSection(&channel->lock);\n");
    out.push_str("    while (channel->count == channel->capacity && !channel->closed) {\n");
    out.push_str("        if (timeout_ns == 0) { LeaveCriticalSection(&channel->lock); return SK_CHANNEL_TIMED_OUT; }\n");
    out.push_str("        if (!sk_task_register_wait(channel, sk_channel_wake_waiters)) { LeaveCriticalSection(&channel->lock); return SK_CHANNEL_CANCELLED; }\n");
    out.push_str("        DWORD wait_ms = timeout_ns < 0 ? INFINITE : sk_channel_remaining_millis(deadline);\n");
    out.push_str("        BOOL woke = SleepConditionVariableCS(&channel->not_full, &channel->lock, wait_ms);\n");
    out.push_str("        DWORD wait_error = woke ? ERROR_SUCCESS : GetLastError();\n");
    out.push_str("        if (!sk_task_finish_wait(channel)) { LeaveCriticalSection(&channel->lock); return SK_CHANNEL_CANCELLED; }\n");
    out.push_str("        if (!woke && wait_error != ERROR_TIMEOUT) sk_channel_panic(\"SC-RT-313\", \"channel send wait failed\");\n");
    out.push_str("        if (!woke && wait_error == ERROR_TIMEOUT && sk_channel_remaining_millis(deadline) == 0 && channel->count == channel->capacity && !channel->closed) { LeaveCriticalSection(&channel->lock); return SK_CHANNEL_TIMED_OUT; }\n");
    out.push_str("    }\n");
    out.push_str("#else\n");
    out.push_str("    struct timespec deadline = {0};\n");
    out.push_str("    if (timeout_ns >= 0) deadline = sk_channel_deadline(timeout_ns);\n");
    out.push_str("    if (pthread_mutex_lock(&channel->lock) != 0) sk_channel_panic(\"SC-RT-313\", \"channel send lock failed\");\n");
    out.push_str("    while (channel->count == channel->capacity && !channel->closed) {\n");
    out.push_str("        if (timeout_ns == 0) { pthread_mutex_unlock(&channel->lock); return SK_CHANNEL_TIMED_OUT; }\n");
    out.push_str("        if (!sk_task_register_wait(channel, sk_channel_wake_waiters)) { pthread_mutex_unlock(&channel->lock); return SK_CHANNEL_CANCELLED; }\n");
    out.push_str("        int wait_result = timeout_ns < 0 ? pthread_cond_wait(&channel->not_full, &channel->lock) : pthread_cond_timedwait(&channel->not_full, &channel->lock, &deadline);\n");
    out.push_str("        if (!sk_task_finish_wait(channel)) { pthread_mutex_unlock(&channel->lock); return SK_CHANNEL_CANCELLED; }\n");
    out.push_str("        if (wait_result == ETIMEDOUT && channel->count == channel->capacity && !channel->closed) { pthread_mutex_unlock(&channel->lock); return SK_CHANNEL_TIMED_OUT; }\n");
    out.push_str("        if (wait_result != 0 && wait_result != ETIMEDOUT) sk_channel_panic(\"SC-RT-313\", \"channel send wait failed\");\n");
    out.push_str("    }\n");
    out.push_str("#endif\n");
    out.push_str("    if (channel->closed) {\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("        LeaveCriticalSection(&channel->lock);\n");
    out.push_str("#else\n");
    out.push_str("        pthread_mutex_unlock(&channel->lock);\n");
    out.push_str("#endif\n");
    out.push_str("        return SK_CHANNEL_CLOSED;\n");
    out.push_str("    }\n");
    out.push_str("    memcpy(channel->buffer + (channel->tail * channel->element_size), value, channel->element_size);\n");
    out.push_str("    channel->tail = (channel->tail + 1) % channel->capacity;\n");
    out.push_str("    channel->count += 1;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    WakeConditionVariable(&channel->not_empty);\n");
    out.push_str("    LeaveCriticalSection(&channel->lock);\n");
    out.push_str("#else\n");
    out.push_str("    if (pthread_cond_signal(&channel->not_empty) != 0 || pthread_mutex_unlock(&channel->lock) != 0) sk_channel_panic(\"SC-RT-313\", \"channel send notification failed\");\n");
    out.push_str("#endif\n");
    out.push_str("    return SK_CHANNEL_OK;\n");
    out.push_str("}\n\n");
    out.push_str(
        "static SkChannelStatus sk_channel_receive_raw(SkChannel *channel, void *out_value, int64_t timeout_ns) {\n",
    );
    out.push_str("    if (!channel || !out_value) sk_channel_panic(\"SC-RT-313\", \"invalid channel receive state\");\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    ULONGLONG deadline = 0;\n");
    out.push_str("    if (timeout_ns >= 0) { ULONGLONG millis = (ULONGLONG)(timeout_ns / 1000000LL) + (timeout_ns % 1000000LL != 0); deadline = GetTickCount64() + millis; }\n");
    out.push_str("    EnterCriticalSection(&channel->lock);\n");
    out.push_str("    while (channel->count == 0 && !channel->closed) {\n");
    out.push_str("        if (timeout_ns == 0) { LeaveCriticalSection(&channel->lock); return SK_CHANNEL_TIMED_OUT; }\n");
    out.push_str("        if (!sk_task_register_wait(channel, sk_channel_wake_waiters)) { LeaveCriticalSection(&channel->lock); return SK_CHANNEL_CANCELLED; }\n");
    out.push_str("        DWORD wait_ms = timeout_ns < 0 ? INFINITE : sk_channel_remaining_millis(deadline);\n");
    out.push_str("        BOOL woke = SleepConditionVariableCS(&channel->not_empty, &channel->lock, wait_ms);\n");
    out.push_str("        DWORD wait_error = woke ? ERROR_SUCCESS : GetLastError();\n");
    out.push_str("        if (!sk_task_finish_wait(channel)) { LeaveCriticalSection(&channel->lock); return SK_CHANNEL_CANCELLED; }\n");
    out.push_str("        if (!woke && wait_error != ERROR_TIMEOUT) sk_channel_panic(\"SC-RT-313\", \"channel receive wait failed\");\n");
    out.push_str("        if (!woke && wait_error == ERROR_TIMEOUT && sk_channel_remaining_millis(deadline) == 0 && channel->count == 0 && !channel->closed) { LeaveCriticalSection(&channel->lock); return SK_CHANNEL_TIMED_OUT; }\n");
    out.push_str("    }\n");
    out.push_str("#else\n");
    out.push_str("    struct timespec deadline = {0};\n");
    out.push_str("    if (timeout_ns >= 0) deadline = sk_channel_deadline(timeout_ns);\n");
    out.push_str("    if (pthread_mutex_lock(&channel->lock) != 0) sk_channel_panic(\"SC-RT-313\", \"channel receive lock failed\");\n");
    out.push_str("    while (channel->count == 0 && !channel->closed) {\n");
    out.push_str("        if (timeout_ns == 0) { pthread_mutex_unlock(&channel->lock); return SK_CHANNEL_TIMED_OUT; }\n");
    out.push_str("        if (!sk_task_register_wait(channel, sk_channel_wake_waiters)) { pthread_mutex_unlock(&channel->lock); return SK_CHANNEL_CANCELLED; }\n");
    out.push_str("        int wait_result = timeout_ns < 0 ? pthread_cond_wait(&channel->not_empty, &channel->lock) : pthread_cond_timedwait(&channel->not_empty, &channel->lock, &deadline);\n");
    out.push_str("        if (!sk_task_finish_wait(channel)) { pthread_mutex_unlock(&channel->lock); return SK_CHANNEL_CANCELLED; }\n");
    out.push_str("        if (wait_result == ETIMEDOUT && channel->count == 0 && !channel->closed) { pthread_mutex_unlock(&channel->lock); return SK_CHANNEL_TIMED_OUT; }\n");
    out.push_str("        if (wait_result != 0 && wait_result != ETIMEDOUT) sk_channel_panic(\"SC-RT-313\", \"channel receive wait failed\");\n");
    out.push_str("    }\n");
    out.push_str("#endif\n");
    out.push_str("    if (channel->count == 0 && channel->closed) {\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("        LeaveCriticalSection(&channel->lock);\n");
    out.push_str("#else\n");
    out.push_str("        pthread_mutex_unlock(&channel->lock);\n");
    out.push_str("#endif\n");
    out.push_str("        return SK_CHANNEL_CLOSED;\n");
    out.push_str("    }\n");
    out.push_str("    memcpy(out_value, channel->buffer + (channel->head * channel->element_size), channel->element_size);\n");
    out.push_str("    channel->head = (channel->head + 1) % channel->capacity;\n");
    out.push_str("    channel->count -= 1;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    WakeConditionVariable(&channel->not_full);\n");
    out.push_str("    LeaveCriticalSection(&channel->lock);\n");
    out.push_str("#else\n");
    out.push_str("    if (pthread_cond_signal(&channel->not_full) != 0 || pthread_mutex_unlock(&channel->lock) != 0) sk_channel_panic(\"SC-RT-313\", \"channel receive notification failed\");\n");
    out.push_str("#endif\n");
    out.push_str("    return SK_CHANNEL_OK;\n");
    out.push_str("}\n\n");
    out.push_str(
        r#"
static bool sk_channel_payload_can_try_send(SkChannel *channel) {
    if (!channel) return false;
#if defined(_WIN32)
    if (!TryEnterCriticalSection(&channel->lock)) return false;
#else
    if (pthread_mutex_trylock(&channel->lock) != 0) return false;
#endif
    bool allowed = !channel->closed && channel->count < channel->capacity;
#if defined(_WIN32)
    LeaveCriticalSection(&channel->lock);
#else
    pthread_mutex_unlock(&channel->lock);
#endif
    return allowed;
}

"#,
    );
    out.push_str("static bool sk_channel_try_send_raw(SkChannel *channel, const void *value) {\n");
    out.push_str("    if (!channel || !value) return false;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    if (!TryEnterCriticalSection(&channel->lock)) return false;\n");
    out.push_str("#else\n");
    out.push_str("    if (pthread_mutex_trylock(&channel->lock) != 0) return false;\n");
    out.push_str("#endif\n");
    out.push_str("    if (channel->closed || channel->count == channel->capacity) {\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("        LeaveCriticalSection(&channel->lock);\n");
    out.push_str("#else\n");
    out.push_str("        pthread_mutex_unlock(&channel->lock);\n");
    out.push_str("#endif\n");
    out.push_str("        return false;\n");
    out.push_str("    }\n");
    out.push_str("    memcpy(channel->buffer + (channel->tail * channel->element_size), value, channel->element_size);\n");
    out.push_str("    channel->tail = (channel->tail + 1) % channel->capacity;\n");
    out.push_str("    channel->count += 1;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    WakeConditionVariable(&channel->not_empty);\n");
    out.push_str("    LeaveCriticalSection(&channel->lock);\n");
    out.push_str("#else\n");
    out.push_str("    pthread_cond_signal(&channel->not_empty);\n");
    out.push_str("    pthread_mutex_unlock(&channel->lock);\n");
    out.push_str("#endif\n");
    out.push_str("    return true;\n");
    out.push_str("}\n\n");
    out.push_str("static bool sk_channel_close(SkChannel *channel) {\n");
    out.push_str("    if (!channel) return false;\n");
    out.push_str("    bool changed = false;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    EnterCriticalSection(&channel->lock);\n");
    out.push_str("    changed = !channel->closed;\n");
    out.push_str("    if (changed) {\n");
    out.push_str("        channel->closed = true;\n");
    out.push_str("        WakeAllConditionVariable(&channel->not_empty);\n");
    out.push_str("        WakeAllConditionVariable(&channel->not_full);\n");
    out.push_str("    }\n");
    out.push_str("    LeaveCriticalSection(&channel->lock);\n");
    out.push_str("#else\n");
    out.push_str("    if (pthread_mutex_lock(&channel->lock) != 0) sk_channel_panic(\"SC-RT-313\", \"channel close lock failed\");\n");
    out.push_str("    changed = !channel->closed;\n");
    out.push_str("    if (changed) {\n");
    out.push_str("        channel->closed = true;\n");
    out.push_str("        pthread_cond_broadcast(&channel->not_empty);\n");
    out.push_str("        pthread_cond_broadcast(&channel->not_full);\n");
    out.push_str("    }\n");
    out.push_str("    if (pthread_mutex_unlock(&channel->lock) != 0) sk_channel_panic(\"SC-RT-313\", \"channel close unlock failed\");\n");
    out.push_str("#endif\n");
    out.push_str("    return changed;\n");
    out.push_str("}\n\n");
    out.push_str("static void sk_channel_destroy(SkChannel *channel) {\n");
    out.push_str("    if (!channel) return;\n");
    if leased {
        out.push_str("#ifdef _WIN32\n    EnterCriticalSection(&channel->lock);\n#else\n    if (pthread_mutex_lock(&channel->lock)) sk_channel_panic(\"SC-RT-313\",\"channel lease lock failed\");\n#endif\n    bool last = --channel->references == 0;\n#ifdef _WIN32\n    LeaveCriticalSection(&channel->lock);\n#else\n    if (pthread_mutex_unlock(&channel->lock)) sk_channel_panic(\"SC-RT-313\",\"channel lease unlock failed\");\n#endif\n    if (!last) return;\n");
    }
    out.push_str("    if (channel->drop_value) {\n        while (channel->count) {\n            channel->drop_value(channel->buffer + channel->head * channel->element_size);\n            channel->head = (channel->head + 1) % channel->capacity;\n            --channel->count;\n        }\n    }\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    DeleteCriticalSection(&channel->lock);\n");
    out.push_str("#else\n");
    out.push_str("    if (pthread_cond_destroy(&channel->not_empty) != 0 || pthread_cond_destroy(&channel->not_full) != 0 || pthread_mutex_destroy(&channel->lock) != 0) sk_channel_panic(\"SC-RT-313\", \"channel synchronization teardown failed\");\n");
    out.push_str("#endif\n");
    out.push_str("    free(channel->buffer);\n");
    out.push_str("    free(channel);\n");
    out.push_str("}\n\n");
    out.push_str("static SkChannel* sk_channel_move(SkChannel **source) {\n");
    out.push_str("    if (!source) return NULL;\n");
    out.push_str("    SkChannel *result = *source;\n");
    out.push_str("    *source = NULL;\n");
    out.push_str("    return result;\n");
    out.push_str("}\n\n");
    if leased {
        out.push_str("static bool sk_channel_retain(SkChannel *channel) {\n    if (!channel) return false;\n#ifdef _WIN32\n    EnterCriticalSection(&channel->lock);\n#else\n    if (pthread_mutex_lock(&channel->lock)) sk_channel_panic(\"SC-RT-313\",\"channel lease lock failed\");\n#endif\n    bool ok = channel->references && channel->references != SIZE_MAX;\n    if (ok) ++channel->references;\n#ifdef _WIN32\n    LeaveCriticalSection(&channel->lock);\n#else\n    if (pthread_mutex_unlock(&channel->lock)) sk_channel_panic(\"SC-RT-313\",\"channel lease unlock failed\");\n#endif\n    return ok;\n}\n");
    }
}

fn emit_channel_typed_wrapper(out: &mut String, skadi_type: &str) {
    let c_type = map_skadi_type_to_c(Some(skadi_type));
    let suffix = channel_type_suffix(skadi_type);
    out.push_str("static int64_t sk_channel_send_");
    out.push_str(&suffix);
    out.push_str("(SkChannel *channel, ");
    out.push_str(&c_type);
    out.push_str(" value) {\n");
    out.push_str("    return (int64_t)sk_channel_send_raw(channel, &value, -1);\n");
    out.push_str("}\n\n");
    out.push_str("static void sk_channel_send_or_panic_");
    out.push_str(&suffix);
    out.push_str("(SkChannel *channel, ");
    out.push_str(&c_type);
    out.push_str(" value) {\n");
    out.push_str("    SkChannelStatus status = sk_channel_send_raw(channel, &value, -1);\n");
    out.push_str("    if (status == SK_CHANNEL_CANCELLED) sk_channel_panic(\"SC-RT-315\", \"cancelled channel send requires 'on error'\");\n");
    out.push_str("    if (status == SK_CHANNEL_CLOSED) sk_channel_panic(\"SC-RT-314\", \"send on closed channel requires 'on error'\");\n");
    out.push_str("}\n\n");
    out.push_str("static bool SK_INTERRUPT_ATTR sk_channel_try_send_");
    out.push_str(&suffix);
    out.push_str("(SkChannel *channel, ");
    out.push_str(&c_type);
    out.push_str(" value) {\n");
    out.push_str("    return sk_channel_try_send_raw(channel, &value);\n");
    out.push_str("}\n\n");
    out.push_str("static int64_t sk_channel_send_for_");
    out.push_str(&suffix);
    out.push_str("(SkChannel *channel, ");
    out.push_str(&c_type);
    out.push_str(" value, int64_t timeout_ns) {\n");
    out.push_str("    return (int64_t)sk_channel_send_raw(channel, &value, timeout_ns < 0 ? 0 : timeout_ns);\n");
    out.push_str("}\n\n");
    out.push_str("static bool sk_channel_try_receive_");
    out.push_str(&suffix);
    out.push_str("(SkChannel *channel, ");
    out.push_str(&c_type);
    out.push_str(" *out) {\n");
    out.push_str("    return sk_channel_receive_raw(channel, out, -1) == SK_CHANNEL_OK;\n");
    out.push_str("}\n\n");
    out.push_str("static int64_t sk_channel_receive_for_");
    out.push_str(&suffix);
    out.push_str("(SkChannel *channel, ");
    out.push_str(&c_type);
    out.push_str(" *out, int64_t timeout_ns) {\n");
    out.push_str("    return (int64_t)sk_channel_receive_raw(channel, out, timeout_ns < 0 ? 0 : timeout_ns);\n");
    out.push_str("}\n\n");
    out.push_str("static ");
    out.push_str(&c_type);
    out.push_str(" sk_channel_receive_");
    out.push_str(&suffix);
    out.push_str("(SkChannel *channel) {\n");
    out.push_str("    ");
    out.push_str(&c_type);
    out.push_str(" value;\n");
    out.push_str("    SkChannelStatus status = sk_channel_receive_raw(channel, &value, -1);\n");
    out.push_str("    if (status == SK_CHANNEL_CANCELLED) sk_channel_panic(\"SC-RT-315\", \"cancelled channel receive requires 'on error'\");\n");
    out.push_str("    if (status == SK_CHANNEL_CLOSED) sk_channel_panic(\"SC-RT-314\", \"receive on drained closed channel requires 'on error'\");\n");
    out.push_str("    return value;\n");
    out.push_str("}\n\n");
}

fn emit_channel_typed_wrappers(
    out: &mut String,
    struct_names: &[String],
    include_vectors: bool,
    fields: &HashMap<String, Vec<String>>,
) {
    const BUILTIN_CHANNEL_TYPES: [&str; 26] = [
        "i8", "i16", "i32", "i64", "Int", "u8", "u16", "u32", "u64", "f32", "f64", "Float", "bool",
        "Bool", "char", "Char", "Text", "Path", "Time", "Duration", "ByteSize", "Angle", "Vec2",
        "Vec3", "Vec4", "Symbol",
    ];
    for skadi_type in BUILTIN_CHANNEL_TYPES {
        if !include_vectors && matches!(skadi_type, "Vec2" | "Vec3" | "Vec4") {
            continue;
        }
        if matches!(skadi_type, "Text" | "Path") {
            super::channel_payloads::emit(
                out,
                skadi_type,
                &map_skadi_type_to_c(Some(skadi_type)),
                &channel_type_suffix(skadi_type),
                true,
            );
        } else {
            emit_channel_typed_wrapper(out, skadi_type);
        }
    }
    for struct_name in struct_names {
        if fields
            .get(struct_name)
            .is_some_and(|fields| !fields.is_empty())
        {
            super::channel_payloads::emit(
                out,
                struct_name,
                struct_name,
                &channel_type_suffix(struct_name),
                false,
            );
        } else {
            emit_channel_typed_wrapper(out, struct_name);
        }
    }
}

fn emit_task_trampolines(program: &Program, entries: &HashSet<String>, out: &mut String) {
    let struct_fields = super::lists::text_fields(program);
    for stmt in &program.statements {
        let Statement::FunctionDef {
            name,
            params,
            returns,
            ..
        } = stmt
        else {
            continue;
        };
        if !entries.contains(name) {
            continue;
        }
        out.push_str("typedef struct {\n");
        if params.is_empty() && returns.is_none() {
            out.push_str("    unsigned char unused;\n");
        } else {
            for (index, param) in params.iter().enumerate() {
                out.push_str("    ");
                out.push_str(&map_skadi_type_to_c(param.param_type.as_deref()));
                out.push_str(" arg_");
                out.push_str(&index.to_string());
                out.push_str(";\n");
            }
            if let Some(result_type) = returns.as_deref() {
                out.push_str("    ");
                out.push_str(&map_skadi_type_to_c(Some(result_type)));
                out.push_str(" result;\n");
            }
        }
        out.push_str("} SkTaskContext_");
        out.push_str(name);
        out.push_str(";\n\n");
        out.push_str(&format!("static void sk_task_arguments_drop_{name}(SkTaskContext_{name} *context) {{\n    (void)context;\n"));
        for (index, param) in params.iter().enumerate() {
            if let Some(ty) = param.param_type.as_deref() {
                if is_text_type(ty) {
                    out.push_str(&format!("    sk_free_text((void*)context->arg_{index});\n"));
                } else if struct_fields
                    .get(ty)
                    .is_some_and(|fields| !fields.is_empty())
                {
                    out.push_str(&format!(
                        "    sk_struct_{ty}_drop(&context->arg_{index});\n"
                    ));
                }
            }
        }
        out.push_str("}\n");
        out.push_str(&format!("static void sk_task_result_drop_{name}(SkTaskContext_{name} *context) {{\n    (void)context;\n"));
        if let Some(ty) = returns.as_deref() {
            if is_text_type(ty) {
                out.push_str("    sk_free_text((void*)context->result);\n");
            } else if struct_fields
                .get(ty)
                .is_some_and(|fields| !fields.is_empty())
            {
                out.push_str(&format!("    sk_struct_{ty}_drop(&context->result);\n"));
            }
        }
        out.push_str("}\n");
        out.push_str("static void sk_task_entry_");
        out.push_str(name);
        out.push_str("(SkTask *task, void *raw_context) {\n");
        out.push_str("    (void)task;\n");
        out.push_str("    SkTaskContext_");
        out.push_str(name);
        out.push_str(" *context = (SkTaskContext_");
        out.push_str(name);
        out.push_str("*)raw_context;\n");
        // The worker owns the captured struct; context cleanup must not drop it twice.
        for (index, param) in params.iter().enumerate() {
            if has_owned_struct_fields(param.param_type.as_deref(), &struct_fields) {
                let ty = map_skadi_type_to_c(param.param_type.as_deref());
                out.push_str(&format!("    {ty} __sk_task_arg_{index} = context->arg_{index};\n    memset(context->arg_{index}.__sk_owners, 0, sizeof(context->arg_{index}.__sk_owners));\n"));
            }
        }
        out.push_str("    ");
        if returns.is_some() {
            out.push_str("context->result = ");
        }
        out.push_str(&map_function_name(name));
        out.push('(');
        for (index, param) in params.iter().enumerate() {
            if index > 0 {
                out.push_str(", ");
            }
            if has_owned_struct_fields(param.param_type.as_deref(), &struct_fields) {
                out.push_str(&format!("__sk_task_arg_{index}, true"));
            } else if param.param_type.as_deref().is_some_and(is_text_type) {
                out.push_str(&format!("sk_text_argument_sized(context->arg_{index}, sk_header_from_ptr(context->arg_{index})->size - 1)"));
            } else {
                out.push_str("context->arg_");
                out.push_str(&index.to_string());
            }
        }
        out.push_str(");\n");
        out.push_str(&format!("    sk_task_arguments_drop_{name}(context);\n"));
        out.push_str("}\n\n");
        if let Some(result_type) = returns.as_deref() {
            let c_type = map_skadi_type_to_c(Some(result_type));
            out.push_str(&format!(
                "static {c_type} sk_task_await_result_{name}(SkTask *task) {{\n"
            ));
            out.push_str("    sk_task_join(task);\n");
            out.push_str(&format!(
                "    {c_type} result = ((SkTaskContext_{name}*)task->context)->result;\n"
            ));
            out.push_str("    sk_task_release_context(task);\n");
            out.push_str("    return result;\n}\n\n");
        }
    }
}

fn emit_task_entry_prototypes(program: &Program, entries: &HashSet<String>, out: &mut String) {
    let struct_fields = super::lists::text_fields(program);
    for stmt in &program.statements {
        let Statement::FunctionDef {
            name,
            params,
            returns,
            ..
        } = stmt
        else {
            continue;
        };
        if !entries.contains(name) {
            continue;
        }
        out.push_str(&map_skadi_type_to_c(returns.as_deref()));
        out.push(' ');
        out.push_str(&map_function_name(name));
        out.push('(');
        for (index, param) in params.iter().enumerate() {
            if index > 0 {
                out.push_str(", ");
            }
            if let Some(signature) = text_parameter_signature(param) {
                out.push_str(&signature);
                continue;
            }
            out.push_str(&map_skadi_type_to_c(param.param_type.as_deref()));
            out.push(' ');
            out.push_str(&param.name);
            if has_owned_struct_fields(param.param_type.as_deref(), &struct_fields) {
                out.push_str(&format!(", bool __sk_take_{}", param.name));
            }
        }
        out.push_str(");\n");
    }
    out.push('\n');
}

fn emit_debug_runtime(out: &mut String) {
    out.push_str(include_str!("debug_runtime.c"));
}

pub fn transpile_program_to_c(program: &Program) -> String {
    transpile_program_to_c_with_map(program).c_code
}

pub fn transpile_program_to_c_with_map(program: &Program) -> CodegenOutput {
    transpile_program_to_c_with_options(program, CodegenOptions::default())
}

pub fn transpile_program_to_c_with_options(
    program: &Program,
    options: CodegenOptions,
) -> CodegenOutput {
    let lowered = super::names::lower(program);
    let program = &lowered;
    let mut out = String::new();
    let mut codegen_state = CodegenState {
        function_returns: program
            .statements
            .iter()
            .filter_map(|stmt| match stmt {
                Statement::FunctionDef {
                    name,
                    returns: Some(return_type),
                    ..
                } => Some((name.clone(), return_type.clone())),
                _ => None,
            })
            .collect(),
        call_types: collect_call_types(program),
        read_only_methods: crate::receiver_effects::read_only_methods(program),
        nominal_types: program
            .statements
            .iter()
            .filter_map(|stmt| match stmt {
                Statement::LabelDecl { name, .. } | Statement::TagDecl { name, .. } => {
                    Some(name.clone())
                }
                _ => None,
            })
            .collect(),
        external_resources: program
            .statements
            .iter()
            .filter_map(|stmt| match stmt {
                Statement::StructDecl {
                    name,
                    is_external: true,
                    is_resource: true,
                    ..
                } => Some(name.clone()),
                _ => None,
            })
            .collect(),
        debug_probes: options.debug_probes,
        runtime_allocation: options.embedded.allocation,
        target: options.target,
        ..CodegenState::default()
    };
    let struct_names = collect_struct_names(program);
    codegen_state.list_text_fields = super::lists::text_fields(program);
    let mut container_types = struct_names.clone();
    let mut nominal_types = codegen_state
        .nominal_types
        .iter()
        .cloned()
        .collect::<Vec<_>>();
    nominal_types.sort();
    container_types.extend(nominal_types);
    let (needs_fs_list, needs_fs_is_dir, needs_fs_join) = program_uses_fs_runtime(program);
    let needs_args_runtime = program_uses_args_runtime(program);
    let needs_list_runtime =
        program_uses_list_runtime(program) || needs_fs_list || needs_args_runtime;
    let needs_text_runtime = program_uses_text_runtime(program);
    let needs_io_runtime = program_uses_io_runtime(program);
    let needs_math_runtime = program_uses_math_runtime(program);
    let needs_bit_runtime = program_uses_bit_runtime(program);
    let needs_numeric_runtime = program_uses_numeric_runtime(program);
    let needs_external_buffer = program.statements.iter().any(|statement| {
        matches!(
            statement,
            Statement::FunctionDef {
                is_external: true,
                params,
                ..
            } if params.iter().any(|parameter| parameter
                .param_type
                .as_deref()
                .and_then(buffer_element_from_decl)
                .is_some())
        )
    });
    let needs_wrapping_runtime = program_uses_wrapping_runtime(program);
    let needs_visual_runtime = program_uses_visual_runtime(program);
    let needs_canvas_text_runtime = needs_visual_runtime
        && program.statements.iter().any(|statement| {
            stmt_uses_expression(statement, |expression| {
                expression_contains_call(expression, |name| {
                    name.ends_with(".text") || name.ends_with(".measure_text")
                })
            })
        });
    let needs_text_runtime = needs_text_runtime || needs_canvas_text_runtime;
    let needs_window_runtime = program_uses_window_runtime(program);
    let needs_symbol_runtime = super::symbols::needed(program);
    let needs_vector_runtime = statements_use_vector(&program.statements) || needs_visual_runtime;
    let needs_time_runtime = program_uses_time_runtime(program);
    let needs_interrupt_runtime = program_uses_interrupt_runtime(program);
    let needs_channel_runtime = statement_list_uses_deferred_task_surface(&program.statements);
    let needs_task_runtime =
        statement_list_uses_task_surface(&program.statements) || needs_channel_runtime;
    let task_entries = collect_task_entries(program);
    let needs_memory_runtime = statement_list_uses_memory_surface(&program.statements)
        || needs_channel_runtime
        || needs_list_runtime
        || needs_text_runtime
        || needs_io_runtime
        || needs_fs_list
        || needs_fs_join
        || needs_args_runtime;
    let user_main_present = has_user_main(program);
    codegen_state.has_memory_runtime = needs_memory_runtime;
    out.push_str("#include <stdio.h>\n\n");
    if needs_list_runtime
        || needs_text_runtime
        || needs_io_runtime
        || needs_memory_runtime
        || needs_task_runtime
        || needs_channel_runtime
        || needs_time_runtime
        || needs_interrupt_runtime
        || needs_visual_runtime
        || needs_bit_runtime
        || needs_numeric_runtime
        || needs_external_buffer
        || options.debug_probes
    {
        out.push_str("#include <stddef.h>\n");
        out.push_str("#include <stdlib.h>\n");
    }
    out.push_str("#include <stdint.h>\n");
    out.push_str("#include <stdbool.h>\n\n");
    out.push_str(&format!(
        "typedef {} SkInt;\n\n",
        options.int_width.c_type()
    ));
    if needs_numeric_runtime || needs_wrapping_runtime {
        out.push_str("#include <limits.h>\n\n");
    }
    if needs_numeric_runtime {
        emit_numeric_runtime(&mut out, options.int_width);
    }
    if needs_wrapping_runtime {
        emit_wrapping_runtime(&mut out);
    }
    if needs_text_runtime
        || needs_fs_list
        || needs_fs_join
        || needs_io_runtime
        || needs_args_runtime
        || needs_memory_runtime
        || needs_channel_runtime
        || needs_visual_runtime
        || options.debug_probes
    {
        out.push_str("#include <string.h>\n\n");
    }
    if needs_math_runtime {
        out.push_str("#include <float.h>\n#include <math.h>\n\n");
        emit_math_runtime(&mut out);
    }
    if needs_bit_runtime {
        emit_bit_runtime(&mut out);
    }
    if needs_task_runtime
        || needs_channel_runtime
        || needs_time_runtime
        || needs_interrupt_runtime
        || options.debug_probes
    {
        if options.target == CTarget::EspIdf {
            out.push_str("#include \"freertos/FreeRTOS.h\"\n");
            out.push_str("#include \"freertos/task.h\"\n");
            out.push_str("#include \"freertos/queue.h\"\n");
            out.push_str("#include \"freertos/semphr.h\"\n");
            out.push_str("#include \"esp_timer.h\"\n");
            out.push_str("#include \"esp_attr.h\"\n");
            if needs_interrupt_runtime {
                out.push_str("#include \"driver/gptimer.h\"\n");
                out.push_str("#include \"driver/gpio.h\"\n");
                out.push_str("#include \"esp_err.h\"\n");
                out.push_str("#include \"esp_intr_alloc.h\"\n");
            }
            out.push_str(&format!(
                "#define SKADI_STATIC_RUNTIME {}\n",
                usize::from(options.embedded.allocation == RuntimeAllocation::Static)
            ));
            out.push_str(&format!(
                "#define SKADI_TASK_STACK_BYTES {}\n",
                options.embedded.task_stack_bytes
            ));
            out.push_str(&format!(
                "#define SKADI_TASK_PRIORITY {}\n",
                options.embedded.task_priority
            ));
            let task_core = if options.embedded.task_core < 0 {
                "tskNO_AFFINITY".to_string()
            } else {
                options.embedded.task_core.to_string()
            };
            out.push_str(&format!("#define SKADI_TASK_CORE {task_core}\n"));
            out.push_str("#define SK_INTERRUPT_ATTR IRAM_ATTR\n\n");
        } else {
            out.push_str("#if defined(_WIN32)\n");
            if options.debug_probes {
                out.push_str("#include <winsock2.h>\n#include <ws2tcpip.h>\n");
            }
            out.push_str("#include <windows.h>\n");
            out.push_str("#else\n");
            if needs_task_runtime
                || needs_channel_runtime
                || needs_interrupt_runtime
                || options.debug_probes
            {
                out.push_str("#include <pthread.h>\n");
            }
            if needs_task_runtime
                || needs_channel_runtime
                || needs_time_runtime
                || needs_interrupt_runtime
            {
                out.push_str("#include <errno.h>\n");
                out.push_str("#include <time.h>\n");
            }
            if options.debug_probes {
                out.push_str("#include <arpa/inet.h>\n");
                out.push_str("#include <sys/socket.h>\n");
                out.push_str("#include <unistd.h>\n");
            }
            out.push_str("#endif\n");
            out.push_str("#define SK_INTERRUPT_ATTR\n\n");
        }
    }
    if needs_window_runtime
        && !(needs_task_runtime
            || needs_channel_runtime
            || needs_time_runtime
            || needs_interrupt_runtime)
    {
        out.push_str("#if defined(_WIN32)\n#include <windows.h>\n#endif\n\n");
    }
    if needs_vector_runtime {
        emit_vector_declarations(&mut out);
        emit_vector_runtime(&mut out, needs_math_runtime);
    }
    if needs_visual_runtime {
        emit_visual_runtime(&mut out, needs_window_runtime);
    }
    if needs_time_runtime {
        emit_time_runtime(&mut out, options.target);
    }
    if needs_memory_runtime || needs_task_runtime || options.debug_probes {
        emit_thread_local_support(&mut out);
    }
    if options.debug_probes {
        emit_debug_runtime(&mut out);
    }
    if needs_task_runtime {
        emit_task_runtime(&mut out, options);
    }
    if needs_channel_runtime {
        emit_channel_runtime(&mut out, options);
    }
    if needs_interrupt_runtime {
        emit_interrupt_runtime(&mut out, options.target);
    }
    if needs_fs_list || needs_fs_is_dir || needs_fs_join {
        out.push_str("#include <dirent.h>\n");
        out.push_str("#include <sys/stat.h>\n\n");
    }
    if needs_memory_runtime || needs_symbol_runtime || needs_canvas_text_runtime {
        super::unicode_texts::emit_codec(&mut out);
    }
    if needs_memory_runtime {
        out.push_str(super::temporaries::RUNTIME);
        emit_memory_runtime(&mut out);
        super::unicode_texts::emit_memory_bridge(
            &mut out,
            needs_task_runtime || needs_interrupt_runtime,
        );
        if needs_channel_runtime {
            super::unicode_texts::emit_channel_bridge(&mut out);
        }
    }
    if needs_symbol_runtime {
        out.push_str("#include <stdlib.h>\n");
        super::symbols::emit(&mut out);
    }
    emit_nominal_enums(program, &mut out);
    emit_struct_declarations(program, &mut out);
    for name in &struct_names {
        super::structs::emit_helpers(&mut out, name, &codegen_state.list_text_fields[name]);
    }
    super::structs::emit_nested_assign_helpers(&mut out, program, &codegen_state.list_text_fields);
    if needs_list_runtime {
        emit_list_runtime(
            &mut out,
            &container_types,
            needs_vector_runtime,
            &codegen_state.list_text_fields,
        );
        if needs_symbol_runtime {
            super::symbols::emit_list_access(&mut out);
        }
    }
    if needs_text_runtime {
        emit_text_runtime(&mut out);
    }
    if needs_canvas_text_runtime {
        out.push_str(include_str!("canvas_text.c"));
        out.push_str("\nstatic SkCanvasTextView sk_canvas_text_argument(SkTextArgument text) { return (SkCanvasTextView){(const unsigned char*)text.data, text.length}; }\n");
        out.push_str("static SkCanvasTextView sk_canvas_unicode_text_argument(SkUnicodeTextArgument text) { return (SkCanvasTextView){text.view.data, text.view.info.bytes}; }\n");
        out.push_str("static SkTextArgument sk_canvas_exact_text_argument(const char *text) { return sk_text_argument_sized(text, text ? sk_header_from_ptr(text)->size - 1 : 0); }\n");
    }
    if needs_fs_list || needs_fs_is_dir || needs_fs_join {
        emit_fs_runtime(&mut out, needs_fs_list, needs_fs_is_dir, needs_fs_join);
    }
    if needs_io_runtime {
        emit_io_runtime(&mut out, needs_args_runtime);
    }
    if needs_channel_runtime {
        emit_channel_typed_wrappers(
            &mut out,
            &container_types,
            needs_vector_runtime,
            &codegen_state.list_text_fields,
        );
    }
    emit_struct_method_prototypes(program, &mut out, &codegen_state);
    if needs_interrupt_runtime {
        emit_interrupt_handlers(program, &mut out, &mut codegen_state);
    }

    if needs_task_runtime {
        emit_task_entry_prototypes(program, &task_entries, &mut out);
        emit_task_trampolines(program, &task_entries, &mut out);
    }

    for stmt in &program.statements {
        if let Statement::FunctionDef {
            is_external: true, ..
        } = stmt
        {
            emit_function(stmt, &mut out, &mut codegen_state);
        }
    }
    if program.statements.iter().any(|statement| {
        matches!(
            statement,
            Statement::FunctionDef {
                is_external: true,
                ..
            }
        )
    }) {
        out.push('\n');
    }
    for stmt in &program.statements {
        if let Statement::FunctionDef {
            is_external: false, ..
        } = stmt
        {
            emit_function(stmt, &mut out, &mut codegen_state);
            out.push('\n');
        }
    }
    emit_struct_methods(program, &mut out, &mut codegen_state);
    codegen_state.interrupt_handler_index = 0;

    if options.target == CTarget::EspIdf {
        out.push_str("void app_main(void) {\n");
        if needs_args_runtime {
            out.push_str("    int argc = 0;\n    char **argv = NULL;\n");
        }
    } else if needs_args_runtime {
        out.push_str("int main(int argc, char **argv) {\n");
    } else {
        out.push_str("int main(void) {\n");
    }
    if needs_args_runtime && options.target == CTarget::Desktop {
        out.push_str("    sk_process_argc = argc;\n    sk_process_argv = argv;\n");
    }
    if options.debug_probes {
        out.push_str("    sk_debug_enter(\"<main>\");\n");
    }
    let mut declared: HashMap<String, String> = HashMap::new();
    seed_call_types(&mut declared, &codegen_state);
    codegen_state.cleanup_scopes.push(CleanupScope::default());
    for stmt in &program.statements {
        if !matches!(stmt, Statement::FunctionDef { .. }) {
            emit_statement(
                stmt,
                &mut out,
                1,
                &mut declared,
                None,
                None,
                &mut codegen_state,
            );
        }
    }
    if user_main_present {
        out.push_str("    ");
        out.push_str(&map_function_name("main"));
        out.push_str("();\n");
    }
    let scope = codegen_state
        .cleanup_scopes
        .pop()
        .expect("main cleanup scope");
    emit_scope_cleanup(&mut out, "    ", &scope, false);
    if options.debug_probes {
        out.push_str("    sk_debug_leave();\n");
    }
    if options.target == CTarget::Desktop {
        out.push_str("    return 0;\n");
    }
    out.push_str("}\n");

    codegen_state
        .source_map
        .sort_by_key(|entry| entry.generated_start_line);
    CodegenOutput {
        c_code: out,
        source_map: codegen_state.source_map,
    }
}

fn expression_returns_owned_text(expr: &Expression, declared: &HashMap<String, String>) -> bool {
    let Expression::Call { name, .. } = expr else {
        return false;
    };
    if matches!(
        name.as_str(),
        "input" | "read" | "slice" | "concat" | "fs.join"
    ) || name.ends_with(".read_all")
    {
        return true;
    }
    let short = name.rsplit('.').next().unwrap_or(name);
    if name.split_once('.').is_some_and(|(receiver, method)| {
        method == "receive"
            && declared
                .get(receiver)
                .and_then(|ty| channel_elem_from_decl(ty))
                .is_some_and(is_text_type)
    }) {
        return true;
    }
    !declared.contains_key(&format!("\0skadi:external:{short}"))
        && call_return_type(name, declared).is_some_and(|ty| matches!(ty, "Text" | "Path"))
}

fn expression_returns_owned_list(expr: &Expression, declared: &HashMap<String, String>) -> bool {
    matches!(expr, Expression::Call { name, .. } if matches!(name.as_str(), "args" | "fs.list")
        || call_return_type(name, declared).is_some_and(|ty| list_elem_from_decl(ty).is_some()))
}

fn emit_list_allocation_failure(
    out: &mut String,
    indent: usize,
    fn_ctx: Option<&FunctionContext>,
    place_ctx: Option<&PlaceContext>,
    declared: &HashMap<String, String>,
    state: &CodegenState,
) {
    let pad = "    ".repeat(indent);
    if let Some(place) = place_ctx {
        for scope in state.cleanup_scopes.iter().rev().take_while(|scope| {
            scope.place_context.as_deref() == Some(place.restore_region_var.as_str())
        }) {
            emit_scope_cleanup(out, &pad, scope, false);
        }
        out.push_str(&format!("{pad}goto {};\n", place.fail_label));
    } else if let Some(ctx) = fn_ctx {
        if !ctx.is_danger {
            out.push_str(&format!(
                "{pad}if (!sk_mem_current()) sk_mem_panic(\"allocation failed\");\n"
            ));
        }
        out.push_str(&format!(
            "{pad}if (sk_mem_current()) sk_mem_current()->failed = true;\n"
        ));
        emit_region_failure_return(out, indent, ctx, declared, state);
    } else {
        out.push_str(&format!("{pad}sk_mem_panic(\"list allocation failed\");\n"));
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_list_value(
    expr: &Expression,
    ty: &str,
    out: &mut String,
    indent: usize,
    declared: &HashMap<String, String>,
    fn_ctx: Option<&FunctionContext>,
    place_ctx: Option<&PlaceContext>,
    state: &mut CodegenState,
) -> String {
    let elem = list_elem_from_decl(ty).unwrap();
    let suffix = list_meta_dynamic(elem).1;
    if let Expression::ListLiteral(items) = expr {
        let name = format!("__sk_list_value_{}", state.next_id());
        let pad = "    ".repeat(indent);
        out.push_str(&format!(
            "{pad}SkadiList_{suffix} {name} = sk_list_{suffix}_new();\n"
        ));
        for item in items {
            let value = if let Expression::StructConstruction { fields } = item {
                emit_struct_literal(fields, Some(elem), declared)
            } else {
                emit_expr(item, declared)
            };
            out.push_str(&format!("{pad}if (sk_list_{suffix}_push(&{name}, {value}) != 0) {{\n{pad}    sk_list_{suffix}_free(&{name});\n"));
            emit_list_allocation_failure(out, indent + 1, fn_ctx, place_ctx, declared, state);
            out.push_str(&format!("{pad}}}\n"));
        }
        name
    } else {
        let value = emit_expr(expr, declared);
        if expression_returns_owned_list(expr, declared) {
            value
        } else {
            format!("sk_list_{suffix}_copy({value}, sk_mem_current())")
        }
    }
}

fn emit_default_return_tail(
    out: &mut String,
    indent: usize,
    return_type: Option<&str>,
    is_danger: bool,
    debug_probes: bool,
) {
    let pad = "    ".repeat(indent);
    if debug_probes {
        out.push_str(&pad);
        out.push_str("sk_debug_leave();\n");
    }
    if is_danger {
        out.push_str(&pad);
        out.push_str("return 1;\n");
        return;
    }
    if let Some(ret_ty) = return_type {
        out.push_str(&pad);
        match ret_ty {
            "Text" | "Path" => out.push_str("return NULL;\n"),
            "Bool" | "bool" => out.push_str("return false;\n"),
            "Float" | "f32" | "f64" => out.push_str("return 0.0;\n"),
            "Char" | "char" => out.push_str("return '\\0';\n"),
            "Int" | "i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "u64" => {
                out.push_str("return 0;\n")
            }
            other if other.ends_with(" List") => {
                let elem = list_elem_from_decl(other).unwrap_or("i64");
                let suffix = list_meta_dynamic(elem).1;
                out.push_str("return sk_list_");
                out.push_str(&suffix);
                out.push_str("_new();\n");
            }
            other => {
                let c_type = map_skadi_type_to_c(Some(other));
                out.push_str("return (");
                out.push_str(&c_type);
                out.push_str("){0};\n");
            }
        }
    } else {
        out.push_str(&pad);
        out.push_str("return 0;\n");
    }
}

fn emit_struct_declarations(program: &Program, out: &mut String) {
    let text_fields = super::lists::text_fields(program);
    for stmt in &program.statements {
        if let Statement::StructDecl {
            name,
            fields,
            is_resource,
            ..
        } = stmt
        {
            if *is_resource {
                out.push_str("typedef void *");
                out.push_str(name);
                out.push_str(";\n\n");
                continue;
            }
            out.push_str("typedef struct {\n");
            for field in fields {
                let c_ty = map_skadi_type_to_c(Some(field.field_type.as_str()));
                out.push_str("    ");
                out.push_str(&c_ty);
                out.push(' ');
                out.push_str(&field.name);
                out.push_str(";\n");
            }
            if let Some(fields) = text_fields.get(name)
                && !fields.is_empty()
            {
                out.push_str(&format!(
                    "    SkMemoryRegion *__sk_region;\n    SkTextOwner __sk_owners[{}];\n",
                    fields.len()
                ));
            }
            out.push_str("} ");
            out.push_str(name);
            out.push_str(";\n\n");
        }
    }
}

fn emit_struct_method_signature(
    name: &str,
    method: &crate::ast_nodes::StructMethod,
    out: &mut String,
    state: &CodegenState,
) {
    if method.is_danger {
        out.push_str("int ");
    } else {
        out.push_str(&map_skadi_type_to_c(method.returns.as_deref()));
        out.push(' ');
    }
    out.push_str(name);
    out.push('_');
    out.push_str(&method.name);
    out.push('(');
    if state
        .read_only_methods
        .contains(&format!("{name}.{}", method.name))
    {
        out.push_str("const ");
    }
    out.push_str(name);
    out.push_str(" *my");
    for p in &method.params {
        out.push_str(", ");
        if let Some(signature) = text_parameter_signature(p) {
            out.push_str(&signature);
            continue;
        }
        let c_type = map_skadi_type_to_c(p.param_type.as_deref());
        let opaque = p.param_type.as_deref().is_some_and(|ty| {
            state
                .external_resources
                .contains(ty.rsplit('.').next().unwrap_or(ty))
        });
        match p.borrow {
            BorrowMode::View if opaque => out.push_str("const void *"),
            BorrowMode::EditMutable | BorrowMode::Move if opaque => out.push_str("void *"),
            BorrowMode::View => out.push_str(&format!("const {c_type} *")),
            BorrowMode::EditMutable => out.push_str(&format!("{c_type} *")),
            BorrowMode::Value | BorrowMode::Move => out.push_str(&c_type),
        }
        out.push(' ');
        out.push_str(&p.name);
        if p.borrow == BorrowMode::EditMutable && p.param_type.as_deref().is_some_and(is_text_type)
        {
            out.push_str(&format!(", SkTextOwner *__sk_text_owner_{}", p.name));
        }
        if p.borrow == BorrowMode::Value
            && (p
                .param_type
                .as_deref()
                .and_then(list_elem_from_decl)
                .is_some()
                || has_owned_struct_fields(p.param_type.as_deref(), &state.list_text_fields))
        {
            out.push_str(&format!(", bool __sk_take_{}", p.name));
        }
    }
    if method.is_danger
        && let Some(ret_ty) = method.returns.as_deref()
    {
        out.push_str(", ");
        out.push_str(&map_skadi_type_to_c(Some(ret_ty)));
        out.push_str(" *out");
    }
    out.push(')');
}

fn emit_struct_method_prototypes(program: &Program, out: &mut String, state: &CodegenState) {
    for statement in &program.statements {
        if let Statement::StructDecl { name, methods, .. } = statement {
            for method in methods {
                emit_struct_method_signature(name, method, out, state);
                out.push_str(";\n");
            }
        }
    }
}

fn emit_struct_methods(program: &Program, out: &mut String, state: &mut CodegenState) {
    for stmt in &program.statements {
        let Statement::StructDecl { name, methods, .. } = stmt else {
            continue;
        };
        for method in methods {
            emit_struct_method_signature(name, method, out, state);
            out.push_str(" {\n");
            emit_text_parameter_bindings(&method.params, out);
            let mut declared = HashMap::new();
            seed_call_types(&mut declared, state);
            declared.insert("my".to_string(), format!("{name}@borrow"));
            for p in &method.params {
                declared.insert(
                    p.name.clone(),
                    match p.borrow {
                        BorrowMode::Value => {
                            p.param_type.clone().unwrap_or_else(|| "Int".to_string())
                        }
                        BorrowMode::Move => {
                            format!("{}@owned", p.param_type.as_deref().unwrap_or("Int"))
                        }
                        BorrowMode::View | BorrowMode::EditMutable => {
                            format!("{}@borrow", p.param_type.as_deref().unwrap_or("Int"))
                        }
                    },
                );
            }
            let fn_ctx = FunctionContext {
                is_danger: method.is_danger,
                return_type: method.returns.clone(),
                cleanup_parameters: &method.params,
            };
            if state.debug_probes {
                out.push_str("    sk_debug_enter(\"");
                out.push_str(&super::names::display_name(name));
                out.push('.');
                out.push_str(&super::names::display_name(&method.name));
                out.push_str("\");\n");
                for param in &method.params {
                    emit_debug_named_local(out, 1, &param.name, &declared);
                }
            }
            emit_list_parameter_copies(&method.params, out, &mut declared, &fn_ctx, state);
            emit_block(
                &method.body,
                out,
                1,
                &mut declared,
                Some(&fn_ctx),
                None,
                state,
            );
            let scope = state.cleanup_scopes.pop().expect("method parameter scope");
            emit_scope_cleanup(out, "    ", &scope, false);
            emit_move_parameter_cleanup(out, 1, &method.params);
            emit_default_return_tail(
                out,
                1,
                method.returns.as_deref(),
                method.is_danger,
                state.debug_probes,
            );
            out.push_str("}\n\n");
        }
    }
}

fn program_uses_text_runtime(program: &Program) -> bool {
    fn block_has_text(block: &BlockStatement) -> bool {
        block.statements.iter().any(statement_has_text)
    }
    fn statement_has_text(stmt: &Statement) -> bool {
        match stmt {
            Statement::VarDecl {
                declared_type,
                value,
                on_error,
                ..
            } => {
                declared_type
                    .as_deref()
                    .map(|t| matches!(t, "Text" | "Path"))
                    .unwrap_or(false)
                    || matches!(value.as_ref(), Expression::LiteralString(_))
                    || on_error.as_deref().map(block_has_text).unwrap_or(false)
            }
            Statement::FunctionDef {
                body,
                returns,
                params,
                ..
            } => {
                returns
                    .as_deref()
                    .is_some_and(|ty| matches!(ty, "Text" | "Path"))
                    || params.iter().any(|p| {
                        p.param_type
                            .as_deref()
                            .is_some_and(|ty| matches!(ty, "Text" | "Path"))
                    })
                    || block_has_text(body)
            }
            Statement::StructDecl {
                methods, fields, ..
            } => {
                fields
                    .iter()
                    .any(|field| matches!(field.field_type.as_str(), "Text" | "Path"))
                    || methods.iter().any(|method| {
                        method
                            .returns
                            .as_deref()
                            .is_some_and(|ty| matches!(ty, "Text" | "Path"))
                            || method.params.iter().any(|p| {
                                p.param_type
                                    .as_deref()
                                    .is_some_and(|ty| matches!(ty, "Text" | "Path"))
                            })
                            || block_has_text(&method.body)
                    })
            }
            Statement::IfStatement {
                then_block,
                else_block,
                ..
            } => {
                block_has_text(then_block)
                    || else_block
                        .as_ref()
                        .map(|b| block_has_text(b))
                        .unwrap_or(false)
            }
            Statement::WhenBlock {
                cases, else_block, ..
            } => {
                cases.iter().any(|(_, b)| block_has_text(b))
                    || else_block
                        .as_ref()
                        .map(|b| block_has_text(b))
                        .unwrap_or(false)
            }
            Statement::WhileLoop { body, .. } | Statement::LoopStatement { body, .. } => {
                block_has_text(body)
            }
            Statement::DangerAssignOnError { on_error, .. }
            | Statement::DangerCallOnError { on_error, .. }
            | Statement::ListPopOnError { on_error, .. } => block_has_text(on_error),
            Statement::PlaceIn { body, on_error, .. } => {
                block_has_text(body)
                    || on_error
                        .as_ref()
                        .map(|b| block_has_text(b))
                        .unwrap_or(false)
            }
            Statement::MemoryDecl { on_error, .. } => on_error
                .as_ref()
                .map(|b| block_has_text(b))
                .unwrap_or(false),
            Statement::BlockStatement { statements, .. }
            | Statement::OnErrorBlock { statements, .. } => {
                statements.iter().any(statement_has_text)
            }
            _ => false,
        }
    }
    program.statements.iter().any(|stmt| {
        statement_has_text(stmt) || stmt_uses_expression(stmt, expression_uses_text_call)
    })
}

fn expression_contains_call(expr: &Expression, predicate: fn(&str) -> bool) -> bool {
    match expr {
        Expression::Call { name, args } => {
            predicate(name)
                || args
                    .iter()
                    .any(|arg| expression_contains_call(arg, predicate))
        }
        Expression::RunTask { args, .. } | Expression::ListLiteral(args) => args
            .iter()
            .any(|arg| expression_contains_call(arg, predicate)),
        Expression::BinaryOp { left, right, .. } => {
            expression_contains_call(left, predicate)
                || right
                    .as_deref()
                    .is_some_and(|arg| expression_contains_call(arg, predicate))
        }
        Expression::Index { base, index } => {
            expression_contains_call(base, predicate) || expression_contains_call(index, predicate)
        }
        Expression::StructConstruction { fields } => fields
            .values()
            .any(|arg| expression_contains_call(arg, predicate)),
        _ => false,
    }
}

fn expression_uses_text_call(expr: &Expression) -> bool {
    expression_contains_call(expr, |name| {
        matches!(name, "contains" | "find" | "slice" | "concat")
    })
}

fn program_uses_list_runtime(program: &Program) -> bool {
    fn block_has_for(block: &BlockStatement) -> bool {
        block.statements.iter().any(statement_needs_list)
    }
    fn statement_needs_list(stmt: &Statement) -> bool {
        match stmt {
            Statement::ForLoop { .. } => true,
            Statement::VarDecl {
                declared_type,
                on_error,
                ..
            } => {
                declared_type
                    .as_deref()
                    .map(|t| t.ends_with(" List"))
                    .unwrap_or(false)
                    || on_error.as_deref().map(block_has_for).unwrap_or(false)
            }
            Statement::ListPush { .. }
            | Statement::ListPopOnError { .. }
            | Statement::IndexAssignment { .. } => true,
            Statement::FunctionDef {
                body,
                params,
                returns,
                ..
            } => {
                params.iter().any(|p| {
                    p.param_type
                        .as_deref()
                        .and_then(list_elem_from_decl)
                        .is_some()
                }) || returns.as_deref().and_then(list_elem_from_decl).is_some()
                    || block_has_for(body)
            }
            Statement::StructDecl { methods, .. } => methods.iter().any(|method| {
                method.params.iter().any(|p| {
                    p.param_type
                        .as_deref()
                        .and_then(list_elem_from_decl)
                        .is_some()
                }) || method
                    .returns
                    .as_deref()
                    .and_then(list_elem_from_decl)
                    .is_some()
                    || block_has_for(&method.body)
            }),
            Statement::IfStatement {
                then_block,
                else_block,
                ..
            } => {
                block_has_for(then_block)
                    || else_block
                        .as_ref()
                        .map(|b| block_has_for(b))
                        .unwrap_or(false)
            }
            Statement::WhenBlock {
                cases, else_block, ..
            } => {
                cases.iter().any(|(_, b)| block_has_for(b))
                    || else_block
                        .as_ref()
                        .map(|b| block_has_for(b))
                        .unwrap_or(false)
            }
            Statement::WhileLoop { body, .. } | Statement::LoopStatement { body, .. } => {
                block_has_for(body)
            }
            Statement::DangerAssignOnError { on_error, .. }
            | Statement::DangerCallOnError { on_error, .. } => block_has_for(on_error),
            Statement::PlaceIn { body, on_error, .. } => {
                block_has_for(body) || on_error.as_ref().map(|b| block_has_for(b)).unwrap_or(false)
            }
            Statement::MemoryDecl { on_error, .. } => {
                on_error.as_ref().map(|b| block_has_for(b)).unwrap_or(false)
            }
            Statement::BlockStatement { statements, .. }
            | Statement::OnErrorBlock { statements, .. } => {
                statements.iter().any(statement_needs_list)
            }
            _ => false,
        }
    }
    program.statements.iter().any(|stmt| {
        statement_needs_list(stmt)
            || stmt_uses_expression(stmt, |expr| matches!(expr, Expression::ListLiteral(_)))
    })
}

fn expression_uses_fs_call(expr: &Expression) -> (bool, bool, bool) {
    (
        expression_contains_call(expr, |name| name == "fs.list"),
        expression_contains_call(expr, |name| name == "fs.is_dir"),
        expression_contains_call(expr, |name| name == "fs.join"),
    )
}

fn program_uses_fs_runtime(program: &Program) -> (bool, bool, bool) {
    let uses = |predicate: fn(&Expression) -> bool| {
        program
            .statements
            .iter()
            .any(|stmt| stmt_uses_expression(stmt, predicate))
    };
    (
        uses(|expr| expression_uses_fs_call(expr).0),
        uses(|expr| expression_uses_fs_call(expr).1),
        uses(|expr| expression_uses_fs_call(expr).2),
    )
}

fn expression_uses_io_call(expr: &Expression) -> bool {
    match expr {
        Expression::Call { name, args } => {
            let is_io = matches!(
                name.as_str(),
                "output" | "input" | "read" | "write" | "args" | "fs.open"
            );
            is_io
                || name.ends_with(".read_all")
                || name.ends_with(".write")
                || name.ends_with(".close")
                || args.iter().any(expression_uses_io_call)
        }
        Expression::BinaryOp { left, right, .. } => {
            expression_uses_io_call(left)
                || right
                    .as_deref()
                    .map(expression_uses_io_call)
                    .unwrap_or(false)
        }
        Expression::Index { base, index } => {
            expression_uses_io_call(base) || expression_uses_io_call(index)
        }
        Expression::RunTask { args: items, .. } | Expression::ListLiteral(items) => {
            items.iter().any(expression_uses_io_call)
        }
        Expression::StructConstruction { fields } => {
            fields.values().any(|v| expression_uses_io_call(v))
        }
        _ => false,
    }
}

fn expression_uses_args_call(expr: &Expression) -> bool {
    expression_contains_call(expr, |name| name == "args")
}

fn program_uses_io_runtime(program: &Program) -> bool {
    program
        .statements
        .iter()
        .any(|stmt| stmt_uses_expression(stmt, expression_uses_io_call))
}

fn program_uses_args_runtime(program: &Program) -> bool {
    program
        .statements
        .iter()
        .any(|stmt| stmt_uses_expression(stmt, expression_uses_args_call))
}

fn emit_nominal_enums(program: &Program, out: &mut String) {
    for stmt in &program.statements {
        match stmt {
            Statement::LabelDecl { name, variants, .. } if !variants.is_empty() => {
                out.push_str("typedef enum ");
                out.push_str(name);
                out.push_str(" {\n");
                for variant in variants {
                    out.push_str(&format!(
                        "    {}_{} = {},\n",
                        name, variant.name, variant.discriminant
                    ));
                }
                out.push_str("} ");
                out.push_str(name);
                out.push_str(";\n\n");
            }
            Statement::TagDecl { name, variants, .. } if !variants.is_empty() => {
                out.push_str("typedef enum ");
                out.push_str(name);
                out.push_str(" {\n");
                for (index, variant) in variants.iter().enumerate() {
                    out.push_str(&format!("    {}_{} = {},\n", name, variant, index));
                }
                out.push_str("} ");
                out.push_str(name);
                out.push_str(";\n\n");
            }
            _ => {}
        }
    }
}

fn emit_interrupt_runtime(out: &mut String, target: CTarget) {
    if target == CTarget::EspIdf {
        emit_esp_idf_interrupt_runtime(out);
    } else {
        emit_desktop_interrupt_runtime(out);
    }
}

fn emit_esp_idf_interrupt_runtime(out: &mut String) {
    out.push_str(
        r#"typedef void (*SkInterruptHandler)(void *context);

typedef enum {
    InterruptEdge_Rising = 0,
    InterruptEdge_Falling = 1,
    InterruptEdge_Change = 2,
    InterruptEdge_Low = 3,
    InterruptEdge_High = 4
} SkInterruptEdge;

typedef enum {
    GpioPull_None = 0,
    GpioPull_Up = 1,
    GpioPull_Down = 2
} SkGpioPull;

typedef enum {
    SK_INTERRUPT_TIMER,
    SK_INTERRUPT_GPIO
} SkInterruptKind;

typedef struct {
    SkInterruptKind kind;
    int64_t period_ns;
    int gpio_pin;
    SkInterruptHandler handler;
    void *context;
    bool started;
    gptimer_handle_t timer;
} SkInterrupt;

static void sk_interrupt_panic(const char *message) {
    fprintf(stderr, "Runtime error: [SC-RT-320] %s\n", message);
    abort();
}

static bool IRAM_ATTR sk_interrupt_alarm_callback(
    gptimer_handle_t timer,
    const gptimer_alarm_event_data_t *event_data,
    void *opaque
) {
    (void)timer;
    (void)event_data;
    SkInterrupt *interrupt = (SkInterrupt*)opaque;
    if (interrupt && interrupt->handler) interrupt->handler(interrupt->context);
    return false;
}

static void IRAM_ATTR sk_interrupt_gpio_callback(void *opaque) {
    SkInterrupt *interrupt = (SkInterrupt*)opaque;
    if (interrupt && interrupt->handler) interrupt->handler(interrupt->context);
}

static gpio_int_type_t sk_interrupt_gpio_edge(SkInterruptEdge edge) {
    switch (edge) {
        case InterruptEdge_Rising: return GPIO_INTR_POSEDGE;
        case InterruptEdge_Falling: return GPIO_INTR_NEGEDGE;
        case InterruptEdge_Change: return GPIO_INTR_ANYEDGE;
        case InterruptEdge_Low: return GPIO_INTR_LOW_LEVEL;
        case InterruptEdge_High: return GPIO_INTR_HIGH_LEVEL;
        default: sk_interrupt_panic("unsupported GPIO interrupt edge"); return GPIO_INTR_DISABLE;
    }
}

static SkInterrupt* sk_interrupt_periodic(int64_t period_ns) {
    if (period_ns <= 0) sk_interrupt_panic("periodic interrupt duration must be positive");
    SkInterrupt *interrupt = (SkInterrupt*)calloc(1, sizeof(SkInterrupt));
    if (!interrupt) sk_interrupt_panic("interrupt allocation failed");
    interrupt->kind = SK_INTERRUPT_TIMER;
    interrupt->period_ns = period_ns;
    gptimer_config_t timer_config = {
        .clk_src = GPTIMER_CLK_SRC_DEFAULT,
        .direction = GPTIMER_COUNT_UP,
        .resolution_hz = 1000000,
    };
    if (gptimer_new_timer(&timer_config, &interrupt->timer) != ESP_OK) {
        free(interrupt);
        sk_interrupt_panic("hardware timer creation failed");
    }
    return interrupt;
}

static SkInterrupt* sk_interrupt_gpio(int64_t pin, SkInterruptEdge edge, SkGpioPull pull) {
    if (pin < 0 || pin >= GPIO_NUM_MAX) sk_interrupt_panic("GPIO interrupt pin is out of range");
    SkInterrupt *interrupt = (SkInterrupt*)calloc(1, sizeof(SkInterrupt));
    if (!interrupt) sk_interrupt_panic("interrupt allocation failed");
    interrupt->kind = SK_INTERRUPT_GPIO;
    interrupt->gpio_pin = (int)pin;
    gpio_config_t config = {
        .pin_bit_mask = 1ULL << (uint64_t)pin,
        .mode = GPIO_MODE_INPUT,
        .pull_up_en = pull == GpioPull_Up ? GPIO_PULLUP_ENABLE : GPIO_PULLUP_DISABLE,
        .pull_down_en = pull == GpioPull_Down ? GPIO_PULLDOWN_ENABLE : GPIO_PULLDOWN_DISABLE,
        .intr_type = sk_interrupt_gpio_edge(edge),
    };
    if (gpio_config(&config) != ESP_OK) {
        free(interrupt);
        sk_interrupt_panic("GPIO interrupt configuration failed");
    }
    return interrupt;
}

static void sk_interrupt_bind(SkInterrupt *interrupt, SkInterruptHandler handler, void *context) {
    if (!interrupt || !handler || interrupt->started) sk_interrupt_panic("invalid or duplicate interrupt binding");
    interrupt->handler = handler;
    interrupt->context = context;
    if (interrupt->kind == SK_INTERRUPT_GPIO) {
        esp_err_t service = gpio_install_isr_service(ESP_INTR_FLAG_IRAM);
        if (service != ESP_OK && service != ESP_ERR_INVALID_STATE)
            sk_interrupt_panic("GPIO ISR service installation failed");
        if (gpio_isr_handler_add(
                (gpio_num_t)interrupt->gpio_pin,
                sk_interrupt_gpio_callback,
                interrupt
            ) != ESP_OK)
            sk_interrupt_panic("GPIO ISR handler registration failed");
        interrupt->started = true;
        return;
    }
    gptimer_event_callbacks_t callbacks = {
        .on_alarm = sk_interrupt_alarm_callback,
    };
    if (gptimer_register_event_callbacks(interrupt->timer, &callbacks, interrupt) != ESP_OK)
        sk_interrupt_panic("hardware timer callback registration failed");
    uint64_t period_us = ((uint64_t)interrupt->period_ns + 999ULL) / 1000ULL;
    if (period_us == 0) period_us = 1;
    gptimer_alarm_config_t alarm = {
        .alarm_count = period_us,
        .reload_count = 0,
        .flags.auto_reload_on_alarm = true,
    };
    if (gptimer_set_alarm_action(interrupt->timer, &alarm) != ESP_OK)
        sk_interrupt_panic("hardware timer alarm configuration failed");
    if (gptimer_enable(interrupt->timer) != ESP_OK || gptimer_start(interrupt->timer) != ESP_OK)
        sk_interrupt_panic("hardware timer start failed");
    interrupt->started = true;
}

static void sk_interrupt_destroy(SkInterrupt *interrupt) {
    if (!interrupt) return;
    if (interrupt->kind == SK_INTERRUPT_GPIO) {
        if (interrupt->started
            && gpio_isr_handler_remove((gpio_num_t)interrupt->gpio_pin) != ESP_OK)
            sk_interrupt_panic("GPIO ISR handler removal failed");
        free(interrupt->context);
        free(interrupt);
        return;
    }
    if (interrupt->started) {
        if (gptimer_stop(interrupt->timer) != ESP_OK)
            sk_interrupt_panic("hardware timer stop failed");
        if (gptimer_disable(interrupt->timer) != ESP_OK)
            sk_interrupt_panic("hardware timer disable failed");
    }
    if (gptimer_del_timer(interrupt->timer) != ESP_OK)
        sk_interrupt_panic("hardware timer destroy failed");
    free(interrupt->context);
    free(interrupt);
}

static SkInterrupt* sk_interrupt_move(SkInterrupt **source) {
    if (!source) return NULL;
    SkInterrupt *result = *source;
    *source = NULL;
    return result;
}

"#,
    );
}

fn emit_desktop_interrupt_runtime(out: &mut String) {
    out.push_str("typedef void (*SkInterruptHandler)(void *context);\n\n");
    out.push_str("typedef struct {\n");
    out.push_str("    int64_t period_ns;\n");
    out.push_str("    SkInterruptHandler handler;\n");
    out.push_str("    void *context;\n");
    out.push_str("    bool started;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    HANDLE thread;\n");
    out.push_str("    volatile LONG stopping;\n");
    out.push_str("#else\n");
    out.push_str("    pthread_t thread;\n");
    out.push_str("    pthread_mutex_t lock;\n");
    out.push_str("    bool stopping;\n");
    out.push_str("#endif\n");
    out.push_str("} SkInterrupt;\n\n");
    out.push_str("static void sk_interrupt_panic(const char *message) {\n");
    out.push_str("    fprintf(stderr, \"Runtime error: [SC-RT-320] %s\\n\", message);\n");
    out.push_str("    exit(1);\n");
    out.push_str("}\n\n");
    out.push_str("static bool sk_interrupt_is_stopping(SkInterrupt *interrupt) {\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    return InterlockedCompareExchange(&interrupt->stopping, 0, 0) != 0;\n");
    out.push_str("#else\n");
    out.push_str("    bool stopping;\n");
    out.push_str("    if (pthread_mutex_lock(&interrupt->lock) != 0) sk_interrupt_panic(\"interrupt lock failed\");\n");
    out.push_str("    stopping = interrupt->stopping;\n");
    out.push_str("    if (pthread_mutex_unlock(&interrupt->lock) != 0) sk_interrupt_panic(\"interrupt unlock failed\");\n");
    out.push_str("    return stopping;\n");
    out.push_str("#endif\n");
    out.push_str("}\n\n");
    out.push_str("static void sk_interrupt_sleep(int64_t duration_ns) {\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    DWORD millis = (DWORD)((duration_ns + 999999LL) / 1000000LL);\n");
    out.push_str("    Sleep(millis > 0 ? millis : 1);\n");
    out.push_str("#else\n");
    out.push_str("    struct timespec request;\n");
    out.push_str("    request.tv_sec = (time_t)(duration_ns / 1000000000LL);\n");
    out.push_str("    request.tv_nsec = (long)(duration_ns % 1000000000LL);\n");
    out.push_str("    while (nanosleep(&request, &request) != 0 && errno == EINTR) {}\n");
    out.push_str("#endif\n");
    out.push_str("}\n\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("static DWORD WINAPI sk_interrupt_thread_main(LPVOID opaque) {\n");
    out.push_str("#else\n");
    out.push_str("static void* sk_interrupt_thread_main(void *opaque) {\n");
    out.push_str("#endif\n");
    out.push_str("    SkInterrupt *interrupt = (SkInterrupt*)opaque;\n");
    out.push_str("    while (!sk_interrupt_is_stopping(interrupt)) {\n");
    out.push_str("        sk_interrupt_sleep(interrupt->period_ns);\n");
    out.push_str("        if (!sk_interrupt_is_stopping(interrupt)) interrupt->handler(interrupt->context);\n");
    out.push_str("    }\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    return 0;\n");
    out.push_str("#else\n");
    out.push_str("    return NULL;\n");
    out.push_str("#endif\n");
    out.push_str("}\n\n");
    out.push_str("static SkInterrupt* sk_interrupt_periodic(int64_t period_ns) {\n");
    out.push_str("    if (period_ns <= 0) sk_interrupt_panic(\"periodic interrupt duration must be positive\");\n");
    out.push_str("    SkInterrupt *interrupt = (SkInterrupt*)calloc(1, sizeof(SkInterrupt));\n");
    out.push_str("    if (!interrupt) sk_interrupt_panic(\"interrupt allocation failed\");\n");
    out.push_str("    interrupt->period_ns = period_ns;\n");
    out.push_str("#if !defined(_WIN32)\n");
    out.push_str("    if (pthread_mutex_init(&interrupt->lock, NULL) != 0) { free(interrupt); sk_interrupt_panic(\"interrupt mutex initialization failed\"); }\n");
    out.push_str("#endif\n");
    out.push_str("    return interrupt;\n");
    out.push_str("}\n\n");
    out.push_str("static void sk_interrupt_bind(SkInterrupt *interrupt, SkInterruptHandler handler, void *context) {\n");
    out.push_str("    if (!interrupt || !handler || interrupt->started) sk_interrupt_panic(\"invalid or duplicate interrupt binding\");\n");
    out.push_str("    interrupt->handler = handler;\n");
    out.push_str("    interrupt->context = context;\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("    interrupt->thread = CreateThread(NULL, 0, sk_interrupt_thread_main, interrupt, 0, NULL);\n");
    out.push_str(
        "    if (!interrupt->thread) sk_interrupt_panic(\"interrupt thread creation failed\");\n",
    );
    out.push_str("#else\n");
    out.push_str("    if (pthread_create(&interrupt->thread, NULL, sk_interrupt_thread_main, interrupt) != 0) sk_interrupt_panic(\"interrupt thread creation failed\");\n");
    out.push_str("#endif\n");
    out.push_str("    interrupt->started = true;\n");
    out.push_str("}\n\n");
    out.push_str("static void sk_interrupt_destroy(SkInterrupt *interrupt) {\n");
    out.push_str("    if (!interrupt) return;\n");
    out.push_str("    if (interrupt->started) {\n");
    out.push_str("#if defined(_WIN32)\n");
    out.push_str("        InterlockedExchange(&interrupt->stopping, 1);\n");
    out.push_str("        WaitForSingleObject(interrupt->thread, INFINITE);\n");
    out.push_str("        CloseHandle(interrupt->thread);\n");
    out.push_str("#else\n");
    out.push_str("        if (pthread_mutex_lock(&interrupt->lock) != 0) sk_interrupt_panic(\"interrupt stop lock failed\");\n");
    out.push_str("        interrupt->stopping = true;\n");
    out.push_str("        if (pthread_mutex_unlock(&interrupt->lock) != 0) sk_interrupt_panic(\"interrupt stop unlock failed\");\n");
    out.push_str("        if (pthread_join(interrupt->thread, NULL) != 0) sk_interrupt_panic(\"interrupt join failed\");\n");
    out.push_str("#endif\n");
    out.push_str("    }\n");
    out.push_str("#if !defined(_WIN32)\n");
    out.push_str("    pthread_mutex_destroy(&interrupt->lock);\n");
    out.push_str("#endif\n");
    out.push_str("    free(interrupt->context);\n");
    out.push_str("    free(interrupt);\n");
    out.push_str("}\n\n");
    out.push_str("static SkInterrupt* sk_interrupt_move(SkInterrupt **source) {\n");
    out.push_str("    if (!source) return NULL;\n");
    out.push_str("    SkInterrupt *result = *source;\n");
    out.push_str("    *source = NULL;\n");
    out.push_str("    return result;\n");
    out.push_str("}\n\n");
}

pub(super) fn emit_visual_runtime(out: &mut String, needs_window_runtime: bool) {
    out.push_str(
        r##"typedef struct { uint8_t r; uint8_t g; uint8_t b; uint8_t a; } SkColor;
typedef struct { float x; float y; float width; float height; } SkRect;
typedef struct { bool down; bool pressed; bool released; } SkButtonState;
typedef struct {
    Vec2 position;
    Vec2 delta;
    float wheel;
    SkButtonState buttons[3];
} SkMouseInput;
typedef struct {
    SkButtonState keys[256];
    SkMouseInput mouse;
} SkInput;

static SkButtonState sk_input_key(const SkInput *input, int64_t key) {
    SkButtonState empty = {0};
    return input && key >= 0 && key < 256 ? input->keys[key] : empty;
}

static SkButtonState sk_mouse_button(const SkMouseInput *mouse, int64_t button) {
    SkButtonState empty = {0};
    return mouse && button >= 0 && button < 3 ? mouse->buttons[button] : empty;
}

typedef struct {
    int64_t width;
    int64_t height;
    uint32_t *pixels;
} SkCanvas;

static void sk_visual_panic(const char *message) {
    fprintf(stderr, "Runtime error: [SC-RT-330] %s\n", message);
    exit(1);
}

static SkColor sk_color(int64_t r, int64_t g, int64_t b, int64_t a) {
    if (r < 0 || r > 255 || g < 0 || g > 255 || b < 0 || b > 255 || a < 0 || a > 255) {
        sk_visual_panic("color components must be in 0..255");
    }
    return (SkColor){(uint8_t)r, (uint8_t)g, (uint8_t)b, (uint8_t)a};
}

static int sk_hex_digit(char value) {
    if (value >= '0' && value <= '9') return value - '0';
    if (value >= 'a' && value <= 'f') return value - 'a' + 10;
    if (value >= 'A' && value <= 'F') return value - 'A' + 10;
    return -1;
}

static SkColor sk_color_hex(const char *text, int64_t alpha) {
    if (!text) sk_visual_panic("color_hex expects rrggbb or #rrggbb text");
    if (text[0] == '#') text += 1;
    if (strlen(text) != 6) sk_visual_panic("color_hex expects exactly six hexadecimal digits");
    int digits[6];
    for (int index = 0; index < 6; ++index) {
        digits[index] = sk_hex_digit(text[index]);
        if (digits[index] < 0) sk_visual_panic("color_hex contains a non-hexadecimal digit");
    }
    return sk_color(
        digits[0] * 16 + digits[1],
        digits[2] * 16 + digits[3],
        digits[4] * 16 + digits[5],
        alpha
    );
}

#define Color_terminal_black ((SkColor){29, 31, 33, 255})
#define Color_terminal_red ((SkColor){204, 102, 102, 255})
#define Color_terminal_green ((SkColor){181, 189, 104, 255})
#define Color_terminal_yellow ((SkColor){240, 198, 116, 255})
#define Color_terminal_blue ((SkColor){129, 162, 190, 255})
#define Color_terminal_magenta ((SkColor){178, 148, 187, 255})
#define Color_terminal_cyan ((SkColor){138, 190, 183, 255})
#define Color_terminal_white ((SkColor){197, 200, 198, 255})
#define Color_terminal_bright_black ((SkColor){102, 102, 102, 255})
#define Color_terminal_bright_red ((SkColor){213, 78, 83, 255})
#define Color_terminal_bright_green ((SkColor){185, 202, 74, 255})
#define Color_terminal_bright_yellow ((SkColor){231, 197, 71, 255})
#define Color_terminal_bright_blue ((SkColor){122, 166, 218, 255})
#define Color_terminal_bright_magenta ((SkColor){195, 151, 216, 255})
#define Color_terminal_bright_cyan ((SkColor){112, 192, 177, 255})
#define Color_terminal_bright_white ((SkColor){234, 234, 234, 255})
#define Color_black Color_terminal_black
#define Color_red Color_terminal_red
#define Color_green Color_terminal_green
#define Color_yellow Color_terminal_yellow
#define Color_blue Color_terminal_blue
#define Color_magenta Color_terminal_magenta
#define Color_cyan Color_terminal_cyan
#define Color_white Color_terminal_bright_white
#define Color_transparent ((SkColor){0, 0, 0, 0})

static SkRect sk_rect(float x, float y, float width, float height) {
    return (SkRect){x, y, width, height};
}

static int64_t sk_visual_round(double value) {
    // Bounds keep endpoint differences and sums of two squared radii in int64_t.
    if (!(value >= -2147483647.0 && value <= 2147483647.0))
        sk_visual_panic("rounded geometry must be in -2147483647..2147483647");
    return (int64_t)(value >= 0.0 ? value + 0.5 : value - 0.5);
}

static uint32_t sk_color_pack(SkColor color) {
    return ((uint32_t)color.a << 24) | ((uint32_t)color.r << 16)
        | ((uint32_t)color.g << 8) | (uint32_t)color.b;
}

static SkColor sk_color_unpack(uint32_t value) {
    return (SkColor){
        (uint8_t)((value >> 16) & 255),
        (uint8_t)((value >> 8) & 255),
        (uint8_t)(value & 255),
        (uint8_t)((value >> 24) & 255)
    };
}

static SkCanvas sk_canvas_create(int64_t width, int64_t height) {
    if (width <= 0 || height <= 0 || (uint64_t)width > SIZE_MAX / sizeof(uint32_t)
        || (uint64_t)height > SIZE_MAX / ((size_t)width * sizeof(uint32_t))) {
        sk_visual_panic("canvas dimensions must be positive and fit addressable memory");
    }
    SkCanvas canvas = {width, height, NULL};
    canvas.pixels = (uint32_t*)calloc((size_t)width * (size_t)height, sizeof(uint32_t));
    if (!canvas.pixels) sk_visual_panic("canvas framebuffer allocation failed");
    return canvas;
}

static void sk_canvas_destroy(SkCanvas *canvas) {
    if (!canvas) return;
    free(canvas->pixels);
    canvas->pixels = NULL;
    canvas->width = 0;
    canvas->height = 0;
}

static SkCanvas sk_canvas_move(SkCanvas *source) {
    if (!source) {
        SkCanvas empty = {0};
        return empty;
    }
    SkCanvas result = *source;
    source->width = 0;
    source->height = 0;
    source->pixels = NULL;
    return result;
}

static void sk_canvas_blend_pixel(SkCanvas *canvas, int64_t x, int64_t y, SkColor source) {
    if (!canvas || !canvas->pixels || x < 0 || y < 0 || x >= canvas->width || y >= canvas->height) return;
    size_t index = (size_t)y * (size_t)canvas->width + (size_t)x;
    if (source.a == 255) {
        canvas->pixels[index] = sk_color_pack(source);
        return;
    }
    if (source.a == 0) return;
    SkColor target = sk_color_unpack(canvas->pixels[index]);
    uint32_t alpha = source.a;
    uint32_t inverse = 255 - alpha;
    SkColor blended = {
        (uint8_t)((source.r * alpha + target.r * inverse + 127) / 255),
        (uint8_t)((source.g * alpha + target.g * inverse + 127) / 255),
        (uint8_t)((source.b * alpha + target.b * inverse + 127) / 255),
        (uint8_t)(alpha + (target.a * inverse + 127) / 255)
    };
    canvas->pixels[index] = sk_color_pack(blended);
}

static int64_t sk_canvas_clear(SkCanvas *canvas, SkColor color) {
    if (!canvas || !canvas->pixels) sk_visual_panic("clear requires a live Canvas");
    uint32_t packed = sk_color_pack(color);
    size_t count = (size_t)canvas->width * (size_t)canvas->height;
    for (size_t index = 0; index < count; ++index) canvas->pixels[index] = packed;
    return 0;
}

static int64_t sk_canvas_pixel(SkCanvas *canvas, Vec2 position, SkColor color) {
    sk_canvas_blend_pixel(canvas, sk_visual_round(position.x), sk_visual_round(position.y), color);
    return 0;
}

static int64_t sk_canvas_line(SkCanvas *canvas, Vec2 from, Vec2 to, SkColor color) {
    int64_t x0 = sk_visual_round(from.x), y0 = sk_visual_round(from.y);
    int64_t x1 = sk_visual_round(to.x), y1 = sk_visual_round(to.y);
    int64_t dx = x1 >= x0 ? x1 - x0 : x0 - x1;
    int64_t sx = x0 < x1 ? 1 : -1;
    int64_t dy = y1 >= y0 ? y1 - y0 : y0 - y1;
    int64_t sy = y0 < y1 ? 1 : -1;
    if ((x0 < 0 && x1 < 0) || (y0 < 0 && y1 < 0)
        || (x0 >= canvas->width && x1 >= canvas->width)
        || (y0 >= canvas->height && y1 >= canvas->height)) return 0;
    bool horizontal = dx >= dy;
    int64_t major = horizontal ? dx : dy, minor = horizontal ? dy : dx;
    int64_t origin = horizontal ? x0 : y0, direction = horizontal ? sx : sy;
    int64_t limit = horizontal ? canvas->width : canvas->height;
    if (major == 0) { sk_canvas_blend_pixel(canvas, x0, y0, color); return 0; }
    int64_t begin = direction > 0 ? -origin : origin - (limit - 1);
    int64_t end = direction > 0 ? limit - 1 - origin : origin;
    if (begin < 0) begin = 0;
    if (end > major) end = major;
    if (begin > end) return 0;
    // Keep the original Bresenham phase instead of restarting at a clipped endpoint.
    uint64_t numerator = (uint64_t)minor * (uint64_t)begin + (uint64_t)major / 2;
    uint64_t offset = numerator / (uint64_t)major, remainder = numerator % (uint64_t)major;
    for (int64_t step = begin; step <= end; ++step) {
        int64_t x = x0 + sx * (horizontal ? step : (int64_t)offset);
        int64_t y = y0 + sy * (horizontal ? (int64_t)offset : step);
        sk_canvas_blend_pixel(canvas, x, y, color);
        remainder += (uint64_t)minor;
        if (remainder >= (uint64_t)major) { remainder -= (uint64_t)major; ++offset; }
    }
    return 0;
}

static int64_t sk_canvas_fill_rect(SkCanvas *canvas, SkRect area, SkColor color) {
    if (area.width <= 0.0 || area.height <= 0.0) return 0;
    int64_t left = sk_visual_round(area.x);
    int64_t top = sk_visual_round(area.y);
    int64_t right = sk_visual_round(area.x + area.width) - 1;
    int64_t bottom = sk_visual_round(area.y + area.height) - 1;
    if (left < 0) left = 0;
    if (top < 0) top = 0;
    if (right >= canvas->width) right = canvas->width - 1;
    if (bottom >= canvas->height) bottom = canvas->height - 1;
    if (right < left || bottom < top) return 0;
    for (int64_t y = top; y <= bottom; ++y)
        for (int64_t x = left; x <= right; ++x)
            sk_canvas_blend_pixel(canvas, x, y, color);
    return 0;
}

static int64_t sk_canvas_rect(SkCanvas *canvas, SkRect area, SkColor color) {
    if (area.width <= 0.0 || area.height <= 0.0) return 0;
    int64_t left = sk_visual_round(area.x);
    int64_t top = sk_visual_round(area.y);
    int64_t right = sk_visual_round(area.x + area.width) - 1;
    int64_t bottom = sk_visual_round(area.y + area.height) - 1;
    if (right < left || bottom < top) return 0;
    int64_t start_x = left < 0 ? 0 : left;
    int64_t end_x = right >= canvas->width ? canvas->width - 1 : right;
    if ((top >= 0 && top < canvas->height) || (bottom >= 0 && bottom < canvas->height))
        for (int64_t x = start_x; x <= end_x; ++x) {
            if (top >= 0 && top < canvas->height) sk_canvas_blend_pixel(canvas, x, top, color);
            if (bottom != top && bottom >= 0 && bottom < canvas->height)
                sk_canvas_blend_pixel(canvas, x, bottom, color);
        }
    int64_t start_y = top + 1 < 0 ? 0 : top + 1;
    int64_t end_y = bottom - 1 >= canvas->height ? canvas->height - 1 : bottom - 1;
    if ((left >= 0 && left < canvas->width) || (right >= 0 && right < canvas->width))
        for (int64_t y = start_y; y <= end_y; ++y) {
            if (left >= 0 && left < canvas->width) sk_canvas_blend_pixel(canvas, left, y, color);
            if (right != left && right >= 0 && right < canvas->width)
                sk_canvas_blend_pixel(canvas, right, y, color);
    }
    return 0;
}

static void sk_canvas_circle_octants(SkCanvas *canvas, int64_t cx, int64_t cy, int64_t x, int64_t y, SkColor color) {
    sk_canvas_blend_pixel(canvas, cx + x, cy + y, color);
    if (x != 0) sk_canvas_blend_pixel(canvas, cx - x, cy + y, color);
    if (y != 0) sk_canvas_blend_pixel(canvas, cx + x, cy - y, color);
    if (x != 0 && y != 0) sk_canvas_blend_pixel(canvas, cx - x, cy - y, color);
    if (x == y) return;
    sk_canvas_blend_pixel(canvas, cx + y, cy + x, color);
    if (y != 0) sk_canvas_blend_pixel(canvas, cx - y, cy + x, color);
    if (x != 0) sk_canvas_blend_pixel(canvas, cx + y, cy - x, color);
    if (x != 0 && y != 0) sk_canvas_blend_pixel(canvas, cx - y, cy - x, color);
}

static int64_t sk_canvas_circle_x(int64_t radius, int64_t y) {
    int64_t target = radius * radius - y * y;
    int64_t low = 0, high = radius;
    while (low < high) {
        int64_t middle = low + (high - low + 1) / 2;
        if (middle * middle <= target) low = middle;
        else high = middle - 1;
    }
    return low + (target > low * low + low);
}

static int64_t sk_canvas_circle(SkCanvas *canvas, Vec2 center, float radius, SkColor color) {
    if (radius < 0.0) sk_visual_panic("circle radius cannot be negative");
    int64_t cx = sk_visual_round(center.x), cy = sk_visual_round(center.y);
    int64_t x = sk_visual_round(radius), y = 0, error = 1 - x;
    if (cx + x < 0 || cy + x < 0 || cx - x >= canvas->width || cy - x >= canvas->height) return 0;
    if (x > canvas->width && x > canvas->height) {
        int64_t starts[4] = {-cx, cx - (canvas->width - 1), -cy, cy - (canvas->height - 1)};
        int64_t ends[4] = {canvas->width - 1 - cx, cx, canvas->height - 1 - cy, cy};
        for (int i = 0; i < 4; ++i) {
            if (starts[i] < 0) starts[i] = 0;
            if (ends[i] > x) ends[i] = x;
            for (int j = i; j > 0 && starts[j] < starts[j - 1]; --j) {
                int64_t swap = starts[j]; starts[j] = starts[j - 1]; starts[j - 1] = swap;
                swap = ends[j]; ends[j] = ends[j - 1]; ends[j - 1] = swap;
            }
        }
        int64_t previous = -1;
        // Only minor-axis offsets of potentially visible octants are visited.
        for (int i = 0; i < 4; ++i) {
            int64_t begin = starts[i] > previous ? starts[i] : previous + 1;
            for (y = begin; y <= ends[i]; ++y) {
                int64_t horizontal = sk_canvas_circle_x(x, y);
                if (horizontal < y) return 0;
                sk_canvas_circle_octants(canvas, cx, cy, horizontal, y, color);
            }
            if (ends[i] > previous) previous = ends[i];
        }
        return 0;
    }
    while (x >= y) {
        sk_canvas_circle_octants(canvas, cx, cy, x, y, color);
        ++y;
        if (error < 0) error += 2 * y + 1;
        else { --x; error += 2 * (y - x) + 1; }
    }
    return 0;
}

static int64_t sk_canvas_fill_circle(SkCanvas *canvas, Vec2 center, float radius, SkColor color) {
    if (radius < 0.0) sk_visual_panic("fill_circle radius cannot be negative");
    int64_t cx = sk_visual_round(center.x), cy = sk_visual_round(center.y);
    int64_t r = sk_visual_round(radius);
    int64_t radius_squared = r * r;
    if (cx + r < 0 || cy + r < 0 || cx - r >= canvas->width || cy - r >= canvas->height) return 0;
    int64_t left = cx - r < 0 ? -cx : -r;
    int64_t right = cx + r >= canvas->width ? canvas->width - 1 - cx : r;
    int64_t top = cy - r < 0 ? -cy : -r;
    int64_t bottom = cy + r >= canvas->height ? canvas->height - 1 - cy : r;
    for (int64_t y = top; y <= bottom; ++y) {
        int64_t row_squared = radius_squared - y * y;
        for (int64_t x = left; x <= right; ++x)
            if (x * x <= row_squared)
                sk_canvas_blend_pixel(canvas, cx + x, cy + y, color);
    }
    return 0;
}

static SkInt sk_canvas_checksum(const SkCanvas *canvas) {
    if (!canvas || !canvas->pixels) sk_visual_panic("checksum requires a live Canvas");
    uint64_t hash = 1469598103934665603ULL;
    size_t bytes = (size_t)canvas->width * (size_t)canvas->height * sizeof(uint32_t);
    const unsigned char *data = (const unsigned char*)canvas->pixels;
    for (size_t index = 0; index < bytes; ++index) {
        hash ^= data[index];
        hash *= 1099511628211ULL;
    }
    // The public result is Int, including when its configured width is smaller.
    uint64_t mask = (UINT64_C(1) << (sizeof(SkInt) * 8 - 1)) - 1;
    return (SkInt)(hash & mask);
}

"##,
    );
    if !needs_window_runtime {
        return;
    }
    out.push_str(
        r##"typedef struct SkWindowState {
    bool open;
    int64_t width;
    int64_t height;
    bool needs_snapshot;
    SkInput pending;
    SkInput current;
    bool mouse_position_valid;
#if defined(_WIN32)
    HWND hwnd;
    BITMAPINFO bitmap;
#endif
} SkWindowState;
typedef struct { SkWindowState *state; } SkWindow;

static void sk_window_publish_input(SkWindowState *state) {
    if (!state || !state->needs_snapshot) return;
    state->current = state->pending;
    for (int key = 0; key < 256; key++) {
        state->pending.keys[key].pressed = false;
        state->pending.keys[key].released = false;
    }
    for (int button = 0; button < 3; button++) {
        state->pending.mouse.buttons[button].pressed = false;
        state->pending.mouse.buttons[button].released = false;
    }
    state->pending.mouse.delta = (Vec2){0};
    state->pending.mouse.wheel = 0.0f;
    state->needs_snapshot = false;
}

#if defined(_WIN32)
static void sk_window_button(SkButtonState *button, bool down) {
    if (down && !button->down) button->pressed = true;
    if (!down && button->down) button->released = true;
    button->down = down;
}

static void sk_window_mouse_position(SkWindowState *state, LPARAM lparam) {
    float x = (float)(short)LOWORD(lparam);
    float y = (float)(short)HIWORD(lparam);
    if (state->mouse_position_valid) {
        state->pending.mouse.delta.x += x - state->pending.mouse.position.x;
        state->pending.mouse.delta.y += y - state->pending.mouse.position.y;
    }
    state->pending.mouse.position = (Vec2){x, y};
    state->mouse_position_valid = true;
}

static LRESULT CALLBACK sk_window_proc(HWND hwnd, UINT message, WPARAM wparam, LPARAM lparam) {
    SkWindowState *state = (SkWindowState*)GetWindowLongPtrA(hwnd, GWLP_USERDATA);
    if (message == WM_NCCREATE) {
        CREATESTRUCTA *create = (CREATESTRUCTA*)lparam;
        state = (SkWindowState*)create->lpCreateParams;
        SetWindowLongPtrA(hwnd, GWLP_USERDATA, (LONG_PTR)state);
        state->hwnd = hwnd;
    }
    if (message == WM_CLOSE) {
        if (state) state->open = false;
        DestroyWindow(hwnd);
        return 0;
    }
    if (message == WM_DESTROY) {
        if (state) { state->open = false; state->hwnd = NULL; }
        return 0;
    }
    if (state && message == WM_KILLFOCUS) {
        for (int key = 0; key < 256; key++) sk_window_button(&state->pending.keys[key], false);
        for (int button = 0; button < 3; button++) sk_window_button(&state->pending.mouse.buttons[button], false);
        state->mouse_position_valid = false;
    }
    if (state && (message == WM_KEYDOWN || message == WM_SYSKEYDOWN || message == WM_KEYUP || message == WM_SYSKEYUP)) {
        if (wparam < 256) sk_window_button(&state->pending.keys[wparam], message == WM_KEYDOWN || message == WM_SYSKEYDOWN);
    }
    if (state && message == WM_MOUSEMOVE) sk_window_mouse_position(state, lparam);
    if (state && (message == WM_LBUTTONDOWN || message == WM_LBUTTONUP || message == WM_MBUTTONDOWN || message == WM_MBUTTONUP || message == WM_RBUTTONDOWN || message == WM_RBUTTONUP)) {
        sk_window_mouse_position(state, lparam);
        int button = (message == WM_LBUTTONDOWN || message == WM_LBUTTONUP) ? 0 :
            (message == WM_MBUTTONDOWN || message == WM_MBUTTONUP) ? 1 : 2;
        bool down = message == WM_LBUTTONDOWN || message == WM_MBUTTONDOWN || message == WM_RBUTTONDOWN;
        sk_window_button(&state->pending.mouse.buttons[button], down);
        if (down) SetCapture(hwnd);
        else if (!state->pending.mouse.buttons[0].down && !state->pending.mouse.buttons[1].down && !state->pending.mouse.buttons[2].down && GetCapture() == hwnd) ReleaseCapture();
    }
    if (state && message == WM_MOUSEWHEEL) {
        state->pending.mouse.wheel += (float)(short)HIWORD(wparam) / (float)WHEEL_DELTA;
    }
    return DefWindowProcA(hwnd, message, wparam, lparam);
}

static void sk_window_pump(void) {
    MSG message;
    while (PeekMessageA(&message, NULL, 0, 0, PM_REMOVE)) {
        TranslateMessage(&message);
        DispatchMessageA(&message);
    }
}
#endif

static SkWindow sk_window_open(const char *title, int64_t width, int64_t height) {
    if (width <= 0 || height <= 0) sk_visual_panic("window dimensions must be positive");
    SkWindowState *state = (SkWindowState*)calloc(1, sizeof(SkWindowState));
    if (!state) sk_visual_panic("window state allocation failed");
    state->open = true;
    state->width = width;
    state->height = height;
    state->needs_snapshot = true;
#if defined(_WIN32)
    static bool class_registered = false;
    const char *class_name = "SkadiCanvasWindow";
    HINSTANCE instance = GetModuleHandleA(NULL);
    if (!class_registered) {
        WNDCLASSA klass = {0};
        klass.lpfnWndProc = sk_window_proc;
        klass.hInstance = instance;
        klass.lpszClassName = class_name;
        klass.hCursor = LoadCursor(NULL, IDC_ARROW);
        if (!RegisterClassA(&klass) && GetLastError() != ERROR_CLASS_ALREADY_EXISTS)
            sk_visual_panic("Win32 window class registration failed");
        class_registered = true;
    }
    RECT bounds = {0, 0, (LONG)width, (LONG)height};
    AdjustWindowRect(&bounds, WS_OVERLAPPEDWINDOW, FALSE);
    HWND hwnd = CreateWindowExA(
        0, class_name, title ? title : "Skadi Canvas", WS_OVERLAPPEDWINDOW,
        CW_USEDEFAULT, CW_USEDEFAULT, bounds.right - bounds.left, bounds.bottom - bounds.top,
        NULL, NULL, instance, state
    );
    if (!hwnd) {
        free(state);
        sk_visual_panic("Win32 window creation failed");
    }
    state->hwnd = hwnd;
    state->bitmap.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
    state->bitmap.bmiHeader.biWidth = (LONG)width;
    state->bitmap.bmiHeader.biHeight = -(LONG)height;
    state->bitmap.bmiHeader.biPlanes = 1;
    state->bitmap.bmiHeader.biBitCount = 32;
    state->bitmap.bmiHeader.biCompression = BI_RGB;
    ShowWindow(hwnd, SW_SHOW);
    UpdateWindow(hwnd);
#else
    (void)title;
    sk_visual_panic("windows.open is available only on the Win32 backend");
#endif
    return (SkWindow){state};
}

static int64_t sk_window_present(SkWindow *window, const SkCanvas *canvas) {
    if (!window || !window->state || !canvas || !canvas->pixels) sk_visual_panic("present requires live Window and Canvas");
    SkWindowState *state = window->state;
    if (state->width != canvas->width || state->height != canvas->height)
        sk_visual_panic("Window and Canvas dimensions must match");
#if defined(_WIN32)
    sk_window_pump();
    if (!state->open || !state->hwnd) return 1;
    HDC dc = GetDC(state->hwnd);
    if (!dc) sk_visual_panic("Win32 device context acquisition failed");
    StretchDIBits(
        dc, 0, 0, (int)state->width, (int)state->height,
        0, 0, (int)canvas->width, (int)canvas->height,
        canvas->pixels, &state->bitmap, DIB_RGB_COLORS, SRCCOPY
    );
    ReleaseDC(state->hwnd, dc);
#endif
    state->needs_snapshot = true;
    return 0;
}

static bool sk_window_is_open(SkWindow *window) {
    if (!window || !window->state) return false;
#if defined(_WIN32)
    sk_window_pump();
#endif
    sk_window_publish_input(window->state);
    return window->state->open;
}

static SkInput sk_window_input(SkWindow *window) {
    SkInput empty = {0};
    if (!window || !window->state) return empty;
#if defined(_WIN32)
    sk_window_pump();
#endif
    sk_window_publish_input(window->state);
    return window->state->current;
}

static int64_t sk_window_close(SkWindow *window) {
    if (!window || !window->state || !window->state->open) return 1;
    window->state->open = false;
#if defined(_WIN32)
    if (window->state->hwnd) DestroyWindow(window->state->hwnd);
    window->state->hwnd = NULL;
#endif
    return 0;
}

static void sk_window_destroy(SkWindow *window) {
    if (!window || !window->state) return;
    sk_window_close(window);
    free(window->state);
    window->state = NULL;
}

static SkWindow sk_window_move(SkWindow *source) {
    if (!source) {
        SkWindow empty = {0};
        return empty;
    }
    SkWindow result = *source;
    memset(source, 0, sizeof(*source));
    return result;
}

"##,
    );
}

fn program_uses_interrupt_runtime(program: &Program) -> bool {
    program.statements.iter().any(|statement| {
        matches!(
            statement,
            Statement::VarDecl {
                declared_type: Some(declared_type),
                ..
            } if normalize_type_token(declared_type) == "Interrupt"
        ) || matches!(
            statement,
            Statement::OnBlock { trigger, .. } if trigger == "interrupt"
        )
    })
}

pub(super) fn program_uses_visual_runtime(program: &Program) -> bool {
    fn visual_type(raw: &str) -> bool {
        matches!(
            normalize_type_token(raw).as_str(),
            "Color"
                | "Rect"
                | "Canvas"
                | "Window"
                | "Input"
                | "MouseInput"
                | "ButtonState"
                | "Key"
                | "MouseButton"
        )
    }

    fn statement_uses_visual(statement: &Statement) -> bool {
        match statement {
            Statement::VarDecl {
                declared_type,
                value,
                on_error,
                ..
            } => {
                declared_type.as_deref().map(visual_type).unwrap_or(false)
                    || matches!(
                        value.as_ref(),
                        Expression::Call { name, .. }
                            if matches!(
                                name.as_str(),
                                "color" | "color_hex" | "rect" | "canvas" | "windows.open"
                            )
                    )
                    || on_error
                        .as_deref()
                        .is_some_and(|block| block.statements.iter().any(statement_uses_visual))
            }
            Statement::FunctionDef {
                params,
                returns,
                body,
                ..
            } => {
                params
                    .iter()
                    .filter_map(|param| param.param_type.as_deref())
                    .any(visual_type)
                    || returns.as_deref().map(visual_type).unwrap_or(false)
                    || body.statements.iter().any(statement_uses_visual)
            }
            Statement::StructDecl {
                fields, methods, ..
            } => {
                fields.iter().any(|field| visual_type(&field.field_type))
                    || methods
                        .iter()
                        .any(|method| method.body.statements.iter().any(statement_uses_visual))
            }
            Statement::IfStatement {
                then_block,
                else_block,
                ..
            } => {
                then_block.statements.iter().any(statement_uses_visual)
                    || else_block
                        .as_deref()
                        .map(|block| block.statements.iter().any(statement_uses_visual))
                        .unwrap_or(false)
            }
            Statement::WhenBlock {
                cases, else_block, ..
            } => {
                cases
                    .iter()
                    .any(|(_, block)| block.statements.iter().any(statement_uses_visual))
                    || else_block
                        .as_deref()
                        .map(|block| block.statements.iter().any(statement_uses_visual))
                        .unwrap_or(false)
            }
            Statement::ForLoop { body, .. }
            | Statement::WhileLoop { body, .. }
            | Statement::LoopStatement { body, .. }
            | Statement::OnBlock { body, .. } => body.statements.iter().any(statement_uses_visual),
            Statement::PlaceIn { body, on_error, .. } => {
                body.statements.iter().any(statement_uses_visual)
                    || on_error
                        .as_deref()
                        .map(|block| block.statements.iter().any(statement_uses_visual))
                        .unwrap_or(false)
            }
            Statement::DangerAssignOnError { on_error, .. }
            | Statement::DangerCallOnError { on_error, .. }
            | Statement::ListPopOnError { on_error, .. } => {
                on_error.statements.iter().any(statement_uses_visual)
            }
            Statement::BlockStatement { statements, .. }
            | Statement::OnErrorBlock { statements, .. } => {
                statements.iter().any(statement_uses_visual)
            }
            _ => false,
        }
    }

    program.statements.iter().any(statement_uses_visual)
}

pub(super) fn program_uses_window_runtime(program: &Program) -> bool {
    fn window_type(raw: &str) -> bool {
        normalize_type_token(raw) == "Window"
    }

    fn statement_uses_window(statement: &Statement) -> bool {
        match statement {
            Statement::VarDecl {
                declared_type,
                value,
                on_error,
                ..
            } => {
                declared_type.as_deref().map(window_type).unwrap_or(false)
                    || matches!(
                        value.as_ref(),
                        Expression::Call { name, .. } if name == "windows.open"
                    )
                    || on_error
                        .as_deref()
                        .is_some_and(|block| block.statements.iter().any(statement_uses_window))
            }
            Statement::FunctionDef {
                params,
                returns,
                body,
                ..
            } => {
                params
                    .iter()
                    .filter_map(|param| param.param_type.as_deref())
                    .any(window_type)
                    || returns.as_deref().map(window_type).unwrap_or(false)
                    || body.statements.iter().any(statement_uses_window)
            }
            Statement::StructDecl {
                fields, methods, ..
            } => {
                fields.iter().any(|field| window_type(&field.field_type))
                    || methods
                        .iter()
                        .any(|method| method.body.statements.iter().any(statement_uses_window))
            }
            Statement::IfStatement {
                then_block,
                else_block,
                ..
            } => {
                then_block.statements.iter().any(statement_uses_window)
                    || else_block
                        .as_deref()
                        .map(|block| block.statements.iter().any(statement_uses_window))
                        .unwrap_or(false)
            }
            Statement::WhenBlock {
                cases, else_block, ..
            } => {
                cases
                    .iter()
                    .any(|(_, block)| block.statements.iter().any(statement_uses_window))
                    || else_block
                        .as_deref()
                        .map(|block| block.statements.iter().any(statement_uses_window))
                        .unwrap_or(false)
            }
            Statement::ForLoop { body, .. }
            | Statement::WhileLoop { body, .. }
            | Statement::LoopStatement { body, .. }
            | Statement::OnBlock { body, .. } => body.statements.iter().any(statement_uses_window),
            Statement::PlaceIn { body, on_error, .. } => {
                body.statements.iter().any(statement_uses_window)
                    || on_error
                        .as_deref()
                        .map(|block| block.statements.iter().any(statement_uses_window))
                        .unwrap_or(false)
            }
            Statement::DangerAssignOnError { on_error, .. }
            | Statement::DangerCallOnError { on_error, .. }
            | Statement::ListPopOnError { on_error, .. } => {
                on_error.statements.iter().any(statement_uses_window)
            }
            Statement::BlockStatement { statements, .. }
            | Statement::OnErrorBlock { statements, .. } => {
                statements.iter().any(statement_uses_window)
            }
            _ => false,
        }
    }

    program.statements.iter().any(statement_uses_window)
}

fn collect_interrupt_channels(block: &BlockStatement, channels: &mut Vec<String>) {
    for statement in &block.statements {
        match statement {
            Statement::ExpressionStatement { expr, .. } => {
                if let Expression::Call { name, .. } = expr.as_ref()
                    && let Some((channel, "try_send")) = name.split_once('.')
                    && !channels.iter().any(|existing| existing == channel)
                {
                    channels.push(channel.to_string());
                }
            }
            Statement::IfStatement {
                then_block,
                else_block,
                ..
            } => {
                collect_interrupt_channels(then_block, channels);
                if let Some(else_block) = else_block {
                    collect_interrupt_channels(else_block, channels);
                }
            }
            _ => {}
        }
    }
}

fn emit_interrupt_handlers(program: &Program, out: &mut String, state: &mut CodegenState) {
    let top_level_types: HashMap<String, String> = program
        .statements
        .iter()
        .filter_map(|statement| match statement {
            Statement::VarDecl {
                name,
                declared_type: Some(declared_type),
                ..
            } => Some((name.clone(), declared_type.clone())),
            _ => None,
        })
        .collect();

    for (index, statement) in program
        .statements
        .iter()
        .filter(|statement| {
            matches!(
                statement,
                Statement::OnBlock { trigger, .. } if trigger == "interrupt"
            )
        })
        .enumerate()
    {
        let Statement::OnBlock { body, .. } = statement else {
            continue;
        };
        let mut channels = Vec::new();
        collect_interrupt_channels(body, &mut channels);
        out.push_str(&format!("typedef struct SkInterruptContext_{index} {{\n"));
        for channel in &channels {
            out.push_str("    SkChannel *");
            out.push_str(channel);
            out.push_str(";\n");
        }
        out.push_str(&format!("}} SkInterruptContext_{index};\n\n"));
        out.push_str(&format!(
            "static void SK_INTERRUPT_ATTR sk_interrupt_handler_{index}(void *opaque) {{\n"
        ));
        out.push_str(&format!(
            "    SkInterruptContext_{index} *context = (SkInterruptContext_{index}*)opaque;\n"
        ));
        let mut declared = HashMap::new();
        for channel in &channels {
            out.push_str("    SkChannel *");
            out.push_str(channel);
            out.push_str(" = context->");
            out.push_str(channel);
            out.push_str(";\n");
            if let Some(declared_type) = top_level_types.get(channel) {
                declared.insert(channel.clone(), declared_type.clone());
            }
        }
        emit_block(body, out, 1, &mut declared, None, None, state);
        out.push_str("}\n\n");
    }
}

fn emit_function(stmt: &Statement, out: &mut String, state: &mut CodegenState) {
    if let Statement::FunctionDef {
        name,
        params,
        body,
        returns,
        is_danger,
        is_external,
        ..
    } = stmt
    {
        if *is_danger {
            out.push_str("int");
        } else if *is_external && returns.is_none() {
            out.push_str("void");
        } else {
            out.push_str(&map_skadi_type_to_c(returns.as_deref()));
        }
        out.push(' ');
        out.push_str(&if *is_external {
            name.clone()
        } else {
            map_function_name(name)
        });
        out.push('(');
        if params.is_empty() && *is_external && !(*is_danger && returns.is_some()) {
            out.push_str("void");
        }
        for (i, p) in params.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            if !*is_external && let Some(signature) = text_parameter_signature(p) {
                out.push_str(&signature);
                continue;
            }
            if let Some(element) = p.param_type.as_deref().and_then(buffer_element_from_decl) {
                if p.borrow == BorrowMode::View {
                    out.push_str("const ");
                }
                out.push_str(&map_skadi_type_to_c(Some(element)));
                out.push_str(" *");
                out.push_str(&p.name);
                out.push_str(", size_t ");
                out.push_str(&p.name);
                out.push_str("_length");
                continue;
            }
            let c_type = map_skadi_type_to_c(p.param_type.as_deref());
            let is_external_resource = p.param_type.as_deref().is_some_and(|ty| {
                state
                    .external_resources
                    .contains(ty.rsplit('.').next().unwrap_or(ty))
            });
            match p.borrow {
                BorrowMode::Value => out.push_str(&c_type),
                BorrowMode::View if is_external_resource => out.push_str("const void *"),
                BorrowMode::EditMutable | BorrowMode::Move if is_external_resource => {
                    out.push_str("void *")
                }
                BorrowMode::EditMutable => {
                    out.push_str(&c_type);
                    out.push_str(" *");
                }
                BorrowMode::View => {
                    out.push_str("const ");
                    out.push_str(&c_type);
                    out.push_str(" *");
                }
                BorrowMode::Move => out.push_str(&c_type),
            }
            out.push(' ');
            out.push_str(&p.name);
            if !*is_external
                && p.borrow == BorrowMode::EditMutable
                && p.param_type.as_deref().is_some_and(is_text_type)
            {
                out.push_str(&format!(", SkTextOwner *__sk_text_owner_{}", p.name));
            }
            if !*is_external
                && p.borrow == BorrowMode::Value
                && (p
                    .param_type
                    .as_deref()
                    .and_then(list_elem_from_decl)
                    .is_some()
                    || has_owned_struct_fields(p.param_type.as_deref(), &state.list_text_fields))
            {
                out.push_str(&format!(", bool __sk_take_{}", p.name));
            }
        }
        if *is_danger && let Some(ret_ty) = returns.as_deref() {
            if !params.is_empty() {
                out.push_str(", ");
            }
            out.push_str(&map_skadi_type_to_c(Some(ret_ty)));
            out.push_str(" *out");
        }
        if *is_external {
            out.push_str(");\n");
            return;
        }
        out.push_str(") {\n");
        emit_text_parameter_bindings(params, out);
        let mut declared: HashMap<String, String> = params
            .iter()
            .map(|p| {
                (p.name.clone(), {
                    let base = p.param_type.clone().unwrap_or_else(|| "Int".to_string());
                    match p.borrow {
                        BorrowMode::Value => base,
                        BorrowMode::Move => format!("{base}@owned"),
                        BorrowMode::EditMutable | BorrowMode::View => {
                            format!("{base}@borrow")
                        }
                    }
                })
            })
            .collect();
        seed_call_types(&mut declared, state);
        let fn_ctx = FunctionContext {
            is_danger: *is_danger,
            return_type: returns.clone(),
            cleanup_parameters: params,
        };
        if state.debug_probes {
            out.push_str("    sk_debug_enter(\"");
            out.push_str(name);
            out.push_str("\");\n");
            for param in params {
                emit_debug_named_local(out, 1, &param.name, &declared);
            }
        }
        emit_list_parameter_copies(params, out, &mut declared, &fn_ctx, state);
        emit_block(body, out, 1, &mut declared, Some(&fn_ctx), None, state);
        let scope = state
            .cleanup_scopes
            .pop()
            .expect("function parameter scope");
        emit_scope_cleanup(out, "    ", &scope, false);
        emit_move_parameter_cleanup(out, 1, params);
        emit_default_return_tail(out, 1, returns.as_deref(), *is_danger, state.debug_probes);
        out.push_str("}\n");
    }
}

fn text_parameter_signature(p: &crate::ast_nodes::FunctionParam) -> Option<String> {
    if !p.param_type.as_deref().is_some_and(is_text_type) {
        return None;
    }
    match p.borrow {
        BorrowMode::Value => Some(format!("SkTextArgument __sk_text_argument_{}", p.name)),
        BorrowMode::View => Some(format!(
            "const char *const *{}, const SkTextOwner *__sk_text_view_{}",
            p.name, p.name
        )),
        _ => None,
    }
}

fn emit_text_parameter_bindings(params: &[crate::ast_nodes::FunctionParam], out: &mut String) {
    for p in params {
        if p.borrow == BorrowMode::Value && p.param_type.as_deref().is_some_and(is_text_type) {
            out.push_str(&format!(
                "    const char *{} = __sk_text_argument_{}.data;\n",
                p.name, p.name
            ));
        }
    }
}

fn emit_list_parameter_copies(
    params: &[crate::ast_nodes::FunctionParam],
    out: &mut String,
    declared: &mut HashMap<String, String>,
    fn_ctx: &FunctionContext,
    state: &mut CodegenState,
) {
    state.cleanup_scopes.push(CleanupScope::default());
    for param in params
        .iter()
        .filter(|param| param.borrow == BorrowMode::Value)
    {
        let Some(ty) = param.param_type.as_deref() else {
            continue;
        };
        let Some(name) = owned_struct_type(ty, declared) else {
            continue;
        };
        out.push_str(&format!(
            "    {} = sk_struct_{name}_parameter({}, __sk_take_{}, sk_mem_current());\n",
            param.name, param.name, param.name
        ));
        let slot = format!("__sk_struct_parameter_{}", state.next_id());
        out.push_str(&format!("    {name} *{slot} = &{};\n", param.name));
        declared.insert(param.name.clone(), format!("{ty}@owned"));
        state
            .cleanup_scopes
            .last_mut()
            .unwrap()
            .actions
            .push(format!("sk_struct_{name}_drop({slot});"));
        emit_pending_region_failure(out, 1, Some(fn_ctx), None, declared, state);
    }
    for param in params {
        let Some(ty) = param.param_type.as_deref() else {
            continue;
        };
        if !matches!(normalize_type_token(ty).as_str(), "Text" | "Path") {
            continue;
        }
        let name = &param.name;
        if param.borrow == BorrowMode::EditMutable {
            declared.insert(
                super::texts::owner_key(name),
                format!("__sk_text_owner_{name}"),
            );
        } else if param.borrow == BorrowMode::Value {
            let slot = format!("__sk_text_parameter_{}", state.next_id());
            out.push_str(&format!(
                "    SkTextOwner {slot} = sk_text_owner_sized({name}, false, __sk_text_argument_{name}.length);\n"
            ));
            declared.insert(super::texts::owner_key(name), format!("&{slot}"));
            state
                .cleanup_scopes
                .last_mut()
                .unwrap()
                .actions
                .push(format!("sk_text_drop(&{slot});"));
        } else if param.borrow == BorrowMode::View {
            declared.insert(
                super::texts::owner_key(name),
                format!("__sk_text_view_{name}"),
            );
        }
    }
    for param in params
        .iter()
        .filter(|param| param.borrow == BorrowMode::Value)
    {
        let Some(ty) = param.param_type.as_deref() else {
            continue;
        };
        let Some(elem) = list_elem_from_decl(ty) else {
            continue;
        };
        let suffix = list_meta_dynamic(elem).1;
        let name = &param.name;
        let slot = format!("__sk_parameter_cleanup_{}", state.next_id());
        out.push_str(&format!("    SkadiList_{suffix} *{slot} = &{name};\n"));
        declared.insert(name.clone(), format!("{ty}@owned"));
        state
            .cleanup_scopes
            .last_mut()
            .unwrap()
            .actions
            .push(format!(
                "if (__sk_take_{name}) sk_list_{suffix}_free({slot});"
            ));
    }
    for param in params
        .iter()
        .filter(|param| param.borrow == BorrowMode::Value)
    {
        let Some(ty) = param.param_type.as_deref() else {
            continue;
        };
        let Some(elem) = list_elem_from_decl(ty) else {
            continue;
        };
        let suffix = list_meta_dynamic(elem).1;
        let name = &param.name;
        out.push_str(&format!("    if (!__sk_take_{name}) {{ {name} = sk_list_{suffix}_copy({name}, sk_mem_current()); __sk_take_{name} = true; }}\n"));
        out.push_str(&format!("    sk_list_{suffix}_forget({name});\n"));
        emit_pending_region_failure(out, 1, Some(fn_ctx), None, declared, state);
    }
}

fn emit_block(
    block: &BlockStatement,
    out: &mut String,
    indent: usize,
    declared: &mut HashMap<String, String>,
    fn_ctx: Option<&FunctionContext>,
    place_ctx: Option<&PlaceContext>,
    state: &mut CodegenState,
) {
    let place_context = place_ctx.map(|ctx| ctx.restore_region_var.clone());
    let parent_context = state
        .cleanup_scopes
        .last()
        .and_then(|scope| scope.place_context.as_ref());
    let restore_region = if place_context.as_ref() != parent_context {
        place_context.clone()
    } else {
        None
    };
    state.cleanup_scopes.push(CleanupScope {
        place_context,
        restore_region,
        ..Default::default()
    });
    for stmt in &block.statements {
        emit_statement(stmt, out, indent, declared, fn_ctx, place_ctx, state);
        emit_pending_region_failure(out, indent, fn_ctx, place_ctx, declared, state);
    }
    let scope = state.cleanup_scopes.pop().expect("active block scope");
    emit_scope_cleanup(out, &"    ".repeat(indent), &scope, false);
}

fn declaration_cleanup_action(
    stmt: &Statement,
    declared: &mut HashMap<String, String>,
    out: &mut String,
    indent: usize,
    state: &mut CodegenState,
) -> Option<String> {
    let name = match stmt {
        Statement::MemoryDecl { name, .. } | Statement::VarDecl { name, .. } => name,
        _ => return None,
    };
    let ty = declared.get(name)?.clone();
    if matches!(normalize_type_token(&ty).as_str(), "Text" | "Path") {
        let slot = format!("__sk_text_owner_{}", state.next_id());
        if ty.ends_with("@owned")
            && matches!(stmt, Statement::VarDecl { value, .. } if matches!(value.as_ref(), Expression::Call { name, args } if matches!((name.as_str(), args.len()), ("concat" | "fs.join", 2) | ("slice", 3))))
        {
            out.push_str(&format!(
                "{}SkTextOwner {slot} = sk_text_owner_exact({name});\n",
                "    ".repeat(indent)
            ));
        } else {
            out.push_str(&format!(
                "{}SkTextOwner {slot} = sk_text_owner({name}, {});\n",
                "    ".repeat(indent),
                ty.ends_with("@owned")
            ));
        }
        declared.insert(super::texts::owner_key(name), format!("&{slot}"));
        if ty.ends_with("@owned") {
            out.push_str(&format!(
                "{}if (!{name} && !sk_mem_current()) sk_mem_panic(\"text allocation failed\");\n",
                "    ".repeat(indent)
            ));
            out.push_str(&format!(
                "{}sk_temp_forget({name});\n",
                "    ".repeat(indent)
            ));
        }
        return Some(format!("sk_text_drop(&{slot});"));
    }
    if !ty.ends_with("@owned") {
        return None;
    }
    let slot = format!("__sk_cleanup_{}", state.next_id());
    let action = match normalize_type_token(&ty).as_str() {
        "Memory" => format!("sk_mem_region_destroy(*{slot});"),
        "Window" => format!("sk_window_destroy({slot});"),
        "Canvas" => format!("sk_canvas_destroy({slot});"),
        "File" => format!("sk_file_destroy({slot});"),
        "Interrupt" => format!("sk_interrupt_destroy(*{slot});"),
        _ if channel_elem_from_decl(&ty).is_some() => format!("sk_channel_destroy(*{slot});"),
        _ if list_elem_from_decl(&ty).is_some() => {
            let suffix = list_meta_dynamic(list_elem_from_decl(&ty).unwrap()).1;
            format!("sk_list_{suffix}_free({slot});")
        }
        _ if owned_struct_type(&ty, declared).is_some() => {
            format!("sk_struct_{}_drop({slot});", normalize_type_token(&ty))
        }
        _ => return None,
    };
    // Capture the binding's address before a nested scope can shadow its name.
    let c_type = map_skadi_type_to_c(Some(&ty));
    if let Some(ty) = owned_struct_type(&ty, declared) {
        out.push_str(&format!(
            "{}sk_struct_{ty}_forget({name});\n",
            "    ".repeat(indent)
        ));
    } else if let Some(elem) = list_elem_from_decl(&ty) {
        out.push_str(&format!(
            "{}sk_list_{}_forget({name});\n",
            "    ".repeat(indent),
            list_meta_dynamic(elem).1
        ));
    }
    out.push_str(&format!(
        "{}{} *{slot} = ({c_type}*)&{name};\n",
        "    ".repeat(indent),
        c_type
    ));
    Some(action)
}

fn emit_loop_block(
    block: &BlockStatement,
    out: &mut String,
    indent: usize,
    declared: &mut HashMap<String, String>,
    fn_ctx: Option<&FunctionContext>,
    place_ctx: Option<&PlaceContext>,
    state: &mut CodegenState,
) {
    state.loop_scope_depths.push(state.cleanup_scopes.len());
    emit_block(block, out, indent, declared, fn_ctx, place_ctx, state);
    state.loop_scope_depths.pop().expect("active loop scope");
}

fn emit_loop_exit_cleanup(out: &mut String, pad: &str, state: &CodegenState) {
    let depth = *state.loop_scope_depths.last().expect("validated loop exit");
    // Unwind lexical scopes only as far as the innermost loop's body.
    for scope in state.cleanup_scopes[depth..].iter().rev() {
        emit_scope_cleanup(out, pad, scope, true);
    }
}

fn emit_region_failure_return(
    out: &mut String,
    indent: usize,
    fn_ctx: &FunctionContext,
    declared: &HashMap<String, String>,
    state: &CodegenState,
) {
    let pad = "    ".repeat(indent);
    let mut task_names: Vec<_> = declared
        .iter()
        .filter_map(|(name, ty)| {
            let ty = ty.split('@').next().unwrap_or(ty);
            (ty == "Task" || ty.starts_with("Task(")).then_some(name)
        })
        .collect();
    task_names.sort();
    // Implicit recovery must not release storage still used by an unjoined task.
    for name in task_names {
        out.push_str(&format!("{pad}if ({name}.started && !{name}.joined) sk_task_panic(\"SC-RT-303\", \"memory failure cannot unwind an unjoined task\");\n"));
    }
    if fn_ctx.is_danger {
        out.push_str(&format!("{pad}sk_mem_clear_failure(sk_mem_current());\n"));
    }
    for scope in state.cleanup_scopes.iter().rev() {
        emit_scope_cleanup(out, &pad, scope, true);
    }
    emit_move_parameter_cleanup(out, indent, fn_ctx.cleanup_parameters);
    emit_default_return_tail(
        out,
        indent,
        fn_ctx.return_type.as_deref(),
        fn_ctx.is_danger,
        state.debug_probes,
    );
}

fn emit_pending_region_failure(
    out: &mut String,
    indent: usize,
    fn_ctx: Option<&FunctionContext>,
    place_ctx: Option<&PlaceContext>,
    declared: &HashMap<String, String>,
    state: &CodegenState,
) {
    let pad = "    ".repeat(indent);
    if let Some(place_ctx) = place_ctx {
        out.push_str(&format!(
            "{pad}if (sk_mem_failed({})) {{\n",
            place_ctx.memory_name
        ));
        emit_list_allocation_failure(out, indent + 1, fn_ctx, Some(place_ctx), declared, state);
        out.push_str(&format!("{pad}}}\n"));
    } else if state.has_memory_runtime
        && let Some(fn_ctx) = fn_ctx
    {
        // A called function can fail in the caller's active placement.
        out.push_str(&format!("{pad}if (sk_mem_failed(sk_mem_current())) {{\n"));
        emit_region_failure_return(out, indent + 1, fn_ctx, declared, state);
        out.push_str(&format!("{pad}}}\n"));
    }
}

fn emit_scope_cleanup(out: &mut String, pad: &str, scope: &CleanupScope, restore_region: bool) {
    for action in scope.actions.iter().rev() {
        out.push_str(pad);
        out.push_str(action);
        out.push('\n');
    }
    if restore_region && let Some(region) = &scope.restore_region {
        out.push_str(&format!("{pad}sk_mem_set_active({region});\n"));
    }
}

fn emit_move_parameter_cleanup(
    out: &mut String,
    indent: usize,
    params: &[crate::ast_nodes::FunctionParam],
) {
    let pad = "    ".repeat(indent);
    for param in params
        .iter()
        .rev()
        .filter(|param| param.borrow == BorrowMode::Move)
    {
        let param_type = param.param_type.as_deref().unwrap_or("Int");
        let normalized = normalize_type_token(param_type);
        out.push_str(&pad);
        match normalized.as_str() {
            "Canvas" => {
                out.push_str("sk_canvas_destroy(&");
                out.push_str(&param.name);
                out.push_str(");\n");
            }
            "Window" => {
                out.push_str("sk_window_destroy(&");
                out.push_str(&param.name);
                out.push_str(");\n");
            }
            "File" => {
                out.push_str("sk_file_destroy(&");
                out.push_str(&param.name);
                out.push_str(");\n");
            }
            "Interrupt" => {
                out.push_str("sk_interrupt_destroy(");
                out.push_str(&param.name);
                out.push_str(");\n");
            }
            _ if channel_elem_from_decl(&normalized).is_some() => {
                out.push_str("sk_channel_destroy(");
                out.push_str(&param.name);
                out.push_str(");\n");
            }
            _ => {}
        }
    }
}

fn emit_return_cleanup(
    out: &mut String,
    indent: usize,
    state: &CodegenState,
    fn_ctx: Option<&FunctionContext>,
) {
    let pad = "    ".repeat(indent);
    for scope in state.cleanup_scopes.iter().rev() {
        emit_scope_cleanup(out, &pad, scope, true);
    }
    if let Some(ctx) = fn_ctx {
        emit_move_parameter_cleanup(out, indent, ctx.cleanup_parameters);
    }
}

fn emit_returned_value_transfer(
    out: &mut String,
    pad: &str,
    value: Option<&Expression>,
    declared: &HashMap<String, String>,
) {
    if let Some(Expression::VariableReference(name)) = value
        && !declared.get(name).is_some_and(|ty| ty.ends_with("@borrow"))
        && let Some(owner) = declared.get(&super::texts::owner_key(name))
    {
        out.push_str(&format!("{pad}sk_text_detach({owner});\n"));
    }
    if let Some(Expression::VariableReference(name)) = value
        && let Some(ty) = declared.get(name)
        && ty.ends_with("@owned")
        && (list_elem_from_decl(ty).is_some() || owned_struct_type(ty, declared).is_some())
    {
        out.push_str(&format!(
            "{pad}{name} = ({}){{0}};\n",
            map_skadi_type_to_c(Some(ty))
        ));
    }
}

fn emit_return_failure_check(
    out: &mut String,
    indent: usize,
    fn_ctx: &FunctionContext,
    place_ctx: Option<&PlaceContext>,
    declared: &HashMap<String, String>,
    state: &CodegenState,
) {
    let pad = "    ".repeat(indent);
    if let Some(place) = place_ctx {
        out.push_str(&format!(
            "{pad}if (sk_mem_failed({})) goto {};\n",
            place.memory_name, place.fail_label
        ));
    } else {
        out.push_str(&format!("{pad}if (sk_mem_failed(sk_mem_current())) {{\n"));
        emit_region_failure_return(out, indent + 1, fn_ctx, declared, state);
        out.push_str(&format!("{pad}}}\n"));
    }
}

fn collect_call_types(program: &Program) -> HashMap<String, String> {
    let mut call_types = HashMap::new();
    for statement in &program.statements {
        match statement {
            Statement::FunctionDef {
                name,
                params,
                returns,
                is_external,
                ..
            } => {
                call_types.insert(
                    format!("fn:{name}"),
                    returns.clone().unwrap_or_else(|| "Int".to_string()),
                );
                if !*is_external {
                    for (index, param) in params.iter().enumerate() {
                        if let Some(ty) = &param.param_type {
                            call_types.insert(format!("parameter:{name}:{index}"), ty.clone());
                        }
                        if param.borrow == BorrowMode::EditMutable
                            && param.param_type.as_deref().is_some_and(is_text_type)
                        {
                            call_types
                                .insert(format!("textedit:{name}:{index}"), "Text".to_string());
                        }
                        if param.borrow == BorrowMode::Value
                            && param.param_type.as_deref().is_some_and(is_text_type)
                        {
                            call_types
                                .insert(format!("textvalue:{name}:{index}"), "Text".to_string());
                        }
                        if param.borrow == BorrowMode::View
                            && param.param_type.as_deref().is_some_and(is_text_type)
                        {
                            call_types
                                .insert(format!("textview:{name}:{index}"), "Text".to_string());
                        }
                        if param.borrow == BorrowMode::Value
                            && param
                                .param_type
                                .as_deref()
                                .and_then(list_elem_from_decl)
                                .is_some()
                        {
                            call_types.insert(
                                format!("copy:{name}:{index}"),
                                param.param_type.clone().unwrap(),
                            );
                        }
                    }
                }
                if *is_external {
                    call_types.insert(format!("external:{name}"), name.clone());
                    for (index, parameter) in params.iter().enumerate() {
                        if parameter
                            .param_type
                            .as_deref()
                            .and_then(buffer_element_from_decl)
                            .is_some()
                        {
                            let mode = match parameter.borrow {
                                BorrowMode::View => "view",
                                BorrowMode::EditMutable => "edit",
                                _ => continue,
                            };
                            call_types.insert(format!("buffer:{name}:{index}"), mode.to_string());
                        }
                    }
                }
            }
            Statement::StructDecl {
                name,
                fields,
                methods,
                is_resource,
                ..
            } => {
                if *is_resource {
                    call_types.insert(format!("opaque:{name}"), name.clone());
                    continue;
                }
                for field in fields {
                    call_types.insert(
                        format!("field:{name}.{}", field.name),
                        field.field_type.clone(),
                    );
                }
                for method in methods {
                    call_types.insert(
                        format!("method:{name}.{}", method.name),
                        method.returns.clone().unwrap_or_else(|| "Int".to_string()),
                    );
                    for (index, param) in method.params.iter().enumerate() {
                        if let Some(ty) = &param.param_type {
                            call_types.insert(
                                format!("parameter:{name}.{}:{index}", method.name),
                                ty.clone(),
                            );
                        }
                        if param.borrow == BorrowMode::EditMutable
                            && param.param_type.as_deref().is_some_and(is_text_type)
                        {
                            call_types.insert(
                                format!("textedit:{name}.{}:{index}", method.name),
                                "Text".to_string(),
                            );
                        }
                        if param.borrow == BorrowMode::Value
                            && param.param_type.as_deref().is_some_and(is_text_type)
                        {
                            call_types.insert(
                                format!("textvalue:{name}.{}:{index}", method.name),
                                "Text".to_string(),
                            );
                        }
                        if param.borrow == BorrowMode::View
                            && param.param_type.as_deref().is_some_and(is_text_type)
                        {
                            call_types.insert(
                                format!("textview:{name}.{}:{index}", method.name),
                                "Text".to_string(),
                            );
                        }
                        if param.borrow == BorrowMode::Value
                            && param
                                .param_type
                                .as_deref()
                                .and_then(list_elem_from_decl)
                                .is_some()
                        {
                            call_types.insert(
                                format!("copy:{name}.{}:{index}", method.name),
                                param.param_type.clone().unwrap(),
                            );
                        }
                    }
                }
            }
            _ => {}
        }
    }
    call_types
}

fn seed_call_types(declared: &mut HashMap<String, String>, state: &CodegenState) {
    for (name, return_type) in &state.call_types {
        declared.insert(format!("\0skadi:{name}"), return_type.clone());
    }
    for (name, fields) in &state.list_text_fields {
        if !fields.is_empty() {
            declared.insert(format!("\0skadi:struct:{name}"), fields.join("|"));
        }
    }
}

fn has_owned_struct_fields(ty: Option<&str>, fields: &HashMap<String, Vec<String>>) -> bool {
    ty.and_then(|ty| fields.get(&normalize_type_token(ty)))
        .is_some_and(|fields| !fields.is_empty())
}

fn owned_struct_type(ty: &str, declared: &HashMap<String, String>) -> Option<String> {
    let name = normalize_type_token(ty);
    declared
        .contains_key(&format!("\0skadi:struct:{name}"))
        .then_some(name)
}

fn expression_returns_owned_struct(expr: &Expression, declared: &HashMap<String, String>) -> bool {
    match expr {
        Expression::Call { name, .. } => {
            call_return_type(name, declared)
                .is_some_and(|ty| owned_struct_type(ty, declared).is_some())
                || name.split_once('.').is_some_and(|(receiver, method)| {
                    method == "receive"
                        && declared
                            .get(receiver)
                            .and_then(|ty| channel_elem_from_decl(ty))
                            .is_some_and(|ty| owned_struct_type(ty, declared).is_some())
                })
        }
        Expression::WaitTask { .. } => true,
        _ => false,
    }
}

fn call_return_type<'a>(name: &str, declared: &'a HashMap<String, String>) -> Option<&'a str> {
    if let Some((receiver, method)) = name.split_once('.')
        && let Some(receiver_type) = declared.get(receiver)
    {
        let receiver_type = normalize_type_token(receiver_type);
        let key = format!("\0skadi:method:{receiver_type}.{method}");
        return declared.get(&key).map(String::as_str);
    }
    let short = name.rsplit('.').next().unwrap_or(name);
    let decoded = super::names::display_name(short);
    declared
        .get(&format!("\0skadi:fn:{name}"))
        .or_else(|| declared.get(&format!("\0skadi:fn:{short}")))
        .or_else(|| declared.get(&format!("\0skadi:fn:{decoded}")))
        .map(String::as_str)
}

fn is_external_resource_type(raw: &str, declared: &HashMap<String, String>) -> bool {
    let normalized = normalize_type_token(raw);
    declared.contains_key(&format!("\0skadi:opaque:{normalized}"))
}

fn buffer_element_from_decl(raw: &str) -> Option<&str> {
    raw.strip_prefix("Buffer(")
        .and_then(|inner| inner.strip_suffix(')'))
        .map(str::trim)
}

fn external_buffer_mode<'a>(
    function_name: &str,
    index: usize,
    declared: &'a HashMap<String, String>,
) -> Option<&'a str> {
    let short_name = function_name.rsplit('.').next().unwrap_or(function_name);
    declared
        .get(&format!("\0skadi:buffer:{short_name}:{index}"))
        .map(String::as_str)
}

fn emit_list_array_item(
    item: &Expression,
    elem: &str,
    declared: &HashMap<String, String>,
    protect: bool,
) -> String {
    let value = if let Expression::StructConstruction { fields } = item {
        emit_struct_literal(fields, Some(elem), declared)
    } else if normalize_type_token(elem) == "Symbol" {
        emit_contextual_expr(item, Some(elem), declared)
    } else {
        emit_text_operand(item, declared, protect && is_text_type(elem))
    };
    if let Some(ty) = owned_struct_type(elem, declared).filter(|_| protect) {
        format!("sk_struct_{ty}_read({value})")
    } else {
        value
    }
}

fn call_signature(function_name: &str, declared: &HashMap<String, String>) -> String {
    if let Some((receiver, method)) = function_name.split_once('.')
        && let Some(ty) = declared.get(receiver)
    {
        format!("{}.{}", normalize_type_token(ty), method)
    } else {
        super::names::display_name(function_name.rsplit('.').next().unwrap_or(function_name))
    }
}

fn emit_call_arguments(
    function_name: &str,
    args: &[Expression],
    declared: &HashMap<String, String>,
) -> Vec<String> {
    let mut rendered = Vec::new();
    let signature = call_signature(function_name, declared);
    for (index, argument) in args.iter().enumerate() {
        let copy_type = declared.get(&format!("\0skadi:copy:{signature}:{index}"));
        if let (Some(ty), Expression::ListLiteral(items)) = (copy_type, argument) {
            let elem = list_elem_from_decl(ty).unwrap();
            let (c_type, suffix) = list_meta_dynamic(elem);
            let protect = items
                .iter()
                .any(|item| expression_contains_call(item, |_| true));
            let values = items
                .iter()
                .map(|item| emit_list_array_item(item, elem, declared, protect))
                .collect::<Vec<_>>();
            if values.is_empty() {
                rendered.push(format!("sk_list_{suffix}_new()"));
            } else {
                rendered.push(format!(
                    "sk_list_{suffix}_from_array(({c_type}[]){{{}}}, {})",
                    values.join(", "),
                    values.len()
                ));
            }
        } else if external_buffer_mode(function_name, index, declared).is_some()
            && let Expression::ViewBorrow(name) | Expression::EditBorrow(name) = argument
        {
            rendered.push(format!("{name}.data"));
            rendered.push(format!("{name}.len"));
        } else {
            let record = if matches!(
                argument,
                Expression::ViewBorrow(_) | Expression::EditBorrow(_) | Expression::Move(_)
            ) {
                None
            } else {
                declared
                    .get(&format!("\0skadi:parameter:{signature}:{index}"))
                    .and_then(|ty| owned_struct_type(ty, declared))
            };
            let takes_struct = record.is_some();
            let value = if let Some(ty) = record {
                let value = if let Expression::StructConstruction { fields } = argument {
                    emit_struct_literal(fields, Some(&ty), declared)
                } else {
                    emit_expr(argument, declared)
                };
                format!("sk_struct_{ty}_read({value})")
            } else if let Expression::StructConstruction { fields } = argument {
                let ty = declared
                    .get(&format!("\0skadi:parameter:{signature}:{index}"))
                    .map(String::as_str);
                emit_struct_literal(fields, ty, declared)
            } else {
                emit_contextual_expr(
                    argument,
                    declared
                        .get(&format!("\0skadi:parameter:{signature}:{index}"))
                        .map(String::as_str),
                    declared,
                )
            };
            rendered.push(
                if declared.contains_key(&format!("\0skadi:textvalue:{signature}:{index}")) {
                    emit_text_argument(argument, declared, true)
                } else {
                    value
                },
            );
            if takes_struct {
                rendered.push(expression_returns_owned_struct(argument, declared).to_string());
            }
        }
        if copy_type.is_some() {
            // Fresh results already have a sole owner; copying them again would leak the temporary.
            rendered.push(
                (matches!(argument, Expression::ListLiteral(_))
                    || expression_returns_owned_list(argument, declared))
                .to_string(),
            );
        }
        if declared.contains_key(&format!("\0skadi:textedit:{signature}:{index}")) {
            let Expression::EditBorrow(name) = argument else {
                unreachable!("validated edit Text argument")
            };
            rendered.push(
                declared
                    .get(&super::texts::owner_key(name))
                    .expect("edit Text binding owner")
                    .clone(),
            );
        }
        if declared.contains_key(&format!("\0skadi:textview:{signature}:{index}")) {
            let Expression::ViewBorrow(name) = argument else {
                unreachable!("validated view Text argument")
            };
            rendered.push(declared[&super::texts::owner_key(name)].clone());
        }
    }
    rendered
}

fn emit_fallible_user_call_prefix(
    name: &str,
    args: &[Expression],
    result: Option<&str>,
    declared: &HashMap<String, String>,
) -> String {
    let mut rendered = emit_call_arguments(name, args, declared);
    let mut function = call_function_name(name, declared);
    if let Some((receiver, method)) = name.split_once('.')
        && let Some(ty) = declared.get(receiver)
        && declared.contains_key(&format!(
            "\0skadi:method:{}.{}",
            normalize_type_token(ty),
            method
        ))
    {
        function = format!("{}_{}", normalize_type_token(ty), method);
        rendered.insert(
            0,
            if receiver == "my" {
                "my".to_string()
            } else {
                emit_binding_address(receiver, declared)
            },
        );
    }
    if let Some(result) = result {
        rendered.push(format!("&{result}"));
    }
    format!("{function}({}", rendered.join(", "))
}

fn infer_scalar_declaration_type(
    value: &Expression,
    declared: &HashMap<String, String>,
    state: &CodegenState,
) -> Option<String> {
    match value {
        Expression::LiteralDuration { .. } => return Some("Duration".to_string()),
        Expression::LiteralByteSize { .. } => return Some("ByteSize".to_string()),
        Expression::LiteralAngle { .. } => return Some("Angle".to_string()),
        Expression::VariableReference(name) => {
            if let Some(declared_type) = declared.get(name) {
                return Some(normalize_type_token(declared_type));
            }
        }
        Expression::Index { base, .. } => {
            if let Some(element) =
                list_expression_type(base, declared).and_then(list_elem_from_decl)
            {
                return Some(normalize_type_token(element));
            }
        }
        Expression::Call { name, .. } if matches!(name.as_str(), "as_nanoseconds" | "as_bytes") => {
            return Some("i64".to_string());
        }
        Expression::Call { name, args } if name == "abs" && args.len() == 1 => {
            if let Some(suffix) = fixed_integer_expr_suffix(&args[0], declared) {
                return Some(suffix.to_string());
            }
        }
        Expression::Call { name, .. } => {
            if let Some(return_type) = state.function_returns.get(name) {
                return Some(normalize_type_token(return_type));
            }
        }
        _ => {}
    }

    match expr_kind(value, declared) {
        ExprKind::Int => Some("Int".to_string()),
        ExprKind::Float => Some("Float".to_string()),
        ExprKind::F64 => Some("f64".to_string()),
        ExprKind::Bool => Some("Bool".to_string()),
        ExprKind::Char => Some("Char".to_string()),
        ExprKind::Symbol => Some("Symbol".to_string()),
        ExprKind::Text => Some("Text".to_string()),
        ExprKind::Unknown => None,
    }
}

fn temporary_struct_entries(ty: &str, declared: &HashMap<String, String>) -> usize {
    declared
        .get(&format!("\0skadi:struct:{}", normalize_type_token(ty)))
        .map(|fields| fields.split('|').count())
        .unwrap_or(0)
}

fn temporary_record_entries(expr: &Expression, declared: &HashMap<String, String>) -> usize {
    match expr {
        Expression::VariableReference(name) => declared
            .get(name)
            .map(|ty| temporary_struct_entries(ty, declared))
            .unwrap_or(0),
        Expression::Call { name, .. } => call_return_type(name, declared)
            .map(|ty| temporary_struct_entries(ty, declared))
            .unwrap_or_else(|| {
                name.split_once('.')
                    .and_then(|(receiver, _)| {
                        declared
                            .get(receiver)
                            .and_then(|ty| channel_elem_from_decl(ty))
                    })
                    .map(|ty| temporary_struct_entries(ty, declared))
                    .unwrap_or(0)
            }),
        Expression::WaitTask { task_name, .. } => task_result_type(task_name, declared)
            .map(|ty| temporary_struct_entries(ty, declared))
            .unwrap_or(0),
        Expression::Index { base, .. } => list_expression_type(base, declared)
            .and_then(list_elem_from_decl)
            .map(|ty| temporary_struct_entries(ty, declared))
            .unwrap_or(0),
        Expression::MemberAccess { base, field } => declared
            .get(base)
            .and_then(|ty| {
                declared.get(&format!(
                    "\0skadi:field:{}.{}",
                    normalize_type_token(ty),
                    field
                ))
            })
            .map(|ty| temporary_struct_entries(ty, declared))
            .unwrap_or(0),
        Expression::StructConstruction { fields } => fields
            .values()
            .map(|value| {
                if is_text_expr(value, declared) {
                    1
                } else {
                    temporary_record_entries(value, declared)
                }
            })
            .sum(),
        _ => 0,
    }
}

fn temporary_call_entries(
    name: &str,
    args: &[Expression],
    declared: &HashMap<String, String>,
) -> usize {
    let mut entries: usize = args
        .iter()
        .map(|arg| temporary_expression_entries(arg, declared))
        .sum();
    let protect = args
        .iter()
        .any(|arg| expression_contains_call(arg, |_| true));
    // Mirror only explicit read registration, not arbitrary scalar/runtime calls.
    if let Some((receiver, method)) = name.split_once('.')
        && matches!(method, "text" | "measure_text")
        && declared.get(receiver).is_some_and(|ty| {
            normalize_type_token(ty.strip_suffix("@borrow").unwrap_or(ty)) == "Canvas"
        })
    {
        entries += 1;
    }
    match name {
        "contains" | "find" | "concat" | "fs.join" | "write" if protect => entries += args.len(),
        "slice"
            if protect
                && args
                    .first()
                    .is_some_and(|arg| text_binding_metadata(arg, declared).is_none()) =>
        {
            entries += 1
        }
        "windows.open"
            if args[1..]
                .iter()
                .any(|arg| expression_contains_call(arg, |_| true)) =>
        {
            entries += 1
        }
        "fs.open"
            if args
                .get(1)
                .is_some_and(|arg| expression_contains_call(arg, |_| true)) =>
        {
            entries += 1
        }
        _ => {}
    }
    let signature = call_signature(name, declared);
    for (index, arg) in args.iter().enumerate() {
        if declared.contains_key(&format!("\0skadi:textvalue:{signature}:{index}")) {
            entries += 1;
        }
        if !matches!(
            arg,
            Expression::ViewBorrow(_) | Expression::EditBorrow(_) | Expression::Move(_)
        ) {
            entries += declared
                .get(&format!("\0skadi:parameter:{signature}:{index}"))
                .map(|ty| temporary_struct_entries(ty, declared))
                .unwrap_or(0);
        }
        if let Expression::ListLiteral(items) = arg
            && let Some(ty) = declared.get(&format!("\0skadi:copy:{signature}:{index}"))
            && let Some(elem) = list_elem_from_decl(ty)
            && items
                .iter()
                .any(|item| expression_contains_call(item, |_| true))
        {
            entries += items.len()
                * if is_text_type(elem) {
                    1
                } else {
                    temporary_struct_entries(elem, declared)
                };
        }
    }
    entries
}

fn temporary_expression_entries(expr: &Expression, declared: &HashMap<String, String>) -> usize {
    let owned = if expression_returns_owned_text(expr, declared)
        || expression_returns_owned_list(expr, declared)
        || matches!(expr, Expression::WaitTask { task_name, .. } if task_result_type(task_name, declared).is_some_and(is_text_type))
    {
        1
    } else if expression_returns_owned_struct(expr, declared) {
        temporary_record_entries(expr, declared)
    } else {
        0
    };
    owned
        + match expr {
            Expression::Call { name, args } => temporary_call_entries(name, args, declared),
            Expression::RunTask { args, .. } | Expression::ListLiteral(args) => args
                .iter()
                .map(|arg| temporary_expression_entries(arg, declared))
                .sum(),
            Expression::WaitTask { timeout, .. } => timeout
                .as_deref()
                .map(|expr| temporary_expression_entries(expr, declared))
                .unwrap_or(0),
            Expression::StructConstruction { fields } => {
                let protect = fields
                    .values()
                    .any(|value| expression_contains_call(value, |_| true));
                fields
                    .values()
                    .map(|value| {
                        temporary_expression_entries(value, declared)
                            + usize::from(protect && is_text_expr(value, declared))
                    })
                    .sum()
            }
            Expression::Index { base, index } => {
                temporary_expression_entries(base, declared)
                    + temporary_expression_entries(index, declared)
                    + usize::from(
                        expr_kind(base, declared) == ExprKind::Text
                            && !is_text_list_expr(base, declared)
                            && text_binding_metadata(base, declared).is_none()
                            && expression_contains_call(index, |_| true),
                    )
            }
            Expression::BinaryOp { left, right, op } => {
                temporary_expression_entries(left, declared)
                    + right
                        .as_deref()
                        .map(|expr| temporary_expression_entries(expr, declared))
                        .unwrap_or(0)
                    + if matches!(op.as_str(), "==" | "!=")
                        && is_text_expr(left, declared)
                        && right
                            .as_deref()
                            .is_some_and(|expr| is_text_expr(expr, declared))
                        && (expression_contains_call(left, |_| true)
                            || right
                                .as_deref()
                                .is_some_and(|expr| expression_contains_call(expr, |_| true)))
                    {
                        2
                    } else {
                        0
                    }
            }
            _ => 0,
        }
}

fn statement_temporary_capacity(stmt: &Statement, declared: &HashMap<String, String>) -> usize {
    let mut entries = super::temporaries::capacity_typed(
        stmt,
        |expr| temporary_expression_entries(expr, declared),
        |name, args| temporary_call_entries(name, args, declared),
    );
    if let Statement::Assignment { target, value, .. } = stmt
        && let Expression::ListLiteral(items) = value.as_ref()
        && items
            .iter()
            .any(|item| expression_contains_call(item, |_| true))
        && let Some(elem) = declared.get(target).and_then(|ty| list_elem_from_decl(ty))
    {
        entries += items.len()
            * if is_text_type(elem) {
                1
            } else {
                temporary_struct_entries(elem, declared)
            };
    }
    entries
}

fn emit_statement(
    stmt: &Statement,
    out: &mut String,
    indent: usize,
    declared: &mut HashMap<String, String>,
    fn_ctx: Option<&FunctionContext>,
    place_ctx: Option<&PlaceContext>,
    state: &mut CodegenState,
) {
    let loc = stmt.location();
    let collision = state
        .statement_collisions
        .entry((loc.line, loc.column))
        .and_modify(|count| *count += 1)
        .or_insert(1);
    let statement_id = format!("SK-STMT@{}:{}#{}", loc.line, loc.column, collision);
    out.push_str(&"    ".repeat(indent));
    out.push_str("/* ");
    out.push_str(&statement_id);
    out.push_str(" */\n");
    let generated_start_line = generated_line(out);

    if state.debug_probes {
        out.push_str(&"    ".repeat(indent));
        out.push_str("sk_debug_probe(\"");
        out.push_str(&statement_id);
        out.push_str("\");\n");
    }

    let capacity = if state.has_memory_runtime {
        statement_temporary_capacity(stmt, declared)
    } else {
        0
    };
    let temporary = (capacity != 0).then(|| format!("__sk_temporary_{}", state.next_id()));
    if let Some(name) = &temporary {
        let pad = "    ".repeat(indent);
        out.push_str(&format!("{pad}SkTempEntry {name}_entries[{capacity}];\n{pad}SkTempFrame {name};\n{pad}sk_temp_begin(&{name}, {name}_entries, {capacity});\n"));
        state.cleanup_scopes.push(CleanupScope {
            actions: vec![format!("sk_temp_end(&{name});")],
            place_context: place_ctx.map(|ctx| ctx.restore_region_var.clone()),
            ..Default::default()
        });
    }
    emit_statement_body(stmt, out, indent, declared, fn_ctx, place_ctx, state);
    if let Some(action) = declaration_cleanup_action(stmt, declared, out, indent, state) {
        let index = state.cleanup_scopes.len() - 1 - usize::from(temporary.is_some());
        state.cleanup_scopes[index].actions.push(action);
    }
    if temporary.is_some() {
        let scope = state.cleanup_scopes.pop().unwrap();
        emit_scope_cleanup(out, &"    ".repeat(indent), &scope, false);
    }
    if state.debug_probes {
        emit_debug_local_update(stmt, out, indent, declared);
    }

    let generated_end_line = generated_line(out)
        .saturating_sub(1)
        .max(generated_start_line);
    state.source_map.push(CodegenSourceMapEntry {
        statement_id,
        statement_kind: statement_kind(stmt),
        source_line: loc.line,
        source_col: loc.column,
        generated_start_line,
        generated_end_line,
    });
}

fn emit_debug_local_update(
    statement: &Statement,
    out: &mut String,
    indent: usize,
    declared: &HashMap<String, String>,
) {
    let name = match statement {
        Statement::VarDecl { name, .. } if indent == 1 => name,
        Statement::Assignment { target, .. } | Statement::IncDec { target, .. } => target,
        _ => return,
    };
    let Some(raw_type) = declared.get(name) else {
        return;
    };
    emit_debug_named_local_with_type(out, indent, name, raw_type);
}

fn emit_debug_named_local(
    out: &mut String,
    indent: usize,
    name: &str,
    declared: &HashMap<String, String>,
) {
    let Some(raw_type) = declared.get(name) else {
        return;
    };
    emit_debug_named_local_with_type(out, indent, name, raw_type);
}

fn emit_debug_named_local_with_type(out: &mut String, indent: usize, name: &str, raw_type: &str) {
    let normalized = normalize_type_token(raw_type);
    let value = if raw_type.ends_with("@borrow") {
        format!("(*{name})")
    } else {
        name.to_string()
    };
    let function = match normalized.as_str() {
        "Float" | "f32" | "f64" | "Angle" => "sk_debug_local_f64",
        "Bool" | "bool" => "sk_debug_local_bool",
        "Char" | "char" => "sk_debug_local_char",
        "Symbol" => "sk_debug_local_i64",
        "Text" | "Path" => "sk_debug_local_text",
        "Int" | "i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "u64" | "Time"
        | "Duration" | "ByteSize" => "sk_debug_local_i64",
        _ => return,
    };
    out.push_str(&"    ".repeat(indent));
    out.push_str(function);
    out.push_str("(\"");
    out.push_str(&super::names::display_name(name));
    out.push_str("\", \"");
    out.push_str(&normalized);
    out.push_str("\", ");
    out.push_str(&value);
    out.push_str(");\n");
}

fn generated_line(out: &str) -> u32 {
    out.bytes().filter(|byte| *byte == b'\n').count() as u32 + 1
}

fn statement_kind(statement: &Statement) -> &'static str {
    match statement {
        Statement::VarDecl { .. } => "variable_declaration",
        Statement::MemoryDecl { .. } => "memory_declaration",
        Statement::Assignment { .. } => "assignment",
        Statement::IndexAssignment { .. } => "index_assignment",
        Statement::IncDec { .. } => "increment_decrement",
        Statement::FieldAssignment { .. } => "field_assignment",
        Statement::FunctionDef { .. } => "function_declaration",
        Statement::IfStatement { .. } => "if",
        Statement::ForLoop { .. } => "loop_iteration",
        Statement::WhenBlock { .. } => "when",
        Statement::WhileLoop { .. } => "while",
        Statement::LoopStatement { .. } => "loop",
        Statement::BreakStatement { .. } => "break",
        Statement::ContinueStatement { .. } => "continue",
        Statement::PassStatement { .. } => "pass",
        Statement::LabelDecl { .. } => "label_declaration",
        Statement::TagDecl { .. } => "tag_declaration",
        Statement::StructDecl { .. } => "struct_declaration",
        Statement::OnBlock { .. } => "event_handler",
        Statement::DangerAssignOnError { .. } => "danger_assignment",
        Statement::DangerCallOnError { .. } => "danger_call",
        Statement::ListPush { .. } => "list_push",
        Statement::ListPopOnError { .. } => "list_pop",
        Statement::PlaceIn { .. } => "memory_scope",
        Statement::MemoryClear { .. } => "memory_clear",
        Statement::StopTask { .. } => "task_stop",
        Statement::ReturnError { .. } => "error_return",
        Statement::ReturnStatement { .. } => "return",
        Statement::ExpressionStatement { .. } => "expression",
        Statement::BlockStatement { .. } => "block",
        Statement::OnErrorBlock { .. } => "error_handler",
    }
}

fn expression_borrows_list_storage(expr: &Expression, list_name: &str) -> bool {
    matches!(expr, Expression::Index { base, .. }
        if matches!(base.as_ref(), Expression::VariableReference(name) if name == list_name))
}

fn emit_statement_body(
    stmt: &Statement,
    out: &mut String,
    indent: usize,
    declared: &mut HashMap<String, String>,
    fn_ctx: Option<&FunctionContext>,
    place_ctx: Option<&PlaceContext>,
    state: &mut CodegenState,
) {
    let pad = "    ".repeat(indent);
    match stmt {
        Statement::MemoryDecl {
            name,
            size,
            kind,
            allow_grow,
            allow_drop,
            on_error,
            ..
        } => {
            let size_expr = emit_expr(size, declared);
            out.push_str(&pad);
            out.push_str("SkMemoryRegion ");
            out.push_str(name);
            out.push_str("_storage = {0};\n");
            out.push_str(&pad);
            out.push_str("SkMemoryRegion *");
            out.push_str(name);
            out.push_str(" = &");
            out.push_str(name);
            out.push_str("_storage;\n");
            out.push_str(&pad);
            out.push_str("int64_t ");
            out.push_str(name);
            out.push_str("_capacity = ");
            out.push_str(&size_expr);
            out.push_str(";\n");
            if *kind == crate::ast_nodes::MemoryKind::Static {
                out.push_str(&pad);
                out.push_str("static unsigned char ");
                out.push_str(name);
                out.push_str("_buffer[");
                out.push_str(&size_expr);
                out.push_str("];\n");
            }
            out.push_str(&pad);
            out.push_str("if (");
            out.push_str(name);
            out.push_str("_capacity <= 0 || !");
            out.push_str(match kind {
                crate::ast_nodes::MemoryKind::Dynamic => "sk_mem_region_init(",
                crate::ast_nodes::MemoryKind::Child => "sk_mem_region_init_child(",
                crate::ast_nodes::MemoryKind::Static => "sk_mem_region_init_external(",
            });
            out.push_str(name);
            out.push_str(", ");
            if *kind == crate::ast_nodes::MemoryKind::Child {
                out.push_str("sk_mem_current(), ");
            } else if *kind == crate::ast_nodes::MemoryKind::Static {
                out.push_str(name);
                out.push_str("_buffer, ");
            }
            out.push_str("(size_t)");
            out.push_str(name);
            out.push_str("_capacity, ");
            match kind {
                crate::ast_nodes::MemoryKind::Dynamic => {
                    out.push_str(if *allow_grow { "true, " } else { "false, " });
                    out.push_str(if *allow_drop { "true" } else { "false" });
                }
                crate::ast_nodes::MemoryKind::Child => {
                    out.push_str(if *allow_drop { "true" } else { "false" });
                }
                crate::ast_nodes::MemoryKind::Static => {
                    out.push_str("false, false, ");
                    out.push_str(if *allow_drop { "true" } else { "false" });
                }
            }
            out.push_str(")) {\n");
            if let Some(on_error) = on_error {
                let mut inner = declared.clone();
                emit_block(
                    on_error,
                    out,
                    indent + 1,
                    &mut inner,
                    fn_ctx,
                    place_ctx,
                    state,
                );
            } else {
                out.push_str(&"    ".repeat(indent + 1));
                out.push_str("sk_mem_panic(\"Memory allocation failed\");\n");
            }
            out.push_str(&pad);
            out.push_str("}\n");
            declared.insert(name.clone(), "Memory@owned".to_string());
        }
        Statement::Assignment { target, value, .. } => {
            if let Some(ty) = declared
                .get(target)
                .and_then(|ty| owned_struct_type(ty, declared))
            {
                let rendered = if let Expression::StructConstruction { fields } = value.as_ref() {
                    emit_struct_literal(fields, Some(&ty), declared)
                } else {
                    emit_expr(value, declared)
                };
                let take = expression_returns_owned_struct(value, declared);
                out.push_str(&format!(
                    "{pad}if (sk_struct_{ty}_assign({}, {rendered}, {take}) != 0) {{\n",
                    emit_binding_address(target, declared)
                ));
                emit_list_allocation_failure(out, indent + 1, fn_ctx, place_ctx, declared, state);
                out.push_str(&format!("{pad}}}\n"));
                return;
            }
            if declared.get(target).is_some_and(|ty| is_text_type(ty)) {
                if matches!(value.as_ref(), Expression::VariableReference(source) if source == target)
                {
                    return;
                }
                let rendered = emit_expr(value, declared);
                let take = expression_returns_owned_text(value, declared)
                    || matches!(value.as_ref(), Expression::WaitTask { .. });
                emit_text_assignment(
                    target,
                    &rendered,
                    take,
                    matches!(value.as_ref(), Expression::LiteralString(_)),
                    out,
                    indent,
                    declared,
                    fn_ctx,
                    place_ctx,
                    state,
                );
                return;
            }
            if let Some(ty) = declared.get(target).cloned()
                && let Some(elem) = list_elem_from_decl(&ty)
            {
                if matches!(value.as_ref(), Expression::VariableReference(source) if source == target)
                {
                    return;
                }
                let suffix = list_meta_dynamic(elem).1;
                let receiver = emit_binding_address(target, declared);
                let expr = if let Expression::ListLiteral(items) = value.as_ref() {
                    let c_type = list_meta_dynamic(elem).0;
                    let protect = items
                        .iter()
                        .any(|item| expression_contains_call(item, |_| true));
                    let values = items
                        .iter()
                        .map(|item| emit_list_array_item(item, elem, declared, protect))
                        .collect::<Vec<_>>();
                    let array = if values.is_empty() {
                        "NULL".to_string()
                    } else {
                        format!("({c_type}[]){{{}}}", values.join(", "))
                    };
                    format!(
                        "sk_list_{suffix}_from_array_in({array}, {}, ({receiver})->owner_region)",
                        values.len()
                    )
                } else {
                    emit_expr(value, declared)
                };
                let take = matches!(value.as_ref(), Expression::ListLiteral(_))
                    || expression_returns_owned_list(value, declared);
                let name = format!("__sk_list_assignment_{}", state.next_id());
                out.push_str(&format!("{pad}SkadiList_{suffix} {name} = {expr};\n{pad}if (sk_list_{suffix}_assign({receiver}, {name}, {take}) != 0) {{\n"));
                emit_list_allocation_failure(out, indent + 1, fn_ctx, place_ctx, declared, state);
                out.push_str(&format!("{pad}}}\n"));
                return;
            }
            if let Expression::WaitTask {
                task_name,
                timeout: None,
            } = value.as_ref()
                && let Some((_, call_name)) = declared
                    .get(task_name)
                    .and_then(|task_type| task_type.split_once('@'))
            {
                out.push_str(&pad);
                out.push_str("sk_task_join(&");
                out.push_str(task_name);
                out.push_str(");\n");
                out.push_str(&pad);
                out.push_str(target);
                out.push_str(" = ((SkTaskContext_");
                out.push_str(call_name);
                out.push_str("*)");
                out.push_str(task_name);
                out.push_str(".context)->result;\n");
                out.push_str(&pad);
                out.push_str("sk_task_release_context(&");
                out.push_str(task_name);
                out.push_str(");\n");
                return;
            }
            let expr = if let Expression::StructConstruction { fields } = value.as_ref() {
                emit_struct_literal(fields, declared.get(target).map(String::as_str), declared)
            } else {
                emit_contextual_expr(value, declared.get(target).map(String::as_str), declared)
            };
            out.push_str(&pad);
            if declared
                .get(target)
                .map(|ty| ty.ends_with("@borrow"))
                .unwrap_or(false)
            {
                out.push_str("(*");
                out.push_str(target);
                out.push(')');
            } else {
                out.push_str(target);
            }
            out.push_str(" = ");
            out.push_str(&expr);
            out.push_str(";\n");
        }
        Statement::IndexAssignment {
            target,
            index,
            value,
            ..
        } => {
            let elem = declared
                .get(target)
                .and_then(|ty| list_elem_from_decl(ty))
                .expect("validated indexed assignment requires List");
            let (c_ty, suffix) = list_meta_dynamic(elem);
            let reuse_storage = expression_borrows_list_storage(value, target);
            let c_ty = if suffix == "text" {
                "const char*"
            } else {
                &c_ty
            };
            let receiver = if declared
                .get(target)
                .is_some_and(|ty| ty.ends_with("@borrow"))
            {
                target.clone()
            } else {
                format!("&{target}")
            };
            let value = if let Expression::StructConstruction { fields } = value.as_ref() {
                emit_struct_literal(fields, Some(elem), declared)
            } else {
                emit_contextual_expr(value, Some(elem), declared)
            };
            let mut index_temp = "__sk_index".to_string();
            let mut value_temp = "__sk_value".to_string();
            while declared.contains_key(&index_temp) || declared.contains_key(&value_temp) {
                let id = state.next_id();
                index_temp = format!("__sk_index_{id}");
                value_temp = format!("__sk_value_{id}");
            }
            // Separate statements guarantee index-before-value evaluation exactly once.
            out.push_str(&format!(
                "{pad}{{\n{pad}    int64_t {index_temp} = {};\n",
                emit_expr(index, declared)
            ));
            if expression_contains_call(index, |_| true) {
                emit_pending_region_failure(out, indent + 1, fn_ctx, place_ctx, declared, state);
            }
            out.push_str(&format!("{pad}    {c_ty} {value_temp} = {value};\n"));
            emit_pending_region_failure(out, indent + 1, fn_ctx, place_ctx, declared, state);
            if suffix == "text"
                || state
                    .list_text_fields
                    .get(&suffix)
                    .is_some_and(|fields| !fields.is_empty())
            {
                let setter = if reuse_storage { "set_known" } else { "set" };
                let proof = if reuse_storage { ", true" } else { "" };
                out.push_str(&format!("{pad}    if (sk_list_{suffix}_{setter}({receiver}, {index_temp}, {value_temp}{proof}) != 0) {{\n"));
                if let Some(place_ctx) = place_ctx {
                    out.push_str(&format!("{pad}        goto {};\n", place_ctx.fail_label));
                } else if let Some(fn_ctx) = fn_ctx {
                    if fn_ctx.is_danger {
                        emit_region_failure_return(out, indent + 2, fn_ctx, declared, state);
                    } else {
                        out.push_str(&format!("{pad}        if (!sk_mem_current()) sk_mem_panic(\"list text assignment allocation failed\");\n{pad}        sk_mem_current()->failed = true;\n"));
                        emit_region_failure_return(out, indent + 2, fn_ctx, declared, state);
                    }
                } else {
                    out.push_str(&format!(
                        "{pad}        sk_mem_panic(\"list text assignment allocation failed\");\n"
                    ));
                }
                out.push_str(&format!("{pad}    }}\n{pad}}}\n"));
            } else {
                out.push_str(&format!(
                    "{pad}    sk_list_{suffix}_set({receiver}, {index_temp}, {value_temp});\n{pad}}}\n"
                ));
            }
        }
        Statement::IncDec {
            target,
            is_increment,
            ..
        } => {
            out.push_str(&pad);
            let is_direct = declared
                .get(target)
                .map(|ty| ty.ends_with("@borrow"))
                .unwrap_or(false);
            let rendered_target = if is_direct {
                format!("(*{target})")
            } else {
                target.clone()
            };
            let target_expr = Expression::VariableReference(target.clone());
            if expr_kind(&target_expr, declared) == ExprKind::Int {
                let suffix = integer_arithmetic_suffix(&target_expr, declared);
                let operation = if *is_increment { "add" } else { "sub" };
                out.push_str(&format!(
                    "{rendered_target} = sk_num_{operation}_{suffix}({rendered_target}, 1);\n"
                ));
            } else if *is_increment {
                out.push_str(&format!("{rendered_target} += 1;\n"));
            } else {
                out.push_str(&format!("{rendered_target} -= 1;\n"));
            }
        }
        Statement::FieldAssignment {
            object,
            field,
            value,
            ..
        } => {
            if let Some(ty) = declared
                .get(object)
                .and_then(|ty| owned_struct_type(ty, declared))
            {
                let receiver = if object == "my" {
                    "my".to_string()
                } else {
                    emit_binding_address(object, declared)
                };
                let fields = declared[&format!("\0skadi:struct:{ty}")]
                    .split('|')
                    .collect::<Vec<_>>();
                if let Some(index) = fields.iter().position(|path| *path == field) {
                    let value = emit_expr(value, declared);
                    let take = expression_returns_owned_text(
                        match stmt {
                            Statement::FieldAssignment { value, .. } => value,
                            _ => unreachable!(),
                        },
                        declared,
                    );
                    let literal = matches!(stmt, Statement::FieldAssignment { value, .. } if matches!(value.as_ref(), Expression::LiteralString(_)));
                    out.push_str(&format!("{pad}if (sk_text_assign(&({receiver})->{field}, &({receiver})->__sk_owners[{index}], {value}, {take}, {literal}) != 0) {{\n"));
                    emit_list_allocation_failure(
                        out,
                        indent + 1,
                        fn_ctx,
                        place_ctx,
                        declared,
                        state,
                    );
                    out.push_str(&format!("{pad}}}\n"));
                    return;
                }
                if fields
                    .iter()
                    .any(|path| path.starts_with(&format!("{field}.")))
                {
                    let rendered = if let Expression::StructConstruction { fields } = value.as_ref()
                    {
                        let field_ty = contextual_field_type(&ty, field, declared);
                        emit_struct_literal(fields, field_ty, declared)
                    } else {
                        emit_expr(value, declared)
                    };
                    let take = expression_returns_owned_struct(value, declared);
                    out.push_str(&format!("{pad}if (sk_struct_{ty}_set_{field}({receiver}, {rendered}, {take}) != 0) {{\n"));
                    emit_list_allocation_failure(
                        out,
                        indent + 1,
                        fn_ctx,
                        place_ctx,
                        declared,
                        state,
                    );
                    out.push_str(&format!("{pad}}}\n"));
                    return;
                }
            }
            out.push_str(&pad);
            if object == "my" {
                out.push_str("my->");
            } else if declared
                .get(object)
                .map(|ty| ty.ends_with("@borrow"))
                .unwrap_or(false)
            {
                out.push_str(object);
                out.push_str("->");
            } else {
                out.push_str(object);
                out.push('.');
            }
            out.push_str(field);
            out.push_str(" = ");
            if let Expression::StructConstruction { fields } = value.as_ref() {
                let ty = declared
                    .get(object)
                    .and_then(|ty| contextual_field_type(ty, field, declared));
                out.push_str(&emit_struct_literal(fields, ty, declared));
            } else {
                let ty = declared
                    .get(object)
                    .and_then(|ty| contextual_field_type(ty, field, declared));
                out.push_str(&emit_contextual_expr(value, ty, declared));
            }
            out.push_str(";\n");
        }
        Statement::IfStatement {
            condition,
            then_block,
            else_block,
            ..
        } => {
            out.push_str(&pad);
            out.push_str("if (");
            let condition = emit_expr(condition, declared);
            if state.has_memory_runtime && statement_temporary_capacity(stmt, declared) != 0 {
                out.push_str(&format!("sk_temp_test({condition})"));
            } else {
                out.push_str(&condition);
            }
            out.push_str(") {\n");
            let mut then_decl = declared.clone();
            emit_block(
                then_block,
                out,
                indent + 1,
                &mut then_decl,
                fn_ctx,
                place_ctx,
                state,
            );
            out.push_str(&pad);
            out.push('}');
            if let Some(else_block) = else_block {
                out.push_str(" else {\n");
                let mut else_decl = declared.clone();
                emit_block(
                    else_block,
                    out,
                    indent + 1,
                    &mut else_decl,
                    fn_ctx,
                    place_ctx,
                    state,
                );
                out.push_str(&pad);
                out.push('}');
            }
            out.push('\n');
        }
        Statement::WhileLoop {
            condition, body, ..
        } => {
            out.push_str(&pad);
            out.push_str("while (");
            let condition = emit_expr(condition, declared);
            if state.has_memory_runtime && statement_temporary_capacity(stmt, declared) != 0 {
                out.push_str(&format!("sk_temp_test({condition})"));
            } else {
                out.push_str(&condition);
            }
            out.push_str(") {\n");
            let mut inner = declared.clone();
            emit_loop_block(body, out, indent + 1, &mut inner, fn_ctx, place_ctx, state);
            out.push_str(&pad);
            out.push_str("}\n");
        }
        Statement::LoopStatement { body, .. } => {
            out.push_str(&pad);
            out.push_str("while (1) {\n");
            let mut inner = declared.clone();
            emit_loop_block(body, out, indent + 1, &mut inner, fn_ctx, place_ctx, state);
            out.push_str(&pad);
            out.push_str("}\n");
        }
        Statement::BreakStatement { .. } => {
            emit_loop_exit_cleanup(out, &pad, state);
            out.push_str(&pad);
            out.push_str("break;\n");
        }
        Statement::ContinueStatement { .. } => {
            emit_loop_exit_cleanup(out, &pad, state);
            out.push_str(&pad);
            out.push_str("continue;\n");
        }
        Statement::PassStatement { .. } => {
            out.push_str(&pad);
            out.push_str(";\n");
        }
        Statement::ForLoop {
            initialization,
            condition,
            body,
            ..
        } => {
            if let (Some(init), Some(coll)) = (initialization, condition) {
                let var_name = match init.as_ref() {
                    Expression::VariableReference(v) => v.clone(),
                    _ => "item".to_string(),
                };
                let mut coll_expr = emit_expr(coll, declared);
                if expression_returns_owned_list(coll, declared) {
                    let ty = match coll.as_ref() {
                        Expression::Call { name, .. } => {
                            call_return_type(name, declared).unwrap_or("Text List")
                        }
                        _ => unreachable!(),
                    };
                    let temporary = format!("__sk_iter_collection_{}", state.next_id());
                    out.push_str(&format!(
                        "{pad}{} {temporary} = {coll_expr};\n",
                        map_skadi_type_to_c(Some(ty))
                    ));
                    coll_expr = temporary;
                }
                let item_decl_ty = match coll.as_ref() {
                    Expression::VariableReference(coll_name) => declared
                        .get(coll_name)
                        .and_then(|t| list_elem_from_decl(t))
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| "Int".to_string()),
                    expr if is_text_list_expr(expr, declared) => "Text".to_string(),
                    _ => "Int".to_string(),
                };
                let item_decl_ty = if let Expression::Call { name, .. } = coll.as_ref() {
                    call_return_type(name, declared)
                        .and_then(list_elem_from_decl)
                        .map(str::to_string)
                        .unwrap_or_else(|| {
                            if matches!(name.as_str(), "args" | "fs.list") {
                                "Text".to_string()
                            } else {
                                item_decl_ty
                            }
                        })
                } else {
                    item_decl_ty
                };
                let item_c_ty = map_skadi_type_to_c(Some(&item_decl_ty));
                out.push_str(&pad);
                out.push_str("for (size_t __i = 0; __i < ");
                out.push_str(&coll_expr);
                out.push_str(".len; ++__i) {\n");
                out.push_str(&"    ".repeat(indent + 1));
                out.push_str(if is_text_type(&item_decl_ty) {
                    "const char*"
                } else {
                    &item_c_ty
                });
                out.push(' ');
                out.push_str(&var_name);
                out.push_str(" = ");
                let owned_item = owned_struct_type(&item_decl_ty, declared);
                if let Some(ty) = &owned_item {
                    out.push_str(&format!(
                        "sk_struct_{ty}_copy({coll_expr}.data[__i], sk_mem_current())"
                    ));
                } else {
                    out.push_str(&coll_expr);
                    out.push_str(".data[__i]");
                }
                out.push_str(";\n");
                let mut inner = declared.clone();
                if is_text_type(&item_decl_ty) {
                    let slot = format!("__sk_text_iteration_{}", state.next_id());
                    let frame = format!("{slot}_reads");
                    out.push_str(&format!("{pad}    SkTempEntry {frame}_entries[1];\n{pad}    SkTempFrame {frame};\n{pad}    sk_temp_begin(&{frame}, {frame}_entries, 1);\n{pad}    sk_temp_read_text({var_name});\n"));
                    out.push_str(&format!(
                        "{pad}    SkTextOwner {slot} = sk_text_owner_sized({var_name}, false, sk_list_text_argument(&{coll_expr}, __i).length);\n"
                    ));
                    inner.insert(super::texts::owner_key(&var_name), format!("&{slot}"));
                    inner.insert(var_name, item_decl_ty);
                    state.loop_scope_depths.push(state.cleanup_scopes.len());
                    state.cleanup_scopes.push(CleanupScope {
                        actions: vec![
                            format!("sk_temp_end(&{frame});"),
                            format!("sk_text_drop(&{slot});"),
                        ],
                        ..Default::default()
                    });
                    emit_block(body, out, indent + 1, &mut inner, fn_ctx, place_ctx, state);
                    let scope = state.cleanup_scopes.pop().unwrap();
                    emit_scope_cleanup(out, &format!("{pad}    "), &scope, false);
                    state.loop_scope_depths.pop();
                } else if let Some(ty) = owned_item {
                    let slot = format!("__sk_struct_iteration_{}", state.next_id());
                    out.push_str(&format!("{pad}    {ty} *{slot} = &{var_name};\n"));
                    inner.insert(var_name, format!("{item_decl_ty}@owned"));
                    state.loop_scope_depths.push(state.cleanup_scopes.len());
                    state.cleanup_scopes.push(CleanupScope {
                        actions: vec![format!("sk_struct_{ty}_drop({slot});")],
                        ..Default::default()
                    });
                    emit_block(body, out, indent + 1, &mut inner, fn_ctx, place_ctx, state);
                    let scope = state.cleanup_scopes.pop().unwrap();
                    emit_scope_cleanup(out, &format!("{pad}    "), &scope, false);
                    state.loop_scope_depths.pop();
                } else {
                    inner.insert(var_name, item_decl_ty);
                    emit_loop_block(body, out, indent + 1, &mut inner, fn_ctx, place_ctx, state);
                }
                out.push_str(&pad);
                out.push_str("}\n");
            } else {
                out.push_str(&pad);
                out.push_str("/* TODO(v1): unsupported for-loop form; expected 'for item in collection' */\n");
            }
        }
        Statement::FunctionDef { .. } => {}
        Statement::LabelDecl { name, .. } => {
            out.push_str(&pad);
            out.push_str("/* label ");
            out.push_str(name);
            out.push_str(" */\n");
        }
        Statement::TagDecl { name, .. } => {
            out.push_str(&pad);
            out.push_str("/* tag ");
            out.push_str(name);
            out.push_str(" */\n");
        }
        Statement::StructDecl { name, .. } => {
            out.push_str(&pad);
            out.push_str("/* struct ");
            out.push_str(name);
            out.push_str(" lowered as typedef above */\n");
        }
        Statement::OnBlock { trigger, .. } => {
            if trigger != "interrupt" {
                out.push_str(&pad);
                out.push_str("/* unsupported on ");
                out.push_str(trigger);
                out.push_str(" */\n");
                return;
            }
            let Statement::OnBlock {
                target: Some(target),
                body,
                ..
            } = stmt
            else {
                return;
            };
            let index = state.interrupt_handler_index;
            state.interrupt_handler_index += 1;
            let mut channels = Vec::new();
            collect_interrupt_channels(body, &mut channels);
            out.push_str(&pad);
            out.push_str(&format!(
                "SkInterruptContext_{index} *sk_interrupt_context_{index} = (SkInterruptContext_{index}*)calloc(1, sizeof(SkInterruptContext_{index}));\n"
            ));
            out.push_str(&pad);
            out.push_str(&format!(
                "if (!sk_interrupt_context_{index}) sk_interrupt_panic(\"interrupt context allocation failed\");\n"
            ));
            for channel in channels {
                out.push_str(&pad);
                out.push_str(&format!(
                    "sk_interrupt_context_{index}->{channel} = {channel};\n"
                ));
            }
            out.push_str(&pad);
            out.push_str(&format!(
                "sk_interrupt_bind({target}, sk_interrupt_handler_{index}, sk_interrupt_context_{index});\n"
            ));
        }
        Statement::DangerAssignOnError {
            target,
            call_name,
            args,
            on_error,
            ..
        } => {
            if declared
                .get(target)
                .and_then(|ty| owned_struct_type(ty, declared))
                .is_some()
            {
                emit_fallible_struct_assignment(
                    target, call_name, args, on_error, out, indent, declared, fn_ctx, place_ctx,
                    state,
                );
                return;
            }
            if declared.get(target).is_some_and(|ty| is_text_type(ty)) {
                emit_fallible_text_assignment(
                    target, call_name, args, on_error, out, indent, declared, fn_ctx, place_ctx,
                    state,
                );
                return;
            }
            if let Some(ty) = declared.get(target)
                && let Some(elem) = list_elem_from_decl(ty)
                && call_return_type(call_name, declared)
                    .is_some_and(|ty| list_elem_from_decl(ty).is_some())
            {
                let suffix = list_meta_dynamic(elem).1;
                let temporary = format!("__sk_fallible_list_{}", state.next_id());
                out.push_str(&format!("{pad}SkadiList_{suffix} {temporary} = sk_list_{suffix}_new();\n{pad}if ({}) != 0 || sk_list_{suffix}_take_assign({}, &{temporary}) != 0) {{\n{pad}    sk_list_{suffix}_free(&{temporary});\n", emit_fallible_user_call_prefix(call_name, args, Some(&temporary), declared), emit_binding_address(target, declared)));
                let mut inner = declared.clone();
                emit_block(
                    on_error,
                    out,
                    indent + 1,
                    &mut inner,
                    fn_ctx,
                    place_ctx,
                    state,
                );
                out.push_str(&format!("{pad}}}\n"));
                return;
            }
            if let Some((file_name, "read_all")) = call_name.split_once('.')
                && declared
                    .get(file_name)
                    .is_some_and(|ty| normalize_type_token(ty) == "File")
            {
                out.push_str(&pad);
                out.push_str("if (sk_file_read_all(");
                out.push_str(&emit_binding_address(file_name, declared));
                out.push_str(", &");
                out.push_str(target);
                out.push_str(") != 0) {\n");
                let mut inner = declared.clone();
                emit_block(
                    on_error,
                    out,
                    indent + 1,
                    &mut inner,
                    fn_ctx,
                    place_ctx,
                    state,
                );
                out.push_str(&pad);
                out.push_str("}\n");
                return;
            }
            if call_name == "as_f32"
                && let [value] = args.as_slice()
            {
                let id = state.next_id();
                out.push_str(&pad);
                out.push_str("{\n");
                out.push_str(&pad);
                out.push_str(&format!(
                    "    double sk_convert_value_{id} = (double)({});\n",
                    emit_expr(value, declared)
                ));
                out.push_str(&pad);
                out.push_str(&format!(
                    "    if (sk_convert_value_{id} == sk_convert_value_{id} && sk_convert_value_{id} >= -3.4028234663852886e+38 && sk_convert_value_{id} <= 3.4028234663852886e+38) {{\n"
                ));
                out.push_str(&pad);
                out.push_str(&format!(
                    "        {target} = (float)sk_convert_value_{id};\n"
                ));
                out.push_str(&pad);
                out.push_str("    } else {\n");
                let mut inner = declared.clone();
                emit_block(
                    on_error,
                    out,
                    indent + 2,
                    &mut inner,
                    fn_ctx,
                    place_ctx,
                    state,
                );
                out.push_str(&pad);
                out.push_str("    }\n");
                out.push_str(&pad);
                out.push_str("}\n");
                return;
            }
            if let [value] = args.as_slice()
                && let Some((target_type, min, max, target_unsigned)) =
                    integer_conversion_codegen_spec(call_name)
            {
                let id = state.next_id();
                let source_float =
                    matches!(expr_kind(value, declared), ExprKind::Float | ExprKind::F64);
                let source_unsigned = fixed_integer_expr_suffix(value, declared)
                    .is_some_and(|suffix| suffix.starts_with('u'));
                let temp_type = if source_float {
                    "double"
                } else if source_unsigned {
                    "uint64_t"
                } else {
                    "int64_t"
                };
                let condition = if source_float {
                    float_to_integer_condition(call_name, target_type, id)
                } else {
                    match (source_unsigned, target_unsigned, min, max) {
                        (true, true, _, "UINT64_MAX") => "true".to_string(),
                        (true, _, _, max) => format!("sk_convert_value_{id} <= {max}"),
                        (false, true, _, "UINT64_MAX") => {
                            format!("sk_convert_value_{id} >= 0")
                        }
                        (false, true, _, max) => format!(
                            "sk_convert_value_{id} >= 0 && (uint64_t)sk_convert_value_{id} <= {max}"
                        ),
                        (false, false, "INT64_MIN", "INT64_MAX") => "true".to_string(),
                        (false, false, min, max) => {
                            format!(
                                "sk_convert_value_{id} >= {min} && sk_convert_value_{id} <= {max}"
                            )
                        }
                    }
                };
                out.push_str(&pad);
                out.push_str("{\n");
                out.push_str(&pad);
                out.push_str(&format!(
                    "    {temp_type} sk_convert_value_{id} = ({temp_type})({});\n",
                    emit_expr(value, declared)
                ));
                out.push_str(&pad);
                out.push_str(&format!("    if ({condition}) {{\n"));
                out.push_str(&pad);
                out.push_str(&format!(
                    "        {target} = ({target_type})sk_convert_value_{id};\n"
                ));
                out.push_str(&pad);
                out.push_str("    } else {\n");
                let mut inner = declared.clone();
                emit_block(
                    on_error,
                    out,
                    indent + 2,
                    &mut inner,
                    fn_ctx,
                    place_ctx,
                    state,
                );
                out.push_str(&pad);
                out.push_str("    }\n");
                out.push_str(&pad);
                out.push_str("}\n");
                return;
            }
            if call_name == "__task_wait_for"
                && let [Expression::VariableReference(task_name), timeout] = args.as_slice()
                && let Some((_, entry_name)) = declared
                    .get(task_name)
                    .and_then(|task_type| task_type.split_once('@'))
            {
                let id = state.next_id();
                out.push_str(&pad);
                out.push_str(&format!(
                    "bool sk_task_wait_ok_{id} = sk_task_join_for(&{task_name}, {});\n",
                    emit_expr(timeout, declared)
                ));
                out.push_str(&pad);
                out.push_str(&format!("if (sk_task_wait_ok_{id}) {{\n"));
                out.push_str(&pad);
                out.push_str("    ");
                out.push_str(target);
                out.push_str(" = ((SkTaskContext_");
                out.push_str(entry_name);
                out.push_str("*)");
                out.push_str(task_name);
                out.push_str(".context)->result;\n");
                out.push_str(&pad);
                out.push_str("    sk_task_release_context(&");
                out.push_str(task_name);
                out.push_str(");\n");
                out.push_str(&pad);
                out.push_str("} else {\n");
                out.push_str(&pad);
                out.push_str(&format!(
                    "    bool sk_previous_timed_out_{id} = sk_operation_timed_out_state;\n"
                ));
                out.push_str(&pad);
                out.push_str("    sk_operation_timed_out_state = true;\n");
                let mut inner = declared.clone();
                emit_block(
                    on_error,
                    out,
                    indent + 1,
                    &mut inner,
                    fn_ctx,
                    place_ctx,
                    state,
                );
                out.push_str(&pad);
                out.push_str(&format!(
                    "    sk_operation_timed_out_state = sk_previous_timed_out_{id};\n"
                ));
                out.push_str(&pad);
                out.push_str("}\n");
                return;
            }
            if let Some((channel, "receive_for")) = call_name.split_once('.')
                && let Some(element) = declared
                    .get(channel)
                    .and_then(|declared_type| channel_elem_from_decl(declared_type))
                && args.len() == 1
            {
                let id = state.next_id();
                out.push_str(&pad);
                out.push_str(&format!("SkChannelStatus sk_channel_status_{id} = (SkChannelStatus)sk_channel_receive_for_{}({}, &{}, {});\n", channel_type_suffix(element), channel, target, emit_expr(&args[0], declared)));
                out.push_str(&pad);
                out.push_str(&format!(
                    "if (sk_channel_status_{id} != SK_CHANNEL_OK) {{\n"
                ));
                out.push_str(&pad);
                out.push_str(&format!(
                    "    bool sk_previous_timed_out_{id} = sk_operation_timed_out_state;\n"
                ));
                out.push_str(&pad);
                out.push_str(&format!(
                    "    sk_operation_timed_out_state = sk_channel_status_{id} == SK_CHANNEL_TIMED_OUT;\n"
                ));
                let mut inner = declared.clone();
                emit_block(
                    on_error,
                    out,
                    indent + 1,
                    &mut inner,
                    fn_ctx,
                    place_ctx,
                    state,
                );
                out.push_str(&pad);
                out.push_str(&format!(
                    "    sk_operation_timed_out_state = sk_previous_timed_out_{id};\n"
                ));
                out.push_str(&pad);
                out.push_str("}\n");
                return;
            }
            if let Some((channel, "receive")) = call_name.split_once('.')
                && let Some(element) = declared
                    .get(channel)
                    .and_then(|declared_type| channel_elem_from_decl(declared_type))
            {
                out.push_str(&pad);
                out.push_str("if (!sk_channel_try_receive_");
                out.push_str(&channel_type_suffix(element));
                out.push('(');
                out.push_str(channel);
                out.push_str(", &");
                out.push_str(target);
                out.push_str(")) {\n");
                let mut inner = declared.clone();
                emit_block(
                    on_error,
                    out,
                    indent + 1,
                    &mut inner,
                    fn_ctx,
                    place_ctx,
                    state,
                );
                out.push_str(&pad);
                out.push_str("}\n");
                return;
            }
            out.push_str(&pad);
            out.push_str("/* Skadi danger call */\n");
            out.push_str(&pad);
            out.push_str("if (");
            out.push_str(&emit_fallible_user_call_prefix(
                call_name,
                args,
                Some(target),
                declared,
            ));
            out.push_str(") != 0) {\n");
            let mut inner = declared.clone();
            emit_block(
                on_error,
                out,
                indent + 1,
                &mut inner,
                fn_ctx,
                place_ctx,
                state,
            );
            out.push_str(&pad);
            out.push_str("}\n");
        }
        Statement::DangerCallOnError {
            call_name,
            args,
            on_error,
            ..
        } => {
            if let Some((file_name, method @ ("write" | "close"))) = call_name.split_once('.')
                && declared
                    .get(file_name)
                    .is_some_and(|ty| normalize_type_token(ty) == "File")
            {
                out.push_str(&pad);
                out.push_str("if (");
                out.push_str(if method == "write" {
                    "sk_file_write"
                } else {
                    "sk_file_close"
                });
                out.push('(');
                out.push_str(&emit_binding_address(file_name, declared));
                for arg in args {
                    out.push_str(", ");
                    out.push_str(&emit_expr(arg, declared));
                }
                out.push_str(") != 0) {\n");
                let mut inner = declared.clone();
                emit_block(
                    on_error,
                    out,
                    indent + 1,
                    &mut inner,
                    fn_ctx,
                    place_ctx,
                    state,
                );
                out.push_str(&pad);
                out.push_str("}\n");
                return;
            }
            if call_name == "__task_wait_for"
                && let [Expression::VariableReference(task_name), timeout] = args.as_slice()
                && declared
                    .get(task_name)
                    .and_then(|task_type| task_type.split_once('@'))
                    .is_some()
            {
                let id = state.next_id();
                out.push_str(&pad);
                out.push_str(&format!(
                    "bool sk_task_wait_ok_{id} = sk_task_join_for(&{task_name}, {});\n",
                    emit_expr(timeout, declared)
                ));
                out.push_str(&pad);
                out.push_str(&format!("if (sk_task_wait_ok_{id}) {{\n"));
                out.push_str(&pad);
                let entry = declared[task_name].split_once('@').unwrap().1;
                out.push_str(&format!("    sk_task_result_drop_{entry}((SkTaskContext_{entry}*){task_name}.context);\n{pad}"));
                out.push_str("    sk_task_release_context(&");
                out.push_str(task_name);
                out.push_str(");\n");
                out.push_str(&pad);
                out.push_str("} else {\n");
                out.push_str(&pad);
                out.push_str(&format!(
                    "    bool sk_previous_timed_out_{id} = sk_operation_timed_out_state;\n"
                ));
                out.push_str(&pad);
                out.push_str("    sk_operation_timed_out_state = true;\n");
                let mut inner = declared.clone();
                emit_block(
                    on_error,
                    out,
                    indent + 1,
                    &mut inner,
                    fn_ctx,
                    place_ctx,
                    state,
                );
                out.push_str(&pad);
                out.push_str(&format!(
                    "    sk_operation_timed_out_state = sk_previous_timed_out_{id};\n"
                ));
                out.push_str(&pad);
                out.push_str("}\n");
                return;
            }
            if let Some((channel, "send_for")) = call_name.split_once('.')
                && let Some(element) = declared
                    .get(channel)
                    .and_then(|declared_type| channel_elem_from_decl(declared_type))
                && args.len() == 2
            {
                let id = state.next_id();
                out.push_str(&pad);
                out.push_str(&format!("SkChannelStatus sk_channel_status_{id} = (SkChannelStatus)sk_channel_send_for_{}({}, {}, {});\n", channel_type_suffix(element), channel, emit_contextual_expr(&args[0], Some(element), declared), emit_expr(&args[1], declared)));
                out.push_str(&pad);
                out.push_str(&format!(
                    "if (sk_channel_status_{id} != SK_CHANNEL_OK) {{\n"
                ));
                out.push_str(&pad);
                out.push_str(&format!(
                    "    bool sk_previous_timed_out_{id} = sk_operation_timed_out_state;\n"
                ));
                out.push_str(&pad);
                out.push_str(&format!(
                    "    sk_operation_timed_out_state = sk_channel_status_{id} == SK_CHANNEL_TIMED_OUT;\n"
                ));
                let mut inner = declared.clone();
                emit_block(
                    on_error,
                    out,
                    indent + 1,
                    &mut inner,
                    fn_ctx,
                    place_ctx,
                    state,
                );
                out.push_str(&pad);
                out.push_str(&format!(
                    "    sk_operation_timed_out_state = sk_previous_timed_out_{id};\n"
                ));
                out.push_str(&pad);
                out.push_str("}\n");
                return;
            }
            if let Some((window, method @ ("present" | "close"))) = call_name.split_once('.')
                && let Some(window_type) = declared.get(window)
                && normalize_type_token(window_type.strip_suffix("@borrow").unwrap_or(window_type))
                    == "Window"
            {
                let receiver = if window_type.ends_with("@borrow") {
                    window.to_string()
                } else {
                    format!("&{window}")
                };
                out.push_str(&pad);
                out.push_str("if (");
                out.push_str(if method == "present" {
                    "sk_window_present"
                } else {
                    "sk_window_close"
                });
                out.push('(');
                out.push_str(&receiver);
                for arg in args {
                    out.push_str(", ");
                    out.push_str(&emit_expr(arg, declared));
                }
                out.push_str(") != 0) {\n");
                let mut inner = declared.clone();
                emit_block(
                    on_error,
                    out,
                    indent + 1,
                    &mut inner,
                    fn_ctx,
                    place_ctx,
                    state,
                );
                out.push_str(&pad);
                out.push_str("}\n");
                return;
            }
            if let Some((channel, "close")) = call_name.split_once('.')
                && declared
                    .get(channel)
                    .and_then(|declared_type| channel_elem_from_decl(declared_type))
                    .is_some()
                && args.is_empty()
            {
                out.push_str(&pad);
                out.push_str("if (!sk_channel_close(");
                out.push_str(channel);
                out.push_str(")) {\n");
                let mut inner = declared.clone();
                emit_block(
                    on_error,
                    out,
                    indent + 1,
                    &mut inner,
                    fn_ctx,
                    place_ctx,
                    state,
                );
                out.push_str(&pad);
                out.push_str("}\n");
                return;
            }
            if let Some((channel, "send")) = call_name.split_once('.')
                && let Some(element) = declared
                    .get(channel)
                    .and_then(|declared_type| channel_elem_from_decl(declared_type))
                && args.len() == 1
            {
                out.push_str(&pad);
                out.push_str("if (sk_channel_send_");
                out.push_str(&channel_type_suffix(element));
                out.push('(');
                out.push_str(channel);
                out.push_str(", ");
                out.push_str(&emit_contextual_expr(&args[0], Some(element), declared));
                out.push_str(") != 0) {\n");
                let mut inner = declared.clone();
                emit_block(
                    on_error,
                    out,
                    indent + 1,
                    &mut inner,
                    fn_ctx,
                    place_ctx,
                    state,
                );
                out.push_str(&pad);
                out.push_str("}\n");
                return;
            }
            out.push_str(&pad);
            out.push_str("/* Skadi danger call */\n");
            out.push_str(&pad);
            out.push_str("if (");
            out.push_str(&emit_fallible_user_call_prefix(
                call_name, args, None, declared,
            ));
            out.push_str(") != 0) {\n");
            let mut inner = declared.clone();
            emit_block(
                on_error,
                out,
                indent + 1,
                &mut inner,
                fn_ctx,
                place_ctx,
                state,
            );
            out.push_str(&pad);
            out.push_str("}\n");
        }
        Statement::ListPush {
            list_name, value, ..
        } => {
            let elem_type = declared
                .get(list_name)
                .and_then(|t| list_elem_from_decl(t))
                .map(str::to_string);
            let suffix = declared
                .get(list_name)
                .and_then(|t| list_elem_from_decl(t))
                .map(|elem| list_meta_dynamic(elem).1)
                .unwrap_or_else(|| "i64".to_string());
            let reuse_storage = expression_borrows_list_storage(value, list_name)
                && (suffix == "text"
                    || state
                        .list_text_fields
                        .get(&suffix)
                        .is_some_and(|fields| !fields.is_empty()));
            out.push_str(&pad);
            out.push_str("if (sk_list_");
            out.push_str(&suffix);
            out.push_str(if reuse_storage {
                "_push_known("
            } else {
                "_push("
            });
            out.push_str(&emit_binding_address(list_name, declared));
            out.push_str(", ");
            if let (Some(elem), Expression::StructConstruction { fields }) =
                (elem_type.as_deref(), value.as_ref())
            {
                out.push_str(&emit_struct_literal(fields, Some(elem), declared));
            } else {
                out.push_str(&emit_contextual_expr(value, elem_type.as_deref(), declared));
            }
            if reuse_storage {
                out.push_str(", true");
            }
            out.push_str(") != 0) {\n");
            out.push_str(&"    ".repeat(indent + 1));
            if let Some(place_ctx) = place_ctx {
                out.push_str("goto ");
                out.push_str(&place_ctx.fail_label);
                out.push_str(";\n");
            } else {
                emit_list_allocation_failure(out, indent + 1, fn_ctx, place_ctx, declared, state);
            }
            out.push_str(&pad);
            out.push_str("}\n");
        }
        Statement::ListPopOnError {
            target,
            list_name,
            on_error,
            ..
        } => {
            if let Some(ty) = declared
                .get(target)
                .and_then(|ty| owned_struct_type(ty, declared))
            {
                let id = state.next_id();
                let source = emit_binding_address(list_name, declared);
                let destination = emit_binding_address(target, declared);
                out.push_str(&format!("{pad}{ty} __sk_pop_copy_{id} = {{0}};\n{pad}if (({source})->len == 0 || !sk_struct_{ty}_try_copy(({source})->data[({source})->len - 1], ({destination})->__sk_region, &__sk_pop_copy_{id})) {{\n"));
                let mut inner = declared.clone();
                emit_block(
                    on_error,
                    out,
                    indent + 1,
                    &mut inner,
                    fn_ctx,
                    place_ctx,
                    state,
                );
                out.push_str(&format!("{pad}}} else {{\n{pad}    sk_struct_{ty}_assign({destination}, __sk_pop_copy_{id}, true);\n{pad}    sk_list_{ty}_discard_last({source});\n{pad}}}\n"));
                return;
            }
            if declared.get(target).is_some_and(|ty| is_text_type(ty)) {
                emit_fallible_text_assignment(
                    target,
                    &format!("{list_name}.pop"),
                    &[],
                    on_error,
                    out,
                    indent,
                    declared,
                    fn_ctx,
                    place_ctx,
                    state,
                );
                return;
            }
            let suffix = declared
                .get(list_name)
                .and_then(|t| list_elem_from_decl(t))
                .map(|elem| list_meta_dynamic(elem).1)
                .unwrap_or_else(|| "i64".to_string());
            out.push_str(&pad);
            out.push_str("if (sk_list_");
            out.push_str(&suffix);
            out.push_str("_pop(");
            out.push_str(&emit_binding_address(list_name, declared));
            out.push_str(", ");
            out.push_str(&emit_binding_address(target, declared));
            out.push_str(") != 0) {\n");
            let mut inner = declared.clone();
            emit_block(
                on_error,
                out,
                indent + 1,
                &mut inner,
                fn_ctx,
                place_ctx,
                state,
            );
            out.push_str(&pad);
            out.push_str("}\n");
        }
        Statement::PlaceIn {
            memory_name,
            body,
            on_error,
            ..
        } => {
            let id = state.next_id();
            let previous_region = format!("__sk_prev_region_{id}");
            let fail_label = format!("__sk_place_fail_{id}");
            let end_label = format!("__sk_place_end_{id}");
            out.push_str(&format!("{pad}{{\n"));
            let pad = "    ".repeat(indent + 1);
            out.push_str(&pad);
            out.push_str("SkMemoryRegion *");
            out.push_str(&previous_region);
            out.push_str(" = sk_mem_set_active(");
            out.push_str(memory_name);
            out.push_str(");\n");
            out.push_str(&pad);
            out.push_str("sk_mem_clear_failure(");
            out.push_str(memory_name);
            out.push_str(");\n");
            let inner_place = PlaceContext {
                memory_name: memory_name.clone(),
                restore_region_var: previous_region.clone(),
                fail_label: fail_label.clone(),
            };
            let mut inner = declared.clone();
            out.push_str(&format!("{pad}{{\n"));
            emit_block(
                body,
                out,
                indent + 2,
                &mut inner,
                fn_ctx,
                Some(&inner_place),
                state,
            );
            out.push_str(&format!("{pad}}}\n"));
            out.push_str(&pad);
            out.push_str("sk_mem_set_active(");
            out.push_str(&previous_region);
            out.push_str(");\n");
            out.push_str(&pad);
            out.push_str("goto ");
            out.push_str(&end_label);
            out.push_str(";\n");
            out.push_str(&pad);
            out.push_str(&fail_label);
            out.push_str(":\n");
            out.push_str(&pad);
            out.push_str("sk_mem_clear_failure(");
            out.push_str(memory_name);
            out.push_str(");\n");
            out.push_str(&pad);
            out.push_str("sk_mem_set_active(");
            out.push_str(&previous_region);
            out.push_str(");\n");
            if let Some(on_error) = on_error {
                let mut on_error_declared = declared.clone();
                out.push_str(&format!("{pad}{{\n"));
                emit_block(
                    on_error,
                    out,
                    indent + 2,
                    &mut on_error_declared,
                    fn_ctx,
                    place_ctx,
                    state,
                );
                out.push_str(&format!("{pad}}}\n"));
            } else {
                out.push_str(&pad);
                out.push_str("sk_mem_panic(\"memory overflow in place in block\");\n");
            }
            out.push_str(&pad);
            out.push_str(&end_label);
            out.push_str(":;\n");
            out.push_str(&format!("{}}}\n", "    ".repeat(indent)));
        }
        Statement::MemoryClear { memory_name, .. } => {
            out.push_str(&pad);
            out.push_str("sk_mem_region_clear(");
            out.push_str(memory_name);
            out.push_str(");\n");
        }
        Statement::StopTask { task_name, .. } => {
            out.push_str(&pad);
            out.push_str("sk_task_request_stop(&");
            out.push_str(task_name);
            out.push_str(");\n");
        }
        Statement::ReturnStatement { value, .. } => {
            let list_literal_value = match (
                fn_ctx.and_then(|ctx| ctx.return_type.as_deref()),
                value.as_deref(),
            ) {
                (Some(ty), Some(expr @ Expression::ListLiteral(_)))
                    if list_elem_from_decl(ty).is_some() =>
                {
                    Some(Box::new(Expression::VariableReference(emit_list_value(
                        expr, ty, out, indent, declared, fn_ctx, place_ctx, state,
                    ))))
                }
                _ => None,
            };
            let value = if list_literal_value.is_some() {
                &list_literal_value
            } else {
                value
            };
            let check_return_failure = state.has_memory_runtime
                && fn_ctx.is_some()
                && value.as_deref().is_some_and(|expr| {
                    expression_contains_call(expr, |_| true)
                        || fn_ctx
                            .and_then(|ctx| ctx.return_type.as_deref())
                            .is_some_and(|ty| matches!(ty, "Text" | "Path"))
                });
            if let Some(ctx) = fn_ctx
                && ctx.is_danger
            {
                match (ctx.return_type.is_some(), value) {
                    (true, Some(expr)) => {
                        let return_expr =
                            emit_return_expr(expr, ctx.return_type.as_deref(), declared);
                        let return_expr = if check_return_failure {
                            let name = format!("__sk_return_{}", state.next_id());
                            out.push_str(&format!(
                                "{pad}{} {name} = {return_expr};\n",
                                map_skadi_type_to_c(ctx.return_type.as_deref())
                            ));
                            emit_return_failure_check(out, indent, ctx, place_ctx, declared, state);
                            name
                        } else {
                            return_expr
                        };
                        out.push_str(&pad);
                        out.push_str("*out = ");
                        out.push_str(&return_expr);
                        out.push_str(";\n");
                        emit_returned_value_transfer(out, &pad, value.as_deref(), declared);
                        emit_return_cleanup(out, indent, state, fn_ctx);
                        if state.debug_probes {
                            out.push_str(&pad);
                            out.push_str("sk_debug_leave();\n");
                        }
                        out.push_str(&pad);
                        out.push_str("return 0;\n");
                        return;
                    }
                    (true, None) => {
                        emit_return_cleanup(out, indent, state, fn_ctx);
                        if state.debug_probes {
                            out.push_str(&pad);
                            out.push_str("sk_debug_leave();\n");
                        }
                        out.push_str(&pad);
                        out.push_str("return 1;\n");
                        return;
                    }
                    (false, Some(expr)) => {
                        let has_owned_channel = declared.values().any(|ty| ty.ends_with("@owned"));
                        let needs_return_temp =
                            has_owned_channel || state.debug_probes || check_return_failure;
                        out.push_str(&pad);
                        if needs_return_temp {
                            out.push_str("int sk_channel_return_value_");
                        } else {
                            out.push_str("return ");
                        }
                        let return_id = needs_return_temp.then(|| state.next_id());
                        if let Some(return_id) = return_id {
                            out.push_str(&return_id.to_string());
                            out.push_str(" = ");
                        }
                        out.push_str(&emit_return_expr(
                            expr,
                            ctx.return_type.as_deref(),
                            declared,
                        ));
                        out.push_str(";\n");
                        if check_return_failure {
                            emit_return_failure_check(out, indent, ctx, place_ctx, declared, state);
                        }
                        emit_return_cleanup(out, indent, state, fn_ctx);
                        if state.debug_probes {
                            out.push_str(&pad);
                            out.push_str("sk_debug_leave();\n");
                        }
                        if let Some(return_id) = return_id {
                            out.push_str(&pad);
                            out.push_str("return sk_channel_return_value_");
                            out.push_str(&return_id.to_string());
                            out.push_str(";\n");
                        }
                        return;
                    }
                    (false, None) => {
                        emit_return_cleanup(out, indent, state, fn_ctx);
                        if state.debug_probes {
                            out.push_str(&pad);
                            out.push_str("sk_debug_leave();\n");
                        }
                        out.push_str(&pad);
                        out.push_str("return 1;\n");
                        return;
                    }
                }
            }
            let has_owned_channel = declared.values().any(|ty| ty.ends_with("@owned"));
            let return_temp = value
                .as_ref()
                .filter(|_| has_owned_channel || state.debug_probes || check_return_failure)
                .map(|expr| {
                    let return_id = state.next_id();
                    out.push_str(&pad);
                    out.push_str(&map_skadi_type_to_c(
                        fn_ctx.and_then(|ctx| ctx.return_type.as_deref()),
                    ));
                    out.push_str(" sk_channel_return_value_");
                    out.push_str(&return_id.to_string());
                    out.push_str(" = ");
                    out.push_str(&emit_return_expr(
                        expr,
                        fn_ctx.and_then(|ctx| ctx.return_type.as_deref()),
                        declared,
                    ));
                    out.push_str(";\n");
                    return_id
                });
            if check_return_failure {
                emit_return_failure_check(out, indent, fn_ctx.unwrap(), place_ctx, declared, state);
            }
            emit_returned_value_transfer(out, &pad, value.as_deref(), declared);
            emit_return_cleanup(out, indent, state, fn_ctx);
            if state.debug_probes {
                out.push_str(&pad);
                out.push_str("sk_debug_leave();\n");
            }
            out.push_str(&pad);
            out.push_str("return");
            if let Some(return_id) = return_temp {
                out.push(' ');
                out.push_str("sk_channel_return_value_");
                out.push_str(&return_id.to_string());
            } else if let Some(expr) = value {
                out.push(' ');
                out.push_str(&emit_return_expr(
                    expr,
                    fn_ctx.and_then(|ctx| ctx.return_type.as_deref()),
                    declared,
                ));
            } else if fn_ctx.is_some() || state.target == CTarget::Desktop {
                out.push_str(" 0");
            }
            out.push_str(";\n");
        }
        Statement::ExpressionStatement { expr, .. } => {
            out.push_str(&pad);
            if let Expression::WaitTask {
                task_name,
                timeout: None,
            } = expr.as_ref()
            {
                out.push_str("sk_task_join(&");
                out.push_str(task_name);
                out.push_str(");\n");
                if let Some((_, call_name)) =
                    declared.get(task_name).and_then(|ty| ty.split_once('@'))
                {
                    out.push_str(&format!("{pad}sk_task_result_drop_{call_name}((SkTaskContext_{call_name}*){task_name}.context);\n"));
                }
                out.push_str(&pad);
                out.push_str("sk_task_release_context(&");
                out.push_str(task_name);
                out.push_str(");\n");
            } else {
                out.push_str("(void)(");
                out.push_str(&emit_expr(expr, declared));
                out.push_str(");\n");
            }
        }
        Statement::ReturnError { code, .. } => {
            if let Some(place_ctx) = place_ctx {
                out.push_str(&pad);
                out.push_str("sk_mem_set_active(");
                out.push_str(&place_ctx.restore_region_var);
                out.push_str(");\n");
            }
            emit_return_cleanup(out, indent, state, fn_ctx);
            if state.debug_probes {
                out.push_str(&pad);
                out.push_str("sk_debug_leave();\n");
            }
            let variant = code.rsplit('.').next().unwrap_or(code.as_str());
            out.push_str(&pad);
            out.push_str("return ErrorCode_");
            out.push_str(variant);
            out.push_str(";\n");
        }
        Statement::WhenBlock {
            when_expression,
            cases,
            else_block,
            ..
        } => {
            if cases.is_empty() {
                if let Some(else_block) = else_block {
                    emit_block(else_block, out, indent, declared, fn_ctx, place_ctx, state);
                }
                return;
            }
            let when_expr = emit_expr(when_expression, declared);
            let when_nominal_type = infer_scalar_declaration_type(when_expression, declared, state)
                .filter(|name| state.nominal_types.contains(name));
            let when_tmp = format!("__when_tmp_{}", state.next_id());
            let when_is_symbol = expr_kind(when_expression, declared) == ExprKind::Symbol;
            let when_is_text = !when_is_symbol
                && (is_text_expr(when_expression, declared)
                    || cases.iter().any(|(case_exprs, _)| {
                        case_exprs.iter().any(|e| is_text_expr(e, declared))
                    }));
            out.push_str(&pad);
            if when_is_text {
                out.push_str("const char* ");
            } else if when_is_symbol {
                out.push_str("uint32_t ");
            } else if expr_kind(when_expression, declared) == ExprKind::F64 {
                out.push_str("double ");
            } else if expr_kind(when_expression, declared) == ExprKind::Float {
                out.push_str("float ");
            } else if let Some(suffix) = fixed_integer_expr_suffix(when_expression, declared) {
                out.push_str(&map_skadi_type_to_c(Some(suffix)));
                out.push(' ');
            } else {
                out.push_str("int64_t ");
            }
            out.push_str(&when_tmp);
            out.push_str(" = ");
            out.push_str(&when_expr);
            out.push_str(";\n");
            for (idx, (case_exprs, case_block)) in cases.iter().enumerate() {
                out.push_str(&pad);
                if idx == 0 {
                    out.push_str("if (");
                } else {
                    out.push_str("else if (");
                }
                if case_exprs.is_empty() {
                    out.push('0');
                } else {
                    for (j, expr) in case_exprs.iter().enumerate() {
                        if j > 0 {
                            out.push_str(" || ");
                        }
                        if when_is_text {
                            out.push_str("(strcmp(");
                            out.push_str(&when_tmp);
                            out.push_str(", ");
                            out.push_str(&emit_when_case_expr(
                                expr,
                                when_nominal_type.as_deref(),
                                declared,
                            ));
                            out.push_str(") == 0)");
                        } else {
                            out.push('(');
                            out.push_str(&when_tmp);
                            out.push_str(" == ");
                            if when_is_symbol {
                                out.push_str(&emit_contextual_expr(expr, Some("Symbol"), declared));
                            } else {
                                out.push_str(&emit_when_case_expr(
                                    expr,
                                    when_nominal_type.as_deref(),
                                    declared,
                                ));
                            }
                            out.push(')');
                        }
                    }
                }
                out.push_str(") {\n");
                let mut inner = declared.clone();
                emit_block(
                    case_block,
                    out,
                    indent + 1,
                    &mut inner,
                    fn_ctx,
                    place_ctx,
                    state,
                );
                out.push_str(&pad);
                out.push_str("}\n");
            }
            if let Some(else_block) = else_block {
                out.push_str(&pad);
                out.push_str("else {\n");
                let mut inner = declared.clone();
                emit_block(
                    else_block,
                    out,
                    indent + 1,
                    &mut inner,
                    fn_ctx,
                    place_ctx,
                    state,
                );
                out.push_str(&pad);
                out.push_str("}\n");
            }
        }
        Statement::VarDecl {
            name,
            value,
            is_constant,
            declared_type,
            on_error,
            ..
        } => {
            let effective_type = declared_type
                .clone()
                .or_else(|| infer_scalar_declaration_type(value, declared, state));
            if let Some(on_error) = on_error {
                let declared_type = declared_type
                    .as_deref()
                    .expect("semantic analysis requires an explicit fallible declaration type");
                let Expression::Call {
                    name: call_name,
                    args,
                } = value.as_ref()
                else {
                    unreachable!("semantic analysis requires a danger call initializer");
                };
                if call_name == "as_f32" || integer_conversion_codegen_spec(call_name).is_some() {
                    let temporary = format!("__sk_conversion_result_{}", state.next_id());
                    out.push_str(&format!(
                        "{pad}{} {temporary} = 0;\n",
                        map_skadi_type_to_c(Some(declared_type))
                    ));
                    let mut inner = declared.clone();
                    inner.insert(temporary.clone(), declared_type.to_string());
                    let conversion = Statement::DangerAssignOnError {
                        target: temporary.clone(),
                        call_name: call_name.clone(),
                        args: args.clone(),
                        on_error: on_error.clone(),
                        loc: stmt.location().clone(),
                    };
                    emit_statement_body(
                        &conversion,
                        out,
                        indent,
                        &mut inner,
                        fn_ctx,
                        place_ctx,
                        state,
                    );
                    out.push_str(&format!(
                        "{pad}{} {name} = {temporary};\n",
                        map_skadi_type_to_c(Some(declared_type))
                    ));
                    declared.insert(name.clone(), declared_type.to_string());
                    return;
                }
                out.push_str(&pad);
                out.push_str(&map_skadi_type_to_c(Some(declared_type)));
                out.push(' ');
                out.push_str(name);
                out.push_str(";\n");
                out.push_str(&pad);
                out.push_str("/* Skadi fallible declaration */\n");
                out.push_str(&pad);
                out.push_str("if (");
                if call_name == "fs.open" {
                    out.push_str("sk_file_open(");
                    out.push_str(&emit_text_operand(
                        &args[0],
                        declared,
                        expression_contains_call(&args[1], |_| true),
                    ));
                    out.push_str(", ");
                    out.push_str(&emit_expr(&args[1], declared));
                    out.push_str(", &");
                    out.push_str(name);
                } else if let Some((file_name, "read_all")) = call_name.split_once('.')
                    && declared
                        .get(file_name)
                        .is_some_and(|ty| normalize_type_token(ty) == "File")
                {
                    out.push_str("sk_file_read_all(");
                    out.push_str(&emit_binding_address(file_name, declared));
                    out.push_str(", &");
                    out.push_str(name);
                } else {
                    out.push_str(&emit_fallible_user_call_prefix(
                        call_name,
                        args,
                        Some(name),
                        declared,
                    ));
                }
                out.push_str(") != 0) {\n");
                let mut handler_declared = declared.clone();
                emit_block(
                    on_error,
                    out,
                    indent + 1,
                    &mut handler_declared,
                    fn_ctx,
                    place_ctx,
                    state,
                );
                out.push_str(&pad);
                out.push_str("}\n");

                let mut tracked_type = declared_type.to_string();
                if owned_struct_type(&tracked_type, declared).is_some() {
                    tracked_type.push_str("@owned");
                    declared.insert(name.clone(), tracked_type);
                    return;
                }
                if matches!(
                    normalize_type_token(&tracked_type).as_str(),
                    "Canvas" | "Window" | "File" | "Interrupt"
                ) || channel_elem_from_decl(&tracked_type).is_some()
                    || list_elem_from_decl(&tracked_type).is_some()
                    || state
                        .external_resources
                        .contains(tracked_type.rsplit('.').next().unwrap_or(&tracked_type))
                    || (matches!(
                        normalize_type_token(&tracked_type).as_str(),
                        "Text" | "Path"
                    ) && expression_returns_owned_text(value, declared))
                {
                    tracked_type.push_str("@owned");
                }
                declared.insert(name.clone(), tracked_type);
                return;
            }
            if let Some(channel_element) = declared_type.as_deref().and_then(channel_elem_from_decl)
                && let Expression::Call {
                    name: call_name,
                    args,
                } = value.as_ref()
                && call_name == "channel"
            {
                out.push_str(&pad);
                if state.target == CTarget::EspIdf
                    && state.runtime_allocation == RuntimeAllocation::Static
                {
                    let capacity = emit_expr(&args[0], declared);
                    let c_type = map_skadi_type_to_c(Some(channel_element));
                    out.push_str("static SkChannel ");
                    out.push_str(name);
                    out.push_str("_storage = {0};\n");
                    out.push_str(&pad);
                    out.push_str("static StaticQueue_t ");
                    out.push_str(name);
                    out.push_str("_queue_storage;\n");
                    out.push_str(&pad);
                    out.push_str("static uint8_t ");
                    out.push_str(name);
                    out.push_str("_item_storage[");
                    out.push_str(&capacity);
                    out.push_str(" * sizeof(");
                    out.push_str(&c_type);
                    out.push_str(")];\n");
                    out.push_str(&pad);
                    out.push_str("SkChannel *");
                    out.push_str(name);
                    out.push_str(" = sk_channel_create_static(&");
                    out.push_str(name);
                    out.push_str("_storage, &");
                    out.push_str(name);
                    out.push_str("_queue_storage, ");
                    out.push_str(name);
                    out.push_str("_item_storage, ");
                    out.push_str(&capacity);
                    out.push_str(", sizeof(");
                    out.push_str(&c_type);
                    out.push_str("));\n");
                } else {
                    out.push_str("SkChannel *");
                    out.push_str(name);
                    out.push_str(" = sk_channel_create(");
                    out.push_str(&emit_expr(&args[0], declared));
                    out.push_str(", sizeof(");
                    out.push_str(&map_skadi_type_to_c(Some(channel_element)));
                    out.push_str("));\n");
                }
                if is_text_type(channel_element)
                    || owned_struct_type(channel_element, declared).is_some()
                {
                    out.push_str(&format!(
                        "{pad}{name}->drop_value = sk_channel_{}_drop;\n",
                        channel_type_suffix(channel_element)
                    ));
                }
                declared.insert(name.clone(), format!("Channel({channel_element})@owned"));
                return;
            }
            if let Expression::WaitTask {
                task_name,
                timeout: None,
            } = value.as_ref()
                && let Some((_, call_name)) = declared
                    .get(task_name)
                    .and_then(|task_type| task_type.split_once('@'))
            {
                out.push_str(&pad);
                out.push_str("sk_task_join(&");
                out.push_str(task_name);
                out.push_str(");\n");
                out.push_str(&pad);
                out.push_str(&map_skadi_type_to_c(declared_type.as_deref()));
                out.push(' ');
                out.push_str(name);
                out.push_str(" = ((SkTaskContext_");
                out.push_str(call_name);
                out.push_str("*)");
                out.push_str(task_name);
                out.push_str(".context)->result;\n");
                out.push_str(&pad);
                out.push_str("sk_task_release_context(&");
                out.push_str(task_name);
                out.push_str(");\n");
                let mut tracked_type = declared_type.clone().unwrap_or_else(|| "Int".to_string());
                if list_elem_from_decl(&tracked_type).is_some()
                    || matches!(tracked_type.as_str(), "Text" | "Path")
                    || owned_struct_type(&tracked_type, declared).is_some()
                {
                    tracked_type.push_str("@owned");
                }
                declared.insert(name.clone(), tracked_type);
                return;
            }
            if declared_type
                .as_deref()
                .map(|task_type| task_type == "Task" || task_type.starts_with("Task("))
                .unwrap_or(false)
                && let Expression::RunTask { call_name, args } = value.as_ref()
            {
                out.push_str(&pad);
                if state.target == CTarget::EspIdf
                    && state.runtime_allocation == RuntimeAllocation::Static
                {
                    out.push_str("static ");
                }
                out.push_str("SkTask ");
                out.push_str(name);
                out.push_str(" = {0};\n");
                out.push_str(&pad);
                if state.target == CTarget::EspIdf
                    && state.runtime_allocation == RuntimeAllocation::Static
                {
                    out.push_str("static ");
                }
                out.push_str("SkTaskContext_");
                out.push_str(call_name);
                if state.target == CTarget::EspIdf
                    && state.runtime_allocation == RuntimeAllocation::Static
                {
                    out.push(' ');
                    out.push_str(name);
                    out.push_str("_context_storage = {0};\n");
                    out.push_str(&pad);
                    out.push_str("SkTaskContext_");
                    out.push_str(call_name);
                    out.push_str(" *");
                    out.push_str(name);
                    out.push_str("_context = &");
                    out.push_str(name);
                    out.push_str("_context_storage;\n");
                } else {
                    out.push_str(" *");
                    out.push_str(name);
                    out.push_str("_context = (SkTaskContext_");
                    out.push_str(call_name);
                    out.push_str("*)malloc(sizeof(SkTaskContext_");
                    out.push_str(call_name);
                    out.push_str("));\n");
                    out.push_str(&pad);
                    out.push_str("if (!");
                    out.push_str(name);
                    out.push_str(
                        "_context) sk_task_panic(\"SC-RT-301\", \"task context allocation failed\");\n",
                    );
                }
                if args.is_empty() && declared_type.as_deref() == Some("Task") {
                    out.push_str(&pad);
                    out.push_str(name);
                    out.push_str("_context->unused = 0;\n");
                } else {
                    for (index, arg) in args.iter().enumerate() {
                        out.push_str(&pad);
                        out.push_str(name);
                        out.push_str("_context->arg_");
                        out.push_str(&index.to_string());
                        out.push_str(" = ");
                        let ty = state
                            .call_types
                            .get(&format!("parameter:{call_name}:{index}"))
                            .cloned();
                        if ty.as_deref().is_some_and(is_text_type) {
                            out.push_str(&format!(
                                "sk_text_dup_heap({})",
                                emit_expr(arg, declared)
                            ));
                        } else if let Some(ty) =
                            ty.as_deref().and_then(|ty| owned_struct_type(ty, declared))
                        {
                            out.push_str(&format!(
                                "sk_struct_{ty}_parameter({}, {}, NULL)",
                                emit_expr(arg, declared),
                                expression_returns_owned_struct(arg, declared)
                            ));
                        } else {
                            out.push_str(&emit_contextual_expr(arg, ty.as_deref(), declared));
                        }
                        out.push_str(";\n");
                    }
                }
                out.push_str(&pad);
                out.push_str("if (!sk_task_start(&");
                out.push_str(name);
                out.push_str(", sk_task_entry_");
                out.push_str(call_name);
                out.push_str(", ");
                out.push_str(name);
                if state.target == CTarget::EspIdf
                    && state.runtime_allocation == RuntimeAllocation::Static
                {
                    out.push_str(
                        "_context)) { sk_task_panic(\"SC-RT-301\", \"native task creation failed\"); }\n",
                    );
                } else {
                    out.push_str(&format!(
                        "_context)) {{ sk_task_arguments_drop_{call_name}({name}_context); free("
                    ));
                    out.push_str(name);
                    out.push_str(
                        "_context); sk_task_panic(\"SC-RT-301\", \"native task creation failed\"); }\n",
                    );
                }
                declared.insert(
                    name.clone(),
                    format!(
                        "{}@{}",
                        declared_type.as_deref().unwrap_or("Task"),
                        call_name
                    ),
                );
                return;
            }
            if let Some(dt) = declared_type.as_deref()
                && let Some(elem) = list_elem_from_decl(dt)
            {
                let suffix = list_meta_dynamic(elem).1;
                out.push_str(&format!(
                    "{pad}SkadiList_{suffix} {name} = sk_list_{suffix}_new();\n"
                ));
                if let Expression::ListLiteral(items) = value.as_ref() {
                    for item in items {
                        let value = if let Expression::StructConstruction { fields } = item {
                            emit_struct_literal(fields, Some(elem), declared)
                        } else {
                            emit_contextual_expr(item, Some(elem), declared)
                        };
                        out.push_str(&format!("{pad}if (sk_list_{suffix}_push(&{name}, {value}) != 0) {{\n{pad}    sk_list_{suffix}_free(&{name});\n"));
                        emit_list_allocation_failure(
                            out,
                            indent + 1,
                            fn_ctx,
                            place_ctx,
                            declared,
                            state,
                        );
                        out.push_str(&format!("{pad}}}\n"));
                    }
                } else {
                    let initializer =
                        emit_list_value(value, dt, out, indent, declared, fn_ctx, place_ctx, state);
                    out.push_str(&format!("{pad}{name} = {initializer};\n"));
                }
                declared.insert(name.clone(), format!("{dt}@owned"));
                return;
            }
            out.push_str(&pad);
            if let Some(dt) = declared_type.as_deref()
                && let Expression::StructConstruction { fields } = value.as_ref()
            {
                out.push_str(&pad);
                if *is_constant {
                    out.push_str("const ");
                }
                out.push_str(&map_skadi_type_to_c(Some(dt)));
                out.push(' ');
                out.push_str(name);
                out.push_str(" = ");
                let literal = emit_struct_literal(fields, Some(dt), declared);
                if let Some(ty) = owned_struct_type(dt, declared) {
                    out.push_str(&format!("sk_struct_{ty}_copy({literal}, sk_mem_current())"));
                } else {
                    out.push_str(&literal);
                }
                out.push_str(";\n");
                let tracked = if owned_struct_type(dt, declared).is_some() {
                    format!("{dt}@owned")
                } else {
                    dt.to_string()
                };
                declared.insert(name.clone(), tracked);
                return;
            }
            if *is_constant {
                out.push_str("const ");
            }
            out.push_str(&map_skadi_type_to_c(effective_type.as_deref()));
            out.push(' ');
            out.push_str(name);
            out.push_str(" = ");
            let text_snapshot = effective_type
                .as_deref()
                .is_some_and(|ty| matches!(ty, "Text" | "Path"))
                && !matches!(value.as_ref(), Expression::LiteralString(_))
                && !expression_returns_owned_text(value, declared);
            let rendered = emit_contextual_expr(value, effective_type.as_deref(), declared);
            let struct_type = effective_type
                .as_deref()
                .and_then(|ty| owned_struct_type(ty, declared));
            if let Some(ty) = &struct_type {
                if expression_returns_owned_struct(value, declared) {
                    out.push_str(&rendered);
                } else {
                    out.push_str(&format!(
                        "sk_struct_{ty}_copy({rendered}, sk_mem_current())"
                    ));
                }
            } else if text_snapshot {
                out.push_str(&format!("sk_text_dup({rendered})"));
            } else {
                out.push_str(&rendered);
            }
            out.push_str(";\n");
            let mut tracked_type = effective_type.unwrap_or_else(|| "Int".to_string());
            if struct_type.is_some()
                || matches!(
                    normalize_type_token(&tracked_type).as_str(),
                    "Canvas" | "Window" | "File" | "Interrupt"
                )
                || channel_elem_from_decl(&tracked_type).is_some()
                || state
                    .external_resources
                    .contains(tracked_type.rsplit('.').next().unwrap_or(&tracked_type))
                || (matches!(
                    normalize_type_token(&tracked_type).as_str(),
                    "Text" | "Path"
                ) && (text_snapshot || expression_returns_owned_text(value, declared)))
            {
                tracked_type.push_str("@owned");
            }
            declared.insert(name.clone(), tracked_type);
        }
        Statement::BlockStatement { statements, .. }
        | Statement::OnErrorBlock { statements, .. } => {
            let mut inner = declared.clone();
            for s in statements {
                emit_statement(s, out, indent, &mut inner, fn_ctx, place_ctx, state);
            }
        }
    }
}

fn emit_binding_address(name: &str, declared: &HashMap<String, String>) -> String {
    if declared.get(name).is_some_and(|ty| ty.ends_with("@borrow")) {
        name.to_string()
    } else {
        format!("&{name}")
    }
}

fn is_text_type(ty: &str) -> bool {
    matches!(normalize_type_token(ty).as_str(), "Text" | "Path")
}

fn text_binding_metadata(
    expr: &Expression,
    declared: &HashMap<String, String>,
) -> Option<(String, String)> {
    match expr {
        Expression::VariableReference(name)
            if declared.get(name).is_some_and(|ty| is_text_type(ty)) =>
        {
            Some((
                emit_binding_address(name, declared),
                declared.get(&super::texts::owner_key(name))?.clone(),
            ))
        }
        Expression::MemberAccess { base, field } => {
            let ty = normalize_type_token(declared.get(base)?);
            let fields = declared.get(&format!("\0skadi:struct:{ty}"))?;
            let index = fields.split('|').position(|name| name == field)?;
            let address = emit_binding_address(base, declared);
            Some((
                format!("&({address})->{field}"),
                format!("&({address})->__sk_owners[{index}]"),
            ))
        }
        _ => None,
    }
}

// Keep the Canvas boundary length-aware while the public Text carrier migrates.
// Literal sizeof includes embedded NUL; only known exact allocation results may
// be inspected for a header. Binding/list metadata remains authoritative.
fn emit_canvas_text_argument(expr: &Expression, declared: &HashMap<String, String>) -> String {
    if let Expression::LiteralString(literal) = expr {
        format!("sk_text_argument_guard(sk_text_argument_sized({literal}, sizeof({literal}) - 1))")
    } else if matches!(expr, Expression::Call { name, args }
        if matches!((name.as_str(), args.len()), ("concat", 2) | ("slice", 3)))
    {
        format!(
            "sk_text_argument_guard(sk_canvas_exact_text_argument({}))",
            emit_expr(expr, declared)
        )
    } else {
        emit_text_argument(expr, declared, true)
    }
}

fn emit_text_argument(
    expr: &Expression,
    declared: &HashMap<String, String>,
    protect: bool,
) -> String {
    let value = if let Some((binding, owner)) = text_binding_metadata(expr, declared) {
        format!("sk_text_argument_binding({binding}, {owner})")
    } else if let Expression::Index { base, index } = expr
        && is_text_list_expr(base, declared)
    {
        let index = emit_expr(index, declared);
        if let Expression::VariableReference(name) = base.as_ref() {
            format!(
                "sk_list_text_argument({}, {index})",
                emit_binding_address(name, declared)
            )
        } else {
            format!(
                "sk_list_text_value_argument({}, {index})",
                emit_expr(base, declared)
            )
        }
    } else {
        format!("sk_text_argument_raw({})", emit_expr(expr, declared))
    };
    if protect {
        format!("sk_text_argument_guard({value})")
    } else {
        value
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_fallible_struct_assignment(
    target: &str,
    call_name: &str,
    args: &[Expression],
    on_error: &BlockStatement,
    out: &mut String,
    indent: usize,
    declared: &mut HashMap<String, String>,
    fn_ctx: Option<&FunctionContext>,
    place_ctx: Option<&PlaceContext>,
    state: &mut CodegenState,
) {
    let ty = owned_struct_type(&declared[target], declared).unwrap();
    let id = state.next_id();
    let pad = "    ".repeat(indent);
    let result = format!("__sk_owned_result_{id}");
    let status = format!("__sk_owned_status_{id}");
    out.push_str(&format!(
        "{pad}{ty} {result} = {{0}};\n{pad}int {status};\n"
    ));
    let timed = if call_name == "__task_wait_for" {
        let [Expression::VariableReference(task), timeout] = args else {
            unreachable!()
        };
        let entry = declared[task].split_once('@').unwrap().1;
        out.push_str(&format!("{pad}{status} = sk_task_join_for(&{task}, {}) ? 0 : 3;\n{pad}if ({status} == 0) {{ {result} = ((SkTaskContext_{entry}*){task}.context)->result; sk_task_release_context(&{task}); }}\n", emit_expr(timeout, declared)));
        true
    } else if let Some((channel, method)) = call_name.split_once('.')
        && declared
            .get(channel)
            .and_then(|ty| channel_elem_from_decl(ty))
            .is_some()
    {
        let suffix = channel_type_suffix(channel_elem_from_decl(&declared[channel]).unwrap());
        if method == "receive_for" {
            out.push_str(&format!(
                "{pad}{status} = (int)sk_channel_receive_for_{suffix}({channel}, &{result}, {});\n",
                emit_expr(&args[0], declared)
            ));
            true
        } else {
            out.push_str(&format!(
                "{pad}{status} = sk_channel_try_receive_{suffix}({channel}, &{result}) ? 0 : 1;\n"
            ));
            false
        }
    } else {
        out.push_str(&format!(
            "{pad}{status} = {});\n",
            emit_fallible_user_call_prefix(call_name, args, Some(&result), declared)
        ));
        false
    };
    out.push_str(&format!("{pad}if ({status} != 0 || sk_struct_{ty}_assign({}, {result}, true) != 0) {{\n{pad}    if ({status} != 0) sk_struct_{ty}_drop(&{result});\n", emit_binding_address(target, declared)));
    if timed {
        out.push_str(&format!("{pad}    bool __sk_saved_timeout_{id} = sk_operation_timed_out_state;\n{pad}    sk_operation_timed_out_state = {status} == 3;\n"));
    }
    let mut inner = declared.clone();
    emit_block(
        on_error,
        out,
        indent + 1,
        &mut inner,
        fn_ctx,
        place_ctx,
        state,
    );
    if timed {
        out.push_str(&format!(
            "{pad}    sk_operation_timed_out_state = __sk_saved_timeout_{id};\n"
        ));
    }
    out.push_str(&format!("{pad}}}\n"));
}

#[allow(clippy::too_many_arguments)]
fn emit_fallible_text_assignment(
    target: &str,
    call_name: &str,
    args: &[Expression],
    on_error: &BlockStatement,
    out: &mut String,
    indent: usize,
    declared: &mut HashMap<String, String>,
    fn_ctx: Option<&FunctionContext>,
    place_ctx: Option<&PlaceContext>,
    state: &mut CodegenState,
) {
    let id = state.next_id();
    let pad = "    ".repeat(indent);
    let temporary = format!("__sk_text_result_{id}");
    let owner = declared
        .get(&super::texts::owner_key(target))
        .expect("Text binding owner");
    out.push_str(&format!("{pad}const char *{temporary} = NULL;\n"));
    let mut take = true;
    let mut timed_out = None;
    let mut pop_commit = None;
    let success = if call_name == "__task_wait_for" {
        let [Expression::VariableReference(task), timeout] = args else {
            unreachable!()
        };
        let (_, entry) = declared.get(task).unwrap().split_once('@').unwrap();
        let ok = format!("__sk_text_wait_{id}");
        out.push_str(&format!("{pad}bool {ok} = sk_task_join_for(&{task}, {});\n{pad}if ({ok}) {{\n{pad}    {temporary} = ((SkTaskContext_{entry}*){task}.context)->result;\n{pad}    sk_task_release_context(&{task});\n{pad}}}\n", emit_expr(timeout, declared)));
        timed_out = Some(format!("!{ok}"));
        ok
    } else if let Some((receiver, method)) = call_name.split_once('.') {
        let receiver_type = declared.get(receiver).unwrap();
        if normalize_type_token(receiver_type) == "File" && method == "read_all" {
            format!(
                "sk_file_read_all({}, &{temporary}) == 0",
                emit_binding_address(receiver, declared)
            )
        } else if list_elem_from_decl(receiver_type).is_some() && method == "pop" {
            take = false;
            let list = emit_binding_address(receiver, declared);
            let ok = format!("__sk_text_pop_ready_{id}");
            // Keep the element in the source until its independent snapshot is ready.
            out.push_str(&format!("{pad}bool {ok} = ({list})->len != 0;\n{pad}if ({ok}) {temporary} = sk_list_text_get({list}, ({list})->len - 1);\n"));
            pop_commit = Some(format!("sk_list_text_discard_last({list});"));
            ok
        } else if channel_elem_from_decl(receiver_type).is_some() {
            take = true;
            let suffix = channel_type_suffix(channel_elem_from_decl(receiver_type).unwrap());
            if method == "receive_for" {
                let status = format!("__sk_text_channel_{id}");
                out.push_str(&format!("{pad}SkChannelStatus {status} = (SkChannelStatus)sk_channel_receive_for_{suffix}({receiver}, &{temporary}, {});\n", emit_expr(&args[0], declared)));
                timed_out = Some(format!("{status} == SK_CHANNEL_TIMED_OUT"));
                format!("{status} == SK_CHANNEL_OK")
            } else {
                format!("sk_channel_try_receive_{suffix}({receiver}, &{temporary})")
            }
        } else {
            format!(
                "{}) == 0",
                emit_fallible_user_call_prefix(call_name, args, Some(&temporary), declared)
            )
        }
    } else {
        format!(
            "{}) == 0",
            emit_fallible_user_call_prefix(call_name, args, Some(&temporary), declared)
        )
    };
    out.push_str(&format!("{pad}if (!({success}) || sk_text_assign({}, {owner}, {temporary}, {take}, false) != 0) {{\n", emit_binding_address(target, declared)));
    if let Some(timed) = &timed_out {
        out.push_str(&format!("{pad}    bool __sk_text_previous_timeout_{id} = sk_operation_timed_out_state;\n{pad}    sk_operation_timed_out_state = {timed};\n"));
    }
    let mut inner = declared.clone();
    emit_block(
        on_error,
        out,
        indent + 1,
        &mut inner,
        fn_ctx,
        place_ctx,
        state,
    );
    if timed_out.is_some() {
        out.push_str(&format!(
            "{pad}    sk_operation_timed_out_state = __sk_text_previous_timeout_{id};\n"
        ));
    }
    if let Some(commit) = pop_commit {
        out.push_str(&format!("{pad}}} else {{\n{pad}    {commit}\n{pad}}}\n"));
    } else {
        out.push_str(&format!("{pad}}}\n"));
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_text_assignment(
    target: &str,
    source: &str,
    take: bool,
    literal: bool,
    out: &mut String,
    indent: usize,
    declared: &HashMap<String, String>,
    fn_ctx: Option<&FunctionContext>,
    place_ctx: Option<&PlaceContext>,
    state: &CodegenState,
) {
    let owner = declared
        .get(&super::texts::owner_key(target))
        .expect("Text binding owner");
    let pad = "    ".repeat(indent);
    out.push_str(&format!(
        "{pad}if (sk_text_assign({}, {owner}, {source}, {take}, {literal}) != 0) {{\n",
        emit_binding_address(target, declared)
    ));
    if place_ctx.is_none() && fn_ctx.is_some_and(|ctx| ctx.is_danger) {
        emit_region_failure_return(out, indent + 1, fn_ctx.unwrap(), declared, state);
    } else {
        emit_list_allocation_failure(out, indent + 1, fn_ctx, place_ctx, declared, state);
    }
    out.push_str(&format!("{pad}}}\n"));
}

fn map_skadi_type_to_c(skadi_type: Option<&str>) -> String {
    let normalized_owned = normalize_type_token(skadi_type.unwrap_or("Int"));
    let normalized = normalized_owned.as_str();
    if channel_elem_from_decl(normalized).is_some() {
        return "SkChannel*".to_string();
    }
    if let Some(list_elem) = list_elem_from_decl(normalized) {
        let suffix = list_meta_dynamic(list_elem).1;
        return format!("SkadiList_{}", suffix);
    }
    match normalized {
        "i8" => "int8_t".to_string(),
        "i16" => "int16_t".to_string(),
        "Int" => "SkInt".to_string(),
        "i32" => "int32_t".to_string(),
        "i64" | "Time" | "Duration" | "ByteSize" => "int64_t".to_string(),
        "u8" => "uint8_t".to_string(),
        "u16" => "uint16_t".to_string(),
        "u32" => "uint32_t".to_string(),
        "u64" => "uint64_t".to_string(),
        "Float" | "f32" => "float".to_string(),
        "f64" => "double".to_string(),
        "Angle" => "float".to_string(),
        "Vec2" | "Vec3" | "Vec4" => normalized.to_string(),
        "Color" => "SkColor".to_string(),
        "Rect" => "SkRect".to_string(),
        "Input" => "SkInput".to_string(),
        "MouseInput" => "SkMouseInput".to_string(),
        "ButtonState" => "SkButtonState".to_string(),
        "Key" | "MouseButton" => "int64_t".to_string(),
        "Canvas" => "SkCanvas".to_string(),
        "Window" => "SkWindow".to_string(),
        "File" => "SkFile".to_string(),
        "FileMode" => "SkFileMode".to_string(),
        "bool" | "Bool" => "bool".to_string(),
        "char" | "Char" => "char".to_string(),
        "Symbol" => "uint32_t".to_string(),
        "Memory" => "SkMemoryRegion*".to_string(),
        "Interrupt" => "SkInterrupt*".to_string(),
        "Text" | "Path" => "const char*".to_string(),
        other => other.to_string(),
    }
}

fn emit_return_expr(
    expr: &Expression,
    return_type: Option<&str>,
    declared: &HashMap<String, String>,
) -> String {
    let rendered = emit_return_expr_raw(expr, return_type, declared);
    match return_type {
        Some(ty) if is_text_type(ty) => format!("sk_temp_keep_text({rendered})"),
        Some(ty) if list_elem_from_decl(ty).is_some() => format!(
            "sk_list_{}_keep({rendered})",
            list_meta_dynamic(list_elem_from_decl(ty).unwrap()).1
        ),
        Some(ty) if owned_struct_type(ty, declared).is_some() => {
            format!("sk_struct_{}_keep({rendered})", normalize_type_token(ty))
        }
        _ => rendered,
    }
}

fn emit_return_expr_raw(
    expr: &Expression,
    return_type: Option<&str>,
    declared: &HashMap<String, String>,
) -> String {
    if let Some(ty) = return_type.and_then(|ty| owned_struct_type(ty, declared)) {
        let rendered = if let Expression::StructConstruction { fields } = expr {
            emit_struct_literal(fields, Some(&ty), declared)
        } else {
            emit_expr(expr, declared)
        };
        if expression_returns_owned_struct(expr, declared)
            || matches!(expr, Expression::VariableReference(name) if declared.get(name).is_some_and(|ty| ty.ends_with("@owned")))
        {
            return rendered;
        }
        return format!("sk_struct_{ty}_copy({rendered}, sk_mem_current())");
    }
    if return_type.is_some_and(|ty| matches!(ty, "Text" | "Path"))
        && !expression_returns_owned_text(expr, declared)
    {
        if let Expression::VariableReference(name) = expr
            && !declared.get(name).is_some_and(|ty| ty.ends_with("@borrow"))
            && let Some(owner) = declared.get(&super::texts::owner_key(name))
        {
            return format!("sk_text_return({}, {owner})", emit_expr(expr, declared));
        }
        // A returned value must survive destruction of local bindings and containers.
        if let Some((binding, owner)) = text_binding_metadata(expr, declared) {
            return format!("sk_text_copy_binding({binding}, {owner})");
        }
        return format!("sk_text_dup({})", emit_expr(expr, declared));
    }
    if let (Some(ret_ty), Expression::StructConstruction { fields }) = (return_type, expr) {
        return emit_struct_literal(fields, Some(&normalize_type_token(ret_ty)), declared);
    }
    emit_contextual_expr(expr, return_type, declared)
}

fn normalize_type_token(raw: &str) -> String {
    let raw = raw
        .strip_suffix("@owned")
        .or_else(|| raw.strip_suffix("@borrow"))
        .unwrap_or(raw);
    if let Some(inner) = raw.strip_prefix("Task(").and_then(|s| s.strip_suffix(')')) {
        return format!("Task({})", normalize_type_token(inner.trim()));
    }
    if let Some(inner) = raw
        .strip_prefix("Channel(")
        .and_then(|s| s.strip_suffix(')'))
    {
        return format!("Channel({})", normalize_type_token(inner.trim()));
    }
    if let Some(inner) = raw
        .strip_prefix("Buffer(")
        .and_then(|s| s.strip_suffix(')'))
    {
        return format!("Buffer({})", normalize_type_token(inner.trim()));
    }
    if let Some(elem) = raw.strip_suffix(" List") {
        return format!("{} List", normalize_type_token(elem.trim()));
    }
    raw.rsplit('.').next().unwrap_or(raw).to_string()
}

fn contextual_field_type<'a>(
    owner: &str,
    path: &str,
    declared: &'a HashMap<String, String>,
) -> Option<&'a str> {
    let mut ty = owner.strip_suffix("@borrow").unwrap_or(owner);
    let mut result = None;
    for field in path.split('.') {
        let field_ty = declared.get(&format!(
            "\0skadi:field:{}.{}",
            normalize_type_token(ty),
            field
        ))?;
        result = Some(field_ty.as_str());
        ty = field_ty;
    }
    result
}

fn emit_struct_literal(
    fields: &std::collections::HashMap<String, Box<Expression>>,
    type_name: Option<&str>,
    declared: &HashMap<String, String>,
) -> String {
    let mut keys: Vec<&String> = fields.keys().collect();
    keys.sort();
    let mut body = String::new();
    let prefix = type_name
        .map(|t| format!("({})", map_skadi_type_to_c(Some(t))))
        .unwrap_or_default();
    body.push_str(&prefix);
    body.push('{');
    let protect = fields
        .values()
        .any(|value| expression_contains_call(value, |_| true));
    for (i, k) in keys.iter().enumerate() {
        if i > 0 {
            body.push_str(", ");
        }
        body.push('.');
        body.push_str(k);
        body.push_str(" = ");
        if let Some(v) = fields.get(*k) {
            let target = type_name.and_then(|ty| contextual_field_type(ty, k, declared));
            if let (Some(target), Expression::StructConstruction { fields }) = (target, v.as_ref())
            {
                body.push_str(&emit_struct_literal(fields, Some(target), declared));
            } else if target.is_some_and(|ty| normalize_type_token(ty) == "Symbol") {
                body.push_str(&emit_contextual_expr(v, target, declared));
            } else {
                body.push_str(&emit_text_operand(
                    v,
                    declared,
                    protect && is_text_expr(v, declared),
                ));
            }
        } else {
            body.push('0');
        }
    }
    body.push('}');
    body
}

fn is_text_expr(expr: &Expression, declared: &HashMap<String, String>) -> bool {
    match expr {
        Expression::LiteralString(_) => true,
        Expression::VariableReference(name) => declared
            .get(name)
            .map(|t| matches!(normalize_type_token(t).as_str(), "Text" | "Path"))
            .unwrap_or(false),
        Expression::MemberAccess { .. } => expr_kind(expr, declared) == ExprKind::Text,
        Expression::Index { .. } => expr_kind(expr, declared) == ExprKind::Text,
        Expression::Call { name, .. } => {
            matches!(
                name.as_str(),
                "input" | "read" | "slice" | "concat" | "fs.join"
            ) || name.ends_with(".read_all")
                || call_return_type(name, declared)
                    .map(normalize_type_token)
                    .map(|ty| matches!(ty.as_str(), "Text" | "Path"))
                    .unwrap_or(false)
        }
        _ => false,
    }
}

fn list_expression_type<'a>(
    expr: &Expression,
    declared: &'a HashMap<String, String>,
) -> Option<&'a str> {
    match expr {
        Expression::VariableReference(name) => declared.get(name).map(String::as_str),
        Expression::Call { name, .. } if matches!(name.as_str(), "fs.list" | "args") => {
            Some("Text List")
        }
        Expression::Call { name, .. } => call_return_type(name, declared),
        _ => None,
    }
}

fn is_text_list_expr(expr: &Expression, declared: &HashMap<String, String>) -> bool {
    match expr {
        Expression::VariableReference(name) => declared
            .get(name)
            .and_then(|t| list_elem_from_decl(t))
            .map(|elem| elem == "Text" || elem == "Path")
            .unwrap_or(false),
        Expression::Call { .. } => list_expression_type(expr, declared)
            .and_then(list_elem_from_decl)
            .is_some_and(is_text_type),
        _ => false,
    }
}

fn task_result_type<'a>(name: &str, declared: &'a HashMap<String, String>) -> Option<&'a str> {
    declared
        .get(name)?
        .split('@')
        .next()?
        .strip_prefix("Task(")?
        .strip_suffix(')')
}

fn expr_kind(expr: &Expression, declared: &HashMap<String, String>) -> ExprKind {
    match expr {
        Expression::Stopping | Expression::TimedOut => ExprKind::Bool,
        Expression::WaitTask { task_name, .. } => {
            match task_result_type(task_name, declared)
                .map(normalize_type_token)
                .as_deref()
            {
                Some("Bool" | "bool") => ExprKind::Bool,
                Some("Char" | "char") => ExprKind::Char,
                Some("Symbol") => ExprKind::Symbol,
                Some("Text" | "Path") => ExprKind::Text,
                Some("f64") => ExprKind::F64,
                Some("Float" | "f32" | "Angle") => ExprKind::Float,
                Some(_) => ExprKind::Int,
                None => ExprKind::Unknown,
            }
        }
        Expression::LiteralInt(_) => ExprKind::Int,
        Expression::LiteralFloat(_) => ExprKind::Float,
        Expression::LiteralBool(_) => ExprKind::Bool,
        Expression::LiteralChar(_) => ExprKind::Char,
        Expression::LiteralString(_) => ExprKind::Text,
        Expression::LiteralDuration { .. } => ExprKind::Int,
        Expression::LiteralByteSize { .. } => ExprKind::Int,
        Expression::LiteralAngle { .. } => ExprKind::Float,
        Expression::VariableReference(name) => {
            match declared.get(name).map(|ty| normalize_type_token(ty)) {
                Some(ty) => match ty.as_str() {
                    "f64" => ExprKind::F64,
                    "Float" | "f32" | "Angle" => ExprKind::Float,
                    "bool" | "Bool" => ExprKind::Bool,
                    "char" | "Char" => ExprKind::Char,
                    "Symbol" => ExprKind::Symbol,
                    "Text" | "Path" => ExprKind::Text,
                    _ => ExprKind::Int,
                },
                None if matches!(name.as_str(), "PI" | "TAU" | "E" | "EPSILON") => ExprKind::Float,
                None => ExprKind::Unknown,
            }
        }
        Expression::Call { name, .. } => {
            match name.as_str() {
                _ if name.split_once('.').is_some_and(|(owner, method)| {
                    method == "try_send"
                        && declared
                            .get(owner)
                            .and_then(|ty| channel_elem_from_decl(ty))
                            .is_some()
                }) =>
                {
                    ExprKind::Bool
                }
                "contains" | "fs.is_dir" | "is_nan" | "is_finite" | "is_infinite"
                | "bit_is_set" => ExprKind::Bool,
                "find" | "len" | "write" | "output" | "now" | "elapsed" | "sleep" | "delay"
                | "as_nanoseconds" | "as_bytes" | "bit_and" | "bit_or" | "bit_xor" | "bit_not"
                | "bit_shift_left" | "bit_shift_right" | "bit_set" | "bit_clear" | "bit_toggle"
                | "bit_write" | "wrapping_add" | "wrapping_sub" | "wrapping_mul"
                | "wrapping_neg" => ExprKind::Int,
                "as_f32" => ExprKind::Float,
                "as_f64" => ExprKind::F64,
                "input" | "read" | "slice" | "concat" | "fs.join" => ExprKind::Text,
                _ if name.ends_with(".read_all") => ExprKind::Text,
                "abs" | "min" | "max" | "clamp" | "sign" if matches!(expr, Expression::Call { args, .. } if args.iter().all(|arg| expr_kind(arg, declared) == ExprKind::Int)) => {
                    ExprKind::Int
                }
                "abs" | "min" | "max" | "clamp" | "sign" | "floor" | "ceil" | "round" | "trunc"
                | "fract" | "lerp" | "inverse_lerp" | "remap" | "smoothstep" | "sqrt" | "root"
                    if matches!(expr, Expression::Call { args, .. } if args.iter().any(|arg| expr_kind(arg, declared) == ExprKind::F64)) =>
                {
                    ExprKind::F64
                }
                "abs" | "min" | "max" | "clamp" | "sign" | "floor" | "ceil" | "round" | "trunc"
                | "fract" | "lerp" | "inverse_lerp" | "remap" | "smoothstep" | "sin" | "cos"
                | "tan" | "asin" | "acos" | "atan" | "atan2" | "normalize_angle" | "sqrt"
                | "root" | "deg_to_rad" | "rad_to_deg" | "as_radians" | "dot" | "length"
                | "length_sq" | "distance" | "distance_sq" => ExprKind::Float,
                _ => call_return_type(name, declared)
                    .map(normalize_type_token)
                    .map(|ty| match ty.as_str() {
                        "f64" => ExprKind::F64,
                        "Float" | "f32" | "Angle" => ExprKind::Float,
                        "Bool" | "bool" => ExprKind::Bool,
                        "Char" | "char" => ExprKind::Char,
                        "Symbol" => ExprKind::Symbol,
                        "Text" | "Path" => ExprKind::Text,
                        "Int" | "i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "u64"
                        | "Time" | "Duration" | "ByteSize" => ExprKind::Int,
                        _ => ExprKind::Unknown,
                    })
                    .unwrap_or(ExprKind::Unknown),
            }
        }
        Expression::MemberAccess { base, .. }
            if declared
                .get(base)
                .map(|ty| matches!(normalize_type_token(ty).as_str(), "Vec2" | "Vec3" | "Vec4"))
                .unwrap_or(false) =>
        {
            ExprKind::Float
        }
        Expression::MemberAccess { base, field } => {
            let Some(owner_type) = declared.get(base).map(|ty| normalize_type_token(ty)) else {
                return ExprKind::Unknown;
            };
            declared
                .get(&format!("\0skadi:field:{owner_type}.{field}"))
                .map(|ty| normalize_type_token(ty))
                .map(|ty| match ty.as_str() {
                    "f64" => ExprKind::F64,
                    "Float" | "f32" | "Angle" => ExprKind::Float,
                    "bool" | "Bool" => ExprKind::Bool,
                    "char" | "Char" => ExprKind::Char,
                    "Symbol" => ExprKind::Symbol,
                    "Text" | "Path" => ExprKind::Text,
                    "Int" | "i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "u64"
                    | "Time" | "Duration" | "ByteSize" => ExprKind::Int,
                    _ => ExprKind::Unknown,
                })
                .unwrap_or(ExprKind::Unknown)
        }
        Expression::Index { base, .. } => {
            if let Some(element) =
                list_expression_type(base, declared).and_then(list_elem_from_decl)
            {
                return match normalize_type_token(element).as_str() {
                    "f64" => ExprKind::F64,
                    "Float" | "f32" | "Angle" => ExprKind::Float,
                    "bool" | "Bool" => ExprKind::Bool,
                    "char" | "Char" => ExprKind::Char,
                    "Symbol" => ExprKind::Symbol,
                    "Text" | "Path" => ExprKind::Text,
                    _ => ExprKind::Int,
                };
            }
            if is_text_expr(base, declared) {
                ExprKind::Char
            } else {
                ExprKind::Unknown
            }
        }
        Expression::BinaryOp { op, left, right } => {
            if matches!(
                op.as_str(),
                "==" | "!=" | "<" | "<=" | ">" | ">=" | "and" | "or" | "not"
            ) {
                return ExprKind::Bool;
            }
            if op == "/" {
                let left_nominal = nominal_scalar_expr_type(left, declared);
                let right_nominal = right
                    .as_deref()
                    .and_then(|value| nominal_scalar_expr_type(value, declared));
                if left_nominal == right_nominal
                    && matches!(left_nominal.as_deref(), Some("Duration" | "ByteSize"))
                {
                    return ExprKind::Float;
                }
            }
            let left_kind = expr_kind(left, declared);
            let right_kind = right
                .as_ref()
                .map(|r| expr_kind(r, declared))
                .unwrap_or(left_kind);
            if left_kind == ExprKind::F64 || right_kind == ExprKind::F64 {
                ExprKind::F64
            } else if left_kind == ExprKind::Float || right_kind == ExprKind::Float {
                ExprKind::Float
            } else if left_kind == ExprKind::Int && right_kind == ExprKind::Int {
                ExprKind::Int
            } else {
                ExprKind::Unknown
            }
        }
        _ => ExprKind::Unknown,
    }
}

fn nominal_scalar_expr_type(
    expr: &Expression,
    declared: &HashMap<String, String>,
) -> Option<String> {
    match expr {
        Expression::LiteralDuration { .. } => Some("Duration".to_string()),
        Expression::LiteralByteSize { .. } => Some("ByteSize".to_string()),
        Expression::LiteralAngle { .. } => Some("Angle".to_string()),
        Expression::VariableReference(name) => declared.get(name).and_then(|ty| {
            let ty = normalize_type_token(ty);
            matches!(ty.as_str(), "Time" | "Duration" | "ByteSize" | "Angle").then_some(ty)
        }),
        Expression::Call { name, .. } => match name.as_str() {
            "now" => Some("Time".to_string()),
            "elapsed" => Some("Duration".to_string()),
            "deg_to_rad" | "asin" | "acos" | "atan" | "atan2" | "normalize_angle" => {
                Some("Angle".to_string())
            }
            _ => call_return_type(name, declared).and_then(|ty| {
                let ty = normalize_type_token(ty);
                matches!(ty.as_str(), "Time" | "Duration" | "ByteSize" | "Angle").then_some(ty)
            }),
        },
        Expression::BinaryOp { op, left, right } if op != "/" => {
            let left_ty = nominal_scalar_expr_type(left, declared)?;
            let right_ty = right
                .as_deref()
                .and_then(|value| nominal_scalar_expr_type(value, declared));
            right_ty.filter(|ty| ty == &left_ty).or(Some(left_ty))
        }
        _ => None,
    }
}

fn emit_integer_literal(value: i128) -> String {
    if value == i128::from(i64::MIN) {
        "INT64_MIN".to_string()
    } else if value > i128::from(i64::MAX) {
        format!("UINT64_C({value})")
    } else {
        value.to_string()
    }
}

fn signed_integer_literal(expr: &Expression) -> Option<i128> {
    match expr {
        Expression::LiteralInt(value) => Some(*value),
        Expression::BinaryOp { op, left, right } if op == "neg" => {
            signed_integer_literal(right.as_deref().unwrap_or(left)).and_then(i128::checked_neg)
        }
        _ => None,
    }
}

fn fixed_integer_expr_suffix(
    expr: &Expression,
    declared: &HashMap<String, String>,
) -> Option<&'static str> {
    if let Some(value) = signed_integer_literal(expr) {
        return (value > i128::from(i64::MAX)).then_some("u64");
    }
    let from_type = |raw: &str| match normalize_type_token(raw).as_str() {
        "i8" => Some("i8"),
        "i16" => Some("i16"),
        "i32" => Some("i32"),
        "i64" => Some("i64"),
        "u8" => Some("u8"),
        "u16" => Some("u16"),
        "u32" => Some("u32"),
        "u64" => Some("u64"),
        _ => None,
    };
    match expr {
        Expression::WaitTask { task_name, .. } => {
            task_result_type(task_name, declared).and_then(from_type)
        }
        Expression::VariableReference(name) => declared.get(name).and_then(|ty| from_type(ty)),
        Expression::MemberAccess { base, field } => {
            let owner_type = declared.get(base).map(|ty| normalize_type_token(ty))?;
            declared
                .get(&format!("\0skadi:field:{owner_type}.{field}"))
                .and_then(|ty| from_type(ty))
        }
        Expression::Call { name, args } if name.starts_with("bit_") || name == "abs" => args
            .first()
            .and_then(|arg| fixed_integer_expr_suffix(arg, declared)),
        Expression::Call { name, args } if name.starts_with("wrapping_") => args
            .first()
            .and_then(|arg| fixed_integer_expr_suffix(arg, declared)),
        Expression::Call { name, args }
            if matches!(name.as_str(), "min" | "max" | "clamp" | "sign") =>
        {
            let suffix = args
                .first()
                .and_then(|arg| fixed_integer_expr_suffix(arg, declared))?;
            args.iter()
                .all(|arg| fixed_integer_expr_suffix(arg, declared) == Some(suffix))
                .then_some(suffix)
        }
        Expression::Call { name, .. } => call_return_type(name, declared).and_then(from_type),
        Expression::BinaryOp { left, right, .. } => fixed_integer_expr_suffix(left, declared)
            .or_else(|| {
                right
                    .as_deref()
                    .and_then(|value| fixed_integer_expr_suffix(value, declared))
            }),
        Expression::Index { base, .. } => list_expression_type(base, declared)
            .and_then(list_elem_from_decl)
            .and_then(from_type),
        _ => None,
    }
}

fn integer_arithmetic_suffix(
    expr: &Expression,
    declared: &HashMap<String, String>,
) -> &'static str {
    if let Some(suffix) = fixed_integer_expr_suffix(expr, declared) {
        return suffix;
    }
    if nominal_scalar_expr_type(expr, declared)
        .is_some_and(|ty| matches!(ty.as_str(), "Time" | "Duration" | "ByteSize"))
    {
        return "i64";
    }
    match expr {
        Expression::VariableReference(name) => declared
            .get(name)
            .map(|ty| normalize_type_token(ty))
            .and_then(|ty| match ty.as_str() {
                "i64" | "Time" | "Duration" | "ByteSize" => Some("i64"),
                "Int" => Some("int"),
                _ => None,
            })
            .unwrap_or("int"),
        Expression::Call { name, .. } if matches!(name.as_str(), "as_nanoseconds" | "as_bytes") => {
            "i64"
        }
        Expression::BinaryOp { left, right, .. } => {
            let left_suffix = integer_arithmetic_suffix(left, declared);
            if left_suffix != "int" {
                left_suffix
            } else {
                right
                    .as_deref()
                    .map(|value| integer_arithmetic_suffix(value, declared))
                    .unwrap_or("int")
            }
        }
        _ => "int",
    }
}

fn emit_wrapping_call(
    operation: &str,
    args: &[Expression],
    declared: &HashMap<String, String>,
) -> String {
    let suffix = bit_call_suffix(args, declared);
    let rendered = args
        .iter()
        .map(|argument| emit_expr(argument, declared))
        .collect::<Vec<_>>()
        .join(", ");
    format!("sk_wrap_{operation}_{suffix}({rendered})")
}

fn integer_conversion_codegen_spec(
    name: &str,
) -> Option<(&'static str, &'static str, &'static str, bool)> {
    match name {
        "as_i8" => Some(("int8_t", "INT8_MIN", "INT8_MAX", false)),
        "as_i16" => Some(("int16_t", "INT16_MIN", "INT16_MAX", false)),
        "as_i32" => Some(("int32_t", "INT32_MIN", "INT32_MAX", false)),
        "as_i64" => Some(("int64_t", "INT64_MIN", "INT64_MAX", false)),
        "as_u8" => Some(("uint8_t", "0", "UINT8_MAX", true)),
        "as_u16" => Some(("uint16_t", "0", "UINT16_MAX", true)),
        "as_u32" => Some(("uint32_t", "0", "UINT32_MAX", true)),
        "as_u64" => Some(("uint64_t", "0", "UINT64_MAX", true)),
        _ => None,
    }
}

fn float_to_integer_condition(name: &str, target_type: &str, id: usize) -> String {
    let value = format!("sk_convert_value_{id}");
    let range = match name {
        "as_i8" => format!("{value} >= -128.0 && {value} <= 127.0"),
        "as_i16" => format!("{value} >= -32768.0 && {value} <= 32767.0"),
        "as_i32" => {
            format!("{value} >= -2147483648.0 && {value} <= 2147483647.0")
        }
        "as_i64" => format!("{value} >= -9223372036854775808.0 && {value} < 9223372036854775808.0"),
        "as_u8" => format!("{value} >= 0.0 && {value} <= 255.0"),
        "as_u16" => format!("{value} >= 0.0 && {value} <= 65535.0"),
        "as_u32" => format!("{value} >= 0.0 && {value} <= 4294967295.0"),
        "as_u64" => {
            format!("{value} >= 0.0 && {value} < 18446744073709551616.0")
        }
        _ => unreachable!(),
    };
    format!("{value} == {value} && {range} && {value} == (double)({target_type}){value}")
}

fn math_call_uses_f64(args: &[Expression], declared: &HashMap<String, String>) -> bool {
    args.iter()
        .any(|arg| expr_kind(arg, declared) == ExprKind::F64)
}

fn bit_call_suffix(args: &[Expression], declared: &HashMap<String, String>) -> &'static str {
    args.iter()
        .find_map(|arg| fixed_integer_expr_suffix(arg, declared))
        .unwrap_or("i32")
}

fn vector_expr_type(expr: &Expression, declared: &HashMap<String, String>) -> Option<&'static str> {
    let from_type_name = |ty: &str| match normalize_type_token(ty).as_str() {
        "Vec2" => Some("vec2"),
        "Vec3" => Some("vec3"),
        "Vec4" => Some("vec4"),
        _ => None,
    };
    match expr {
        Expression::VariableReference(name) => declared.get(name).and_then(|ty| from_type_name(ty)),
        Expression::Index { base, .. } => {
            let Expression::VariableReference(name) = base.as_ref() else {
                return None;
            };
            declared
                .get(name)
                .and_then(|ty| list_elem_from_decl(ty))
                .and_then(from_type_name)
        }
        Expression::Call { name, args } if name == "normalize" => {
            args.first().and_then(|arg| vector_expr_type(arg, declared))
        }
        Expression::Call { name, .. } if name == "cross" => Some("vec3"),
        Expression::BinaryOp { left, right, .. } => {
            vector_expr_type(left, declared).or_else(|| {
                right
                    .as_deref()
                    .and_then(|value| vector_expr_type(value, declared))
            })
        }
        _ => None,
    }
}

fn emit_when_case_expr(
    expr: &Expression,
    nominal_type: Option<&str>,
    declared: &HashMap<String, String>,
) -> String {
    if let (Some(type_name), Expression::VariableReference(variant)) = (nominal_type, expr) {
        return format!("{}_{}", type_name, variant);
    }
    emit_expr(expr, declared)
}

fn emit_output_arg(
    expr: &Expression,
    declared: &HashMap<String, String>,
    fragment: bool,
) -> String {
    let rendered = emit_expr(expr, declared);
    let suffix = if fragment { "_part" } else { "" };
    if expr_kind(expr, declared) == ExprKind::Int
        && fixed_integer_expr_suffix(expr, declared).is_some_and(|ty| ty.starts_with('u'))
    {
        return format!("sk_output_uint{suffix}({rendered})");
    }
    match expr_kind(expr, declared) {
        ExprKind::Float | ExprKind::F64 => format!("sk_output_float{suffix}({rendered})"),
        ExprKind::Bool => format!("sk_output_bool{suffix}({rendered})"),
        ExprKind::Char => format!("sk_output_char{suffix}({rendered})"),
        ExprKind::Symbol => format!("sk_output_symbol{suffix}({rendered})"),
        ExprKind::Text => format!("sk_output_text{suffix}({rendered})"),
        ExprKind::Unknown => format!("sk_output_int{suffix}({rendered})"),
        _ => format!("sk_output_int{suffix}({rendered})"),
    }
}

fn emit_text_operand(
    expr: &Expression,
    declared: &HashMap<String, String>,
    protect: bool,
) -> String {
    let value = emit_expr(expr, declared);
    if protect {
        format!("sk_temp_read_text({value})")
    } else {
        value
    }
}

fn emit_expr(expr: &Expression, declared: &HashMap<String, String>) -> String {
    let rendered = emit_expr_raw(expr, declared);
    if expression_returns_owned_text(expr, declared)
        || matches!(expr, Expression::WaitTask { task_name, .. } if task_result_type(task_name, declared).is_some_and(is_text_type))
    {
        format!("sk_temp_text({rendered})")
    } else if expression_returns_owned_list(expr, declared) {
        let ty = match expr {
            Expression::Call { name, .. } => {
                call_return_type(name, declared).unwrap_or("Text List")
            }
            _ => unreachable!(),
        };
        format!(
            "sk_list_{}_temporary({rendered})",
            list_meta_dynamic(list_elem_from_decl(ty).unwrap()).1
        )
    } else if expression_returns_owned_struct(expr, declared) {
        let ty = match expr {
            Expression::Call { name, .. } => call_return_type(name, declared)
                .map(str::to_string)
                .or_else(|| {
                    name.split_once('.').and_then(|(receiver, _)| {
                        declared
                            .get(receiver)
                            .and_then(|ty| channel_elem_from_decl(ty))
                            .map(str::to_string)
                    })
                }),
            Expression::WaitTask { task_name, .. } => declared
                .get(task_name)
                .and_then(|ty| ty.split('@').next())
                .and_then(|ty| ty.strip_prefix("Task(")?.strip_suffix(')'))
                .map(str::to_string),
            _ => None,
        };
        if let Some(ty) = ty.and_then(|ty| owned_struct_type(&ty, declared)) {
            format!("sk_struct_{ty}_temporary({rendered})")
        } else {
            rendered
        }
    } else {
        rendered
    }
}

fn emit_contextual_expr(
    expr: &Expression,
    target: Option<&str>,
    declared: &HashMap<String, String>,
) -> String {
    if target.is_some_and(|ty| normalize_type_token(ty) == "Symbol")
        && let Expression::LiteralString(raw) = expr
    {
        let value = crate::unicode::scalar_literal(raw).expect("validated Symbol literal");
        return format!("UINT32_C({})", value.code());
    }
    emit_expr(expr, declared)
}

fn emit_expr_raw(expr: &Expression, declared: &HashMap<String, String>) -> String {
    match expr {
        Expression::LiteralInt(v) => emit_integer_literal(*v),
        Expression::LiteralFloat(v) => {
            let mut literal = v.to_string();
            if !literal.contains(['.', 'e', 'E']) {
                literal.push_str(".0");
            }
            literal
        }
        Expression::LiteralBool(v) => {
            if *v {
                "true".to_string()
            } else {
                "false".to_string()
            }
        }
        Expression::LiteralChar(value) => match value {
            '\n' => "'\\n'".to_string(),
            '\r' => "'\\r'".to_string(),
            '\t' => "'\\t'".to_string(),
            '\0' => "'\\0'".to_string(),
            '\\' => "'\\\\'".to_string(),
            '\'' => "'\\''".to_string(),
            value => format!("'{value}'"),
        },
        Expression::LiteralString(s) => s.clone(),
        Expression::LiteralDuration { nanoseconds, .. } => nanoseconds.to_string(),
        Expression::LiteralByteSize { bytes, .. } => bytes.to_string(),
        Expression::LiteralAngle { radians, .. } => format!("{radians:.9}f"),
        Expression::VariableReference(name)
            if declared
                .get(name)
                .map(|ty| ty.ends_with("@borrow"))
                .unwrap_or(false) =>
        {
            format!("(*{name})")
        }
        Expression::VariableReference(name) => match name.as_str() {
            "PI" => "((float)M_PI)".to_string(),
            "TAU" => "(2.0f * (float)M_PI)".to_string(),
            "E" => "((float)M_E)".to_string(),
            "EPSILON" => "FLT_EPSILON".to_string(),
            _ => name.clone(),
        },
        Expression::EditBorrow(name) => {
            if declared
                .get(name)
                .map(|ty| ty.ends_with("@borrow") || is_external_resource_type(ty, declared))
                .unwrap_or(false)
            {
                name.clone()
            } else {
                format!("&{name}")
            }
        }
        Expression::ViewBorrow(name) => {
            if declared
                .get(name)
                .map(|ty| ty.ends_with("@borrow") || is_external_resource_type(ty, declared))
                .unwrap_or(false)
            {
                name.clone()
            } else {
                format!("&{name}")
            }
        }
        Expression::Move(name) => {
            let resource_type = declared
                .get(name)
                .map(|ty| normalize_type_token(ty))
                .unwrap_or_default();
            match resource_type.as_str() {
                "Canvas" => format!("sk_canvas_move(&{name})"),
                "Window" => format!("sk_window_move(&{name})"),
                "File" => format!("sk_file_move(&{name})"),
                "Interrupt" => format!("sk_interrupt_move(&{name})"),
                _ if channel_elem_from_decl(&resource_type).is_some() => {
                    format!("sk_channel_move(&{name})")
                }
                _ => name.clone(),
            }
        }
        Expression::MemberAccess { base, field } => {
            if let Some(value) = input_constant_value(base, field) {
                value.to_string()
            } else if base == "my" {
                format!("my->{}", field)
            } else if declared
                .get(base)
                .is_some_and(|ty| normalize_type_token(ty) == "Window")
                && field == "input"
            {
                let receiver = if declared.get(base).is_some_and(|ty| ty.ends_with("@borrow")) {
                    base.to_string()
                } else {
                    format!("&{base}")
                };
                format!("sk_window_input({receiver})")
            } else if declared
                .get(base)
                .map(|ty| ty.ends_with("@borrow"))
                .unwrap_or(false)
            {
                format!("{}->{}", base, field)
            } else if !declared.contains_key(base)
                && base
                    .chars()
                    .next()
                    .map(|ch| ch.is_ascii_uppercase())
                    .unwrap_or(false)
            {
                format!("{}_{}", base, field)
            } else {
                format!("{}.{}", base, field)
            }
        }
        Expression::Index { base, index } => {
            let base_rendered = emit_expr(base, declared);
            let index_rendered = emit_expr(index, declared);
            if expr_kind(base, declared) == ExprKind::Text && !is_text_list_expr(base, declared) {
                if let Some((binding, owner)) = text_binding_metadata(base, declared) {
                    return format!("sk_text_binding_at({binding}, {owner}, {index_rendered})");
                }
                let text =
                    emit_text_operand(base, declared, expression_contains_call(index, |_| true));
                if matches!(base.as_ref(), Expression::Index { base: list, .. } if is_text_list_expr(list, declared))
                {
                    return format!(
                        "sk_text_argument_at({}, {index_rendered})",
                        emit_text_argument(
                            base,
                            declared,
                            expression_contains_call(index, |_| true)
                        )
                    );
                }
                return format!("sk_text_char_at({}, {})", text, index_rendered);
            }
            if let Some(element) =
                list_expression_type(base, declared).and_then(list_elem_from_decl)
                && normalize_type_token(element) == "Symbol"
            {
                let suffix = if fixed_integer_expr_suffix(index, declared)
                    .is_some_and(|ty| ty.starts_with('u'))
                {
                    "u"
                } else {
                    "s"
                };
                if matches!(base.as_ref(), Expression::VariableReference(_)) {
                    return format!(
                        "sk_symbol_list_get_{suffix}(&{base_rendered}, {index_rendered})"
                    );
                }
                return format!("sk_symbol_list_at_{suffix}({base_rendered}, {index_rendered})");
            }
            if let Expression::VariableReference(name) = base.as_ref()
                && let Some(suffix) = declared
                    .get(name)
                    .and_then(|t| list_elem_from_decl(t))
                    .map(|elem| list_meta_dynamic(elem).1)
            {
                return format!(
                    "sk_list_{}_get(&{}, {})",
                    suffix, base_rendered, index_rendered
                );
            }
            if let Some(element) =
                list_expression_type(base, declared).and_then(list_elem_from_decl)
            {
                return format!(
                    "sk_list_{}_at({base_rendered}, {index_rendered})",
                    list_meta_dynamic(element).1
                );
            }
            format!("{}.data[{}]", base_rendered, index_rendered)
        }
        Expression::Call { name, args } => {
            if name == "color" && args.len() == 4 {
                return format!(
                    "sk_color({}, {}, {}, {})",
                    emit_expr(&args[0], declared),
                    emit_expr(&args[1], declared),
                    emit_expr(&args[2], declared),
                    emit_expr(&args[3], declared)
                );
            }
            if name == "color_hex" && args.len() == 2 {
                return format!(
                    "sk_color_hex({}, {})",
                    emit_expr(&args[0], declared),
                    emit_expr(&args[1], declared)
                );
            }
            if name == "rect" && args.len() == 4 {
                return format!(
                    "sk_rect({}, {}, {}, {})",
                    emit_expr(&args[0], declared),
                    emit_expr(&args[1], declared),
                    emit_expr(&args[2], declared),
                    emit_expr(&args[3], declared)
                );
            }
            if name == "canvas" && args.len() == 2 {
                return format!(
                    "sk_canvas_create({}, {})",
                    emit_expr(&args[0], declared),
                    emit_expr(&args[1], declared)
                );
            }
            if name == "windows.open" && args.len() == 3 {
                return format!(
                    "sk_window_open({}, {}, {})",
                    emit_text_operand(
                        &args[0],
                        declared,
                        args[1..]
                            .iter()
                            .any(|arg| expression_contains_call(arg, |_| true))
                    ),
                    emit_expr(&args[1], declared),
                    emit_expr(&args[2], declared)
                );
            }
            if let Some((receiver_name, method)) = name.split_once('.')
                && let Some(receiver_type) = declared.get(receiver_name)
                && matches!(
                    normalize_type_token(receiver_type).as_str(),
                    "Input" | "MouseInput"
                )
            {
                let function = match method {
                    "key" => "sk_input_key",
                    "button" => "sk_mouse_button",
                    _ => "",
                };
                if !function.is_empty() && args.len() == 1 {
                    let receiver = if receiver_type.ends_with("@borrow") {
                        receiver_name.to_string()
                    } else {
                        format!("&{receiver_name}")
                    };
                    return format!("{function}({receiver}, {})", emit_expr(&args[0], declared));
                }
            }
            if let Some((receiver_name, method)) = name.split_once('.')
                && let Some(receiver_type) = declared.get(receiver_name)
                && matches!(
                    normalize_type_token(
                        receiver_type
                            .strip_suffix("@borrow")
                            .unwrap_or(receiver_type)
                    )
                    .as_str(),
                    "Canvas" | "Window"
                )
            {
                let receiver = if receiver_type.ends_with("@borrow") {
                    receiver_name.to_string()
                } else {
                    format!("&{receiver_name}")
                };
                if method == "text" && matches!(args.len(), 3 | 4) {
                    let position = if let Expression::StructConstruction { fields } = &args[0] {
                        emit_struct_literal(fields, Some("Vec2"), declared)
                    } else {
                        emit_expr(&args[0], declared)
                    };
                    let text = emit_canvas_text_argument(&args[1], declared);
                    let color = if let Expression::StructConstruction { fields } = &args[2] {
                        emit_struct_literal(fields, Some("Color"), declared)
                    } else {
                        emit_expr(&args[2], declared)
                    };
                    let scale = args
                        .get(3)
                        .map(|arg| emit_expr(arg, declared))
                        .unwrap_or_else(|| "1".into());
                    return format!(
                        "sk_canvas_text({receiver}, {position}, sk_canvas_text_argument({text}), {color}, {scale})"
                    );
                }
                if method == "measure_text" && matches!(args.len(), 1 | 2) {
                    let text = emit_canvas_text_argument(&args[0], declared);
                    let scale = args
                        .get(1)
                        .map(|arg| emit_expr(arg, declared))
                        .unwrap_or_else(|| "1".into());
                    return format!(
                        "sk_canvas_measure_text({receiver}, sk_canvas_text_argument({text}), {scale})"
                    );
                }
                let rendered_args = args
                    .iter()
                    .enumerate()
                    .map(|(index, arg)| {
                        let expected = match (method, index) {
                            ("pixel" | "line" | "circle" | "fill_circle", 0) | ("line", 1) => {
                                Some("Vec2")
                            }
                            ("rect" | "fill_rect", 0) => Some("Rect"),
                            ("clear", 0)
                            | ("pixel" | "rect" | "fill_rect", 1)
                            | ("line" | "circle" | "fill_circle", 2) => Some("Color"),
                            _ => None,
                        };
                        if let Expression::StructConstruction { fields } = arg {
                            emit_struct_literal(fields, expected, declared)
                        } else {
                            emit_expr(arg, declared)
                        }
                    })
                    .collect::<Vec<_>>();
                let function = match method {
                    "clear" => "sk_canvas_clear",
                    "pixel" => "sk_canvas_pixel",
                    "line" => "sk_canvas_line",
                    "rect" => "sk_canvas_rect",
                    "fill_rect" => "sk_canvas_fill_rect",
                    "circle" => "sk_canvas_circle",
                    "fill_circle" => "sk_canvas_fill_circle",
                    "checksum" => "sk_canvas_checksum",
                    "present" => "sk_window_present",
                    "is_open" => "sk_window_is_open",
                    "close" => "sk_window_close",
                    _ => "",
                };
                if !function.is_empty() {
                    if rendered_args.is_empty() {
                        return format!("{function}({receiver})");
                    }
                    return format!("{function}({}, {})", receiver, rendered_args.join(", "));
                }
            }
            if name == "interrupts.periodic" && args.len() == 1 {
                return format!("sk_interrupt_periodic({})", emit_expr(&args[0], declared));
            }
            if name == "interrupts.gpio" && args.len() == 3 {
                return format!(
                    "sk_interrupt_gpio({}, {}, {})",
                    emit_expr(&args[0], declared),
                    emit_expr(&args[1], declared),
                    emit_expr(&args[2], declared)
                );
            }
            if let Some((channel_name, method)) = name.split_once('.')
                && let Some(channel_element) = declared
                    .get(channel_name)
                    .and_then(|declared_type| channel_elem_from_decl(declared_type))
            {
                let suffix = channel_type_suffix(channel_element);
                if method == "send" && args.len() == 1 {
                    return format!(
                        "(sk_channel_send_or_panic_{}({}, {}), 0)",
                        suffix,
                        channel_name,
                        emit_contextual_expr(&args[0], Some(channel_element), declared)
                    );
                }
                if method == "try_send" && args.len() == 1 {
                    return format!(
                        "sk_channel_try_send_{}({}, {})",
                        suffix,
                        channel_name,
                        emit_contextual_expr(&args[0], Some(channel_element), declared)
                    );
                }
                if method == "receive" && args.is_empty() {
                    return format!("sk_channel_receive_{}({})", suffix, channel_name);
                }
                if method == "close" && args.is_empty() {
                    return format!("(sk_channel_close({}) ? 0 : 1)", channel_name);
                }
            }
            if let Some(builtin) = builtin_from_name(name) {
                let protect_text_arguments = args
                    .iter()
                    .any(|arg| expression_contains_call(arg, |_| true));
                match builtin {
                    Builtin::Len | Builtin::ByteLen if args.len() == 1 => {
                        let arg_rendered = emit_expr(&args[0], declared);
                        if is_text_expr(&args[0], declared)
                            || expr_kind(&args[0], declared) == ExprKind::Text
                        {
                            if let Some((_, owner)) = text_binding_metadata(&args[0], declared) {
                                return format!("((int64_t)({owner})->length)");
                            }
                            if matches!(&args[0], Expression::Index { base, .. } if is_text_list_expr(base, declared))
                            {
                                return format!(
                                    "((int64_t)({}).length)",
                                    emit_text_argument(&args[0], declared, false)
                                );
                            }
                            return format!("sk_text_length({arg_rendered})");
                        }
                        return format!("((int64_t){}.len)", arg_rendered);
                    }
                    Builtin::Contains if args.len() == 2 => {
                        let hay = emit_text_operand(&args[0], declared, protect_text_arguments);
                        let needle = emit_text_operand(&args[1], declared, protect_text_arguments);
                        return format!("sk_text_contains({hay}, {needle})");
                    }
                    Builtin::Find if args.len() == 2 => {
                        let hay = emit_text_operand(&args[0], declared, protect_text_arguments);
                        let needle = emit_text_operand(&args[1], declared, protect_text_arguments);
                        return format!("sk_text_find({}, {})", hay, needle);
                    }
                    Builtin::Slice if args.len() == 3 => {
                        let start = emit_expr(&args[1], declared);
                        let end = emit_expr(&args[2], declared);
                        if let Some((binding, owner)) = text_binding_metadata(&args[0], declared) {
                            return format!(
                                "sk_text_binding_slice({binding}, {owner}, {start}, {end})"
                            );
                        }
                        if matches!(&args[0], Expression::Index { base, .. } if is_text_list_expr(base, declared))
                        {
                            return format!(
                                "sk_text_argument_slice({}, {start}, {end})",
                                emit_text_argument(&args[0], declared, protect_text_arguments)
                            );
                        }
                        let text = emit_text_operand(&args[0], declared, protect_text_arguments);
                        return format!("sk_text_slice({}, {}, {})", text, start, end);
                    }
                    Builtin::Concat if args.len() == 2 => {
                        let a = emit_text_argument(&args[0], declared, protect_text_arguments);
                        let b = emit_text_argument(&args[1], declared, protect_text_arguments);
                        return format!("sk_text_argument_concat({a}, {b})");
                    }
                    Builtin::FsList if args.len() == 1 => {
                        let path = emit_expr(&args[0], declared);
                        return format!("sk_fs_list({})", path);
                    }
                    Builtin::FsIsDir if args.len() == 1 => {
                        let path = emit_expr(&args[0], declared);
                        return format!("sk_fs_is_dir({})", path);
                    }
                    Builtin::FsJoin if args.len() == 2 => {
                        let a = emit_text_argument(&args[0], declared, protect_text_arguments);
                        let b = emit_text_argument(&args[1], declared, protect_text_arguments);
                        return format!("sk_fs_argument_join({a}, {b})");
                    }
                    Builtin::Args if args.is_empty() => {
                        return "sk_args(sk_process_argc, sk_process_argv)".to_string();
                    }
                    Builtin::Output if !args.is_empty() => {
                        if args.len() == 1 {
                            return emit_output_arg(&args[0], declared, false);
                        }
                        let mut parts = args
                            .iter()
                            .map(|arg| emit_output_arg(arg, declared, true))
                            .collect::<Vec<_>>();
                        parts.push("sk_output_end()".to_string());
                        return format!("({})", parts.join(", "));
                    }
                    Builtin::Input if args.len() == 1 => {
                        let prompt = emit_expr(&args[0], declared);
                        return format!("sk_input({})", prompt);
                    }
                    Builtin::Read if args.len() == 1 => {
                        let path = emit_expr(&args[0], declared);
                        return format!("sk_read_file({})", path);
                    }
                    Builtin::Write if args.len() == 2 => {
                        let path = emit_text_operand(&args[0], declared, protect_text_arguments);
                        let data = emit_text_operand(&args[1], declared, protect_text_arguments);
                        return format!("sk_write_file({}, {})", path, data);
                    }
                    Builtin::Now if args.is_empty() => {
                        return "sk_time_now()".to_string();
                    }
                    Builtin::Elapsed if args.len() == 1 => {
                        let started_at = emit_expr(&args[0], declared);
                        return format!("sk_time_elapsed({})", started_at);
                    }
                    Builtin::Sleep | Builtin::Delay if args.len() == 1 => {
                        let duration = emit_expr(&args[0], declared);
                        return format!("sk_time_sleep({})", duration);
                    }
                    Builtin::AsNanoseconds | Builtin::AsBytes if args.len() == 1 => {
                        return emit_expr(&args[0], declared);
                    }
                    Builtin::AsF64 if args.len() == 1 => {
                        return format!("((double)({}))", emit_expr(&args[0], declared));
                    }
                    Builtin::WrappingAdd | Builtin::WrappingSub | Builtin::WrappingMul
                        if args.len() == 2 =>
                    {
                        let operation = match builtin {
                            Builtin::WrappingAdd => "add",
                            Builtin::WrappingSub => "sub",
                            Builtin::WrappingMul => "mul",
                            _ => unreachable!(),
                        };
                        return emit_wrapping_call(operation, args, declared);
                    }
                    Builtin::WrappingNeg if args.len() == 1 => {
                        return emit_wrapping_call("neg", args, declared);
                    }
                    Builtin::BitAnd | Builtin::BitOr | Builtin::BitXor if args.len() == 2 => {
                        let operation = match builtin {
                            Builtin::BitAnd => "and",
                            Builtin::BitOr => "or",
                            Builtin::BitXor => "xor",
                            _ => unreachable!(),
                        };
                        let suffix = bit_call_suffix(args, declared);
                        return format!(
                            "sk_bit_{operation}_{suffix}({}, {})",
                            emit_expr(&args[0], declared),
                            emit_expr(&args[1], declared)
                        );
                    }
                    Builtin::BitNot if args.len() == 1 => {
                        let suffix = bit_call_suffix(args, declared);
                        return format!("sk_bit_not_{suffix}({})", emit_expr(&args[0], declared));
                    }
                    Builtin::BitShiftLeft
                    | Builtin::BitShiftRight
                    | Builtin::BitIsSet
                    | Builtin::BitSet
                    | Builtin::BitClear
                    | Builtin::BitToggle
                        if args.len() == 2 =>
                    {
                        let operation = match builtin {
                            Builtin::BitShiftLeft => "shift_left",
                            Builtin::BitShiftRight => "shift_right",
                            Builtin::BitIsSet => "is_set",
                            Builtin::BitSet => "set",
                            Builtin::BitClear => "clear",
                            Builtin::BitToggle => "toggle",
                            _ => unreachable!(),
                        };
                        let suffix = bit_call_suffix(args, declared);
                        return format!(
                            "sk_bit_{operation}_{suffix}({}, {})",
                            emit_expr(&args[0], declared),
                            emit_expr(&args[1], declared)
                        );
                    }
                    Builtin::BitWrite if args.len() == 3 => {
                        let suffix = bit_call_suffix(args, declared);
                        return format!(
                            "sk_bit_write_{suffix}({}, {}, {})",
                            emit_expr(&args[0], declared),
                            emit_expr(&args[1], declared),
                            emit_expr(&args[2], declared)
                        );
                    }
                    Builtin::Abs if args.len() == 1 => {
                        let a = emit_expr(&args[0], declared);
                        return match expr_kind(&args[0], declared) {
                            ExprKind::Int => format!(
                                "sk_num_abs_{}({a})",
                                integer_arithmetic_suffix(&args[0], declared)
                            ),
                            ExprKind::F64 => format!("fabs({})", a),
                            _ => format!("fabsf({})", a),
                        };
                    }
                    Builtin::Min if args.len() == 2 => {
                        let a = emit_expr(&args[0], declared);
                        let b = emit_expr(&args[1], declared);
                        let suffix = if args
                            .iter()
                            .all(|arg| expr_kind(arg, declared) == ExprKind::Int)
                        {
                            "int"
                        } else if math_call_uses_f64(args, declared) {
                            "f64"
                        } else {
                            "float"
                        };
                        return format!("sk_math_min_{suffix}({a}, {b})");
                    }
                    Builtin::Max if args.len() == 2 => {
                        let a = emit_expr(&args[0], declared);
                        let b = emit_expr(&args[1], declared);
                        let suffix = if args
                            .iter()
                            .all(|arg| expr_kind(arg, declared) == ExprKind::Int)
                        {
                            "int"
                        } else if math_call_uses_f64(args, declared) {
                            "f64"
                        } else {
                            "float"
                        };
                        return format!("sk_math_max_{suffix}({a}, {b})");
                    }
                    Builtin::Clamp if args.len() == 3 => {
                        let x = emit_expr(&args[0], declared);
                        let lo = emit_expr(&args[1], declared);
                        let hi = emit_expr(&args[2], declared);
                        let suffix = if args
                            .iter()
                            .all(|arg| expr_kind(arg, declared) == ExprKind::Int)
                        {
                            "int"
                        } else if math_call_uses_f64(args, declared) {
                            "f64"
                        } else {
                            "float"
                        };
                        return format!("sk_math_clamp_{suffix}({x}, {lo}, {hi})");
                    }
                    Builtin::Floor if args.len() == 1 => {
                        let a = emit_expr(&args[0], declared);
                        return if math_call_uses_f64(args, declared) {
                            format!("floor({})", a)
                        } else {
                            format!("floorf({})", a)
                        };
                    }
                    Builtin::Ceil if args.len() == 1 => {
                        let a = emit_expr(&args[0], declared);
                        return if math_call_uses_f64(args, declared) {
                            format!("ceil({})", a)
                        } else {
                            format!("ceilf({})", a)
                        };
                    }
                    Builtin::Round if args.len() == 1 => {
                        let a = emit_expr(&args[0], declared);
                        return if math_call_uses_f64(args, declared) {
                            format!("round({})", a)
                        } else {
                            format!("roundf({})", a)
                        };
                    }
                    Builtin::Sign if args.len() == 1 => {
                        let a = emit_expr(&args[0], declared);
                        let suffix = if expr_kind(&args[0], declared) == ExprKind::Int {
                            "int"
                        } else if math_call_uses_f64(args, declared) {
                            "f64"
                        } else {
                            "float"
                        };
                        return format!("sk_math_sign_{suffix}({a})");
                    }
                    Builtin::Trunc if args.len() == 1 => {
                        let name = if math_call_uses_f64(args, declared) {
                            "trunc"
                        } else {
                            "truncf"
                        };
                        return format!("{name}({})", emit_expr(&args[0], declared));
                    }
                    Builtin::Fract if args.len() == 1 => {
                        let suffix = if math_call_uses_f64(args, declared) {
                            "f64"
                        } else {
                            "float"
                        };
                        return format!(
                            "sk_math_fract_{suffix}({})",
                            emit_expr(&args[0], declared)
                        );
                    }
                    Builtin::Lerp if args.len() == 3 => {
                        let rendered = args
                            .iter()
                            .map(|arg| emit_expr(arg, declared))
                            .collect::<Vec<_>>();
                        return format!(
                            "sk_math_lerp_{}({}, {}, {})",
                            if math_call_uses_f64(args, declared) {
                                "f64"
                            } else {
                                "float"
                            },
                            rendered[0],
                            rendered[1],
                            rendered[2]
                        );
                    }
                    Builtin::InverseLerp if args.len() == 3 => {
                        let rendered = args
                            .iter()
                            .map(|arg| emit_expr(arg, declared))
                            .collect::<Vec<_>>();
                        return format!(
                            "sk_math_inverse_lerp_{}({}, {}, {})",
                            if math_call_uses_f64(args, declared) {
                                "f64"
                            } else {
                                "float"
                            },
                            rendered[0],
                            rendered[1],
                            rendered[2]
                        );
                    }
                    Builtin::Remap if args.len() == 5 => {
                        let rendered = args
                            .iter()
                            .map(|arg| emit_expr(arg, declared))
                            .collect::<Vec<_>>();
                        return format!(
                            "sk_math_remap_{}({}, {}, {}, {}, {})",
                            if math_call_uses_f64(args, declared) {
                                "f64"
                            } else {
                                "float"
                            },
                            rendered[0],
                            rendered[1],
                            rendered[2],
                            rendered[3],
                            rendered[4]
                        );
                    }
                    Builtin::Smoothstep if args.len() == 3 => {
                        let rendered = args
                            .iter()
                            .map(|arg| emit_expr(arg, declared))
                            .collect::<Vec<_>>();
                        return format!(
                            "sk_math_smoothstep_{}({}, {}, {})",
                            if math_call_uses_f64(args, declared) {
                                "f64"
                            } else {
                                "float"
                            },
                            rendered[0],
                            rendered[1],
                            rendered[2]
                        );
                    }
                    Builtin::Sin if args.len() == 1 => {
                        let a = emit_expr(&args[0], declared);
                        return format!("sinf({})", a);
                    }
                    Builtin::Cos if args.len() == 1 => {
                        let a = emit_expr(&args[0], declared);
                        return format!("cosf({})", a);
                    }
                    Builtin::Tan if args.len() == 1 => {
                        return format!("tanf({})", emit_expr(&args[0], declared));
                    }
                    Builtin::Asin if args.len() == 1 => {
                        return format!("asinf({})", emit_expr(&args[0], declared));
                    }
                    Builtin::Acos if args.len() == 1 => {
                        return format!("acosf({})", emit_expr(&args[0], declared));
                    }
                    Builtin::Atan if args.len() == 1 => {
                        return format!("atanf({})", emit_expr(&args[0], declared));
                    }
                    Builtin::Atan2 if args.len() == 2 => {
                        let y = emit_expr(&args[0], declared);
                        let x = emit_expr(&args[1], declared);
                        return format!("atan2f({}, {})", y, x);
                    }
                    Builtin::NormalizeAngle if args.len() == 1 => {
                        return format!(
                            "sk_math_normalize_angle({})",
                            emit_expr(&args[0], declared)
                        );
                    }
                    Builtin::Sqrt if args.len() == 1 => {
                        let a = emit_expr(&args[0], declared);
                        return if math_call_uses_f64(args, declared) {
                            format!("sqrt({})", a)
                        } else {
                            format!("sqrtf({})", a)
                        };
                    }
                    Builtin::Root if args.len() == 2 => {
                        let a = emit_expr(&args[0], declared);
                        let n = emit_expr(&args[1], declared);
                        return if math_call_uses_f64(args, declared) {
                            format!("pow({}, (1.0 / {}))", a, n)
                        } else {
                            format!("powf({}, (1.0f / {}))", a, n)
                        };
                    }
                    Builtin::IsNan | Builtin::IsFinite | Builtin::IsInfinite if args.len() == 1 => {
                        let function = match builtin {
                            Builtin::IsNan => "isnan",
                            Builtin::IsFinite => "isfinite",
                            Builtin::IsInfinite => "isinf",
                            _ => unreachable!(),
                        };
                        let mut argument = emit_expr(&args[0], declared);
                        // C classification macros require a floating operand even for numeric Int inputs.
                        if expr_kind(&args[0], declared) == ExprKind::Int {
                            argument = format!("(double)({argument})");
                        }
                        return format!("{function}({argument})");
                    }
                    Builtin::DegToRad if args.len() == 1 => {
                        let a = emit_expr(&args[0], declared);
                        return format!("(({} * (float)M_PI) / 180.0f)", a);
                    }
                    Builtin::RadToDeg if args.len() == 1 => {
                        let a = emit_expr(&args[0], declared);
                        return format!("(({} * 180.0f) / (float)M_PI)", a);
                    }
                    Builtin::AsRadians if args.len() == 1 => {
                        return emit_expr(&args[0], declared);
                    }
                    Builtin::Dot | Builtin::Distance | Builtin::DistanceSq if args.len() == 2 => {
                        if let Some(vector) = vector_expr_type(&args[0], declared) {
                            let a = emit_expr(&args[0], declared);
                            let b = emit_expr(&args[1], declared);
                            let operation = match builtin {
                                Builtin::Dot => "dot",
                                Builtin::Distance => "distance",
                                Builtin::DistanceSq => "distance_sq",
                                _ => unreachable!(),
                            };
                            return format!("sk_{vector}_{operation}({a}, {b})");
                        }
                    }
                    Builtin::Length | Builtin::LengthSq | Builtin::Normalize if args.len() == 1 => {
                        if let Some(vector) = vector_expr_type(&args[0], declared) {
                            let value = emit_expr(&args[0], declared);
                            let operation = match builtin {
                                Builtin::Length => "length",
                                Builtin::LengthSq => "length_sq",
                                Builtin::Normalize => "normalize",
                                _ => unreachable!(),
                            };
                            return format!("sk_{vector}_{operation}({value})");
                        }
                    }
                    Builtin::Cross if args.len() == 2 => {
                        let a = emit_expr(&args[0], declared);
                        let b = emit_expr(&args[1], declared);
                        return format!("sk_vec3_cross({a}, {b})");
                    }
                    _ => {}
                }
            }
            if let Some((obj, method)) = name.split_once(".")
                && let Some(obj_ty) = declared.get(obj)
                && let obj_ty_norm = normalize_type_token(obj_ty)
                && !matches!(
                    obj_ty_norm.as_str(),
                    "Int"
                        | "i8"
                        | "i16"
                        | "i32"
                        | "i64"
                        | "u8"
                        | "u16"
                        | "u32"
                        | "u64"
                        | "Float"
                        | "f32"
                        | "f64"
                        | "bool"
                        | "Bool"
                        | "char"
                        | "Char"
                        | "Text"
                        | "Path"
                )
                && !obj_ty_norm.ends_with(" List")
            {
                let mut rendered: Vec<String> = Vec::new();
                rendered.push(emit_binding_address(obj, declared));
                rendered.extend(emit_call_arguments(name, args, declared));
                return format!("{}_{}({})", obj_ty_norm, method, rendered.join(", "));
            }
            if let Some((base, method)) = name.split_once(".")
                && !declared.contains_key(base)
            {
                let rendered = emit_call_arguments(name, args, declared);
                return format!(
                    "{}({})",
                    call_function_name(method, declared),
                    rendered.join(", ")
                );
            }
            let rendered = emit_call_arguments(name, args, declared);
            format!(
                "{}({})",
                call_function_name(name, declared),
                rendered.join(", ")
            )
        }
        Expression::Stopping => "sk_task_is_stopping()".to_string(),
        Expression::TimedOut => "sk_operation_timed_out()".to_string(),
        Expression::WaitTask {
            task_name,
            timeout: None,
        } => declared
            .get(task_name)
            .and_then(|task_type| task_type.split_once('@'))
            .map(|(_, call_name)| format!("sk_task_await_result_{call_name}(&{task_name})"))
            .unwrap_or_else(|| "0".to_string()),
        Expression::RunTask { .. } | Expression::WaitTask { .. } => "0".to_string(),
        Expression::BinaryOp { op, left, right } => {
            if op == "neg" {
                if let Some(value) = signed_integer_literal(expr) {
                    return emit_integer_literal(value);
                }
                let operand = right.as_deref().unwrap_or(left);
                if let Some(vector) = vector_expr_type(operand, declared) {
                    return format!("sk_{vector}_neg({})", emit_expr(operand, declared));
                }
                let rendered = emit_expr(operand, declared);
                if expr_kind(operand, declared) == ExprKind::Int {
                    let suffix = integer_arithmetic_suffix(operand, declared);
                    return format!("sk_num_neg_{suffix}({rendered})");
                }
                return format!("(-{rendered})");
            }
            if op == "not" {
                if let Some(r) = right {
                    return format!("(!{})", emit_expr(r, declared));
                }
                return format!("(!{})", emit_expr(left, declared));
            }
            let l = emit_expr(left, declared);
            if let Some(r) = right {
                if expr_kind(left, declared) == ExprKind::Symbol
                    || expr_kind(r, declared) == ExprKind::Symbol
                {
                    return format!(
                        "({} {op} {})",
                        emit_contextual_expr(left, Some("Symbol"), declared),
                        emit_contextual_expr(r, Some("Symbol"), declared)
                    );
                }
                let rr = emit_expr(r, declared);
                let left_vector = vector_expr_type(left, declared);
                let right_vector = vector_expr_type(r, declared);
                if let Some(vector) = left_vector.or(right_vector) {
                    return match (op.as_str(), left_vector, right_vector) {
                        ("+", Some(_), Some(_)) => format!("sk_{vector}_add({l}, {rr})"),
                        ("-", Some(_), Some(_)) => format!("sk_{vector}_sub({l}, {rr})"),
                        ("*", Some(_), None) => format!("sk_{vector}_scale({l}, {rr})"),
                        ("*", None, Some(_)) => format!("sk_{vector}_scale({rr}, {l})"),
                        ("/", Some(_), None) => format!("sk_{vector}_div({l}, {rr})"),
                        _ => format!("({l} /* unsupported vector operator {op} */ {rr})"),
                    };
                }
                if (op == "==" || op == "!=")
                    && is_text_expr(left, declared)
                    && is_text_expr(r, declared)
                {
                    let protect = expression_contains_call(left, |_| true)
                        || expression_contains_call(r, |_| true);
                    let l = emit_text_operand(left, declared, protect);
                    let rr = emit_text_operand(r, declared, protect);
                    if matches!(left.as_ref(), Expression::Index { .. })
                        || matches!(r.as_ref(), Expression::Index { .. })
                    {
                        let comparison = format!("sk_text_equal({l}, {rr})");
                        return if op == "==" {
                            comparison
                        } else {
                            format!("(!{comparison})")
                        };
                    }
                    if op == "==" {
                        return format!("(strcmp({}, {}) == 0)", l, rr);
                    }
                    return format!("(strcmp({}, {}) != 0)", l, rr);
                }
                if op == "/" {
                    let left_nominal = nominal_scalar_expr_type(left, declared);
                    let right_nominal = nominal_scalar_expr_type(r, declared);
                    if left_nominal == right_nominal
                        && matches!(left_nominal.as_deref(), Some("Duration" | "ByteSize"))
                    {
                        return format!("(((float)({l})) / ((float)({rr})))");
                    }
                }
                if matches!(
                    op.as_str(),
                    "+" | "-" | "*" | "/" | "div" | "mod" | "%" | "^"
                ) && expr_kind(left, declared) == ExprKind::Int
                    && expr_kind(r, declared) == ExprKind::Int
                {
                    let left_suffix = integer_arithmetic_suffix(left, declared);
                    let right_suffix = integer_arithmetic_suffix(r, declared);
                    let suffix = if left_suffix != "int" {
                        left_suffix
                    } else {
                        right_suffix
                    };
                    let operation = match op.as_str() {
                        "+" => "add",
                        "-" => "sub",
                        "*" => "mul",
                        "/" | "div" => "div",
                        "mod" | "%" => "mod",
                        "^" => "pow",
                        _ => unreachable!(),
                    };
                    return format!("sk_num_{operation}_{suffix}({l}, {rr})");
                }
                if op == "^" {
                    if expr_kind(left, declared) == ExprKind::F64
                        || expr_kind(r, declared) == ExprKind::F64
                    {
                        return format!("pow({}, {})", l, rr);
                    }
                    return format!("powf({}, {})", l, rr);
                }
                let c_op = match op.as_str() {
                    "and" => "&&",
                    "or" => "||",
                    "xor" => "^",
                    "div" => "/",
                    "mod" => "%",
                    other => other,
                };
                format!("({} {} {})", l, c_op, rr)
            } else {
                format!("({})", l)
            }
        }
        Expression::StructConstruction { fields } => emit_struct_literal(fields, None, declared),
        Expression::ListLiteral(_) => "0 /* TODO(v1): list literal */".to_string(),
    }
}

fn input_constant_value(base: &str, field: &str) -> Option<i64> {
    if base == "MouseButton" {
        return match field {
            "Left" => Some(0),
            "Middle" => Some(1),
            "Right" => Some(2),
            _ => None,
        };
    }
    if base != "Key" {
        return None;
    }
    if field.len() == 1 && field.as_bytes()[0].is_ascii_uppercase() {
        return Some(i64::from(field.as_bytes()[0]));
    }
    if let Some(digit) = field.strip_prefix("Digit")
        && digit.len() == 1
        && digit.as_bytes()[0].is_ascii_digit()
    {
        return Some(i64::from(digit.as_bytes()[0]));
    }
    if let Some(number) = field.strip_prefix('F').and_then(|n| n.parse::<i64>().ok())
        && (1..=12).contains(&number)
    {
        return Some(0x6f + number);
    }
    match field {
        "Space" => Some(0x20),
        "Escape" => Some(0x1b),
        "Enter" => Some(0x0d),
        "Tab" => Some(0x09),
        "Backspace" => Some(0x08),
        "Left" => Some(0x25),
        "Up" => Some(0x26),
        "Right" => Some(0x27),
        "Down" => Some(0x28),
        "Shift" => Some(0x10),
        "Control" => Some(0x11),
        "Alt" => Some(0x12),
        _ => None,
    }
}

fn expression_uses_numeric_runtime(expr: &Expression) -> bool {
    match expr {
        Expression::BinaryOp { op, left, right } => {
            matches!(
                op.as_str(),
                "+" | "-" | "*" | "/" | "div" | "mod" | "%" | "^" | "neg"
            ) || expression_uses_numeric_runtime(left)
                || right
                    .as_deref()
                    .map(expression_uses_numeric_runtime)
                    .unwrap_or(false)
        }
        Expression::Call { name, args } => {
            name == "abs" || args.iter().any(expression_uses_numeric_runtime)
        }
        Expression::Index { base, index } => {
            expression_uses_numeric_runtime(base) || expression_uses_numeric_runtime(index)
        }
        Expression::ListLiteral(items) => items.iter().any(expression_uses_numeric_runtime),
        Expression::StructConstruction { fields } => fields
            .values()
            .any(|value| expression_uses_numeric_runtime(value)),
        _ => false,
    }
}

fn stmt_uses_numeric_runtime(stmt: &Statement) -> bool {
    if matches!(stmt, Statement::IncDec { .. })
        || stmt_uses_expression(stmt, expression_uses_numeric_runtime)
    {
        return true;
    }
    let block_contains =
        |block: &BlockStatement| block.statements.iter().any(stmt_uses_numeric_runtime);
    match stmt {
        Statement::MemoryDecl { on_error, .. } => {
            on_error.as_deref().map(block_contains).unwrap_or(false)
        }
        Statement::IfStatement {
            then_block,
            else_block,
            ..
        } => {
            block_contains(then_block) || else_block.as_deref().map(block_contains).unwrap_or(false)
        }
        Statement::ForLoop { body, .. }
        | Statement::WhileLoop { body, .. }
        | Statement::LoopStatement { body, .. }
        | Statement::OnBlock { body, .. } => block_contains(body),
        Statement::WhenBlock {
            cases, else_block, ..
        } => {
            cases.iter().any(|(_, block)| block_contains(block))
                || else_block.as_deref().map(block_contains).unwrap_or(false)
        }
        Statement::DangerAssignOnError { on_error, .. }
        | Statement::DangerCallOnError { on_error, .. }
        | Statement::ListPopOnError { on_error, .. } => block_contains(on_error),
        Statement::PlaceIn { body, on_error, .. } => {
            block_contains(body) || on_error.as_deref().map(block_contains).unwrap_or(false)
        }
        Statement::FunctionDef { body, .. } => block_contains(body),
        Statement::StructDecl { methods, .. } => {
            methods.iter().any(|method| block_contains(&method.body))
        }
        Statement::BlockStatement { statements, .. }
        | Statement::OnErrorBlock { statements, .. } => {
            statements.iter().any(stmt_uses_numeric_runtime)
        }
        _ => false,
    }
}

fn program_uses_numeric_runtime(program: &Program) -> bool {
    program.statements.iter().any(stmt_uses_numeric_runtime)
}

fn expression_uses_math_call(expr: &Expression) -> bool {
    match expr {
        Expression::VariableReference(name) => {
            matches!(name.as_str(), "PI" | "TAU" | "E" | "EPSILON")
        }
        Expression::Call { name, args } => {
            matches!(
                name.as_str(),
                "abs"
                    | "min"
                    | "max"
                    | "clamp"
                    | "floor"
                    | "ceil"
                    | "round"
                    | "sign"
                    | "trunc"
                    | "fract"
                    | "lerp"
                    | "inverse_lerp"
                    | "remap"
                    | "smoothstep"
                    | "sin"
                    | "cos"
                    | "tan"
                    | "asin"
                    | "acos"
                    | "atan"
                    | "atan2"
                    | "normalize_angle"
                    | "sqrt"
                    | "root"
                    | "is_nan"
                    | "is_finite"
                    | "is_infinite"
                    | "deg_to_rad"
                    | "rad_to_deg"
                    | "as_radians"
                    | "dot"
                    | "length"
                    | "length_sq"
                    | "normalize"
                    | "distance"
                    | "distance_sq"
                    | "cross"
            ) || args.iter().any(expression_uses_math_call)
        }
        Expression::BinaryOp { op, left, right } => {
            op == "^"
                || expression_uses_math_call(left)
                || right
                    .as_ref()
                    .map(|r| expression_uses_math_call(r))
                    .unwrap_or(false)
        }
        Expression::Index { base, index } => {
            expression_uses_math_call(base) || expression_uses_math_call(index)
        }
        Expression::ListLiteral(items) => items.iter().any(expression_uses_math_call),
        Expression::StructConstruction { fields } => {
            fields.values().any(|v| expression_uses_math_call(v))
        }
        _ => false,
    }
}

fn expression_uses_esp_unsupported_io(expr: &Expression) -> bool {
    match expr {
        Expression::Call { name, args } => {
            matches!(
                name.as_str(),
                "args" | "input" | "read" | "write" | "fs.open" | "fs.list" | "fs.is_dir"
            ) || args.iter().any(expression_uses_esp_unsupported_io)
        }
        Expression::BinaryOp { left, right, .. } => {
            expression_uses_esp_unsupported_io(left)
                || right
                    .as_deref()
                    .map(expression_uses_esp_unsupported_io)
                    .unwrap_or(false)
        }
        Expression::Index { base, index } => {
            expression_uses_esp_unsupported_io(base) || expression_uses_esp_unsupported_io(index)
        }
        Expression::ListLiteral(items) => items.iter().any(expression_uses_esp_unsupported_io),
        Expression::StructConstruction { fields } => fields
            .values()
            .any(|value| expression_uses_esp_unsupported_io(value)),
        Expression::RunTask { args, .. } => args.iter().any(expression_uses_esp_unsupported_io),
        _ => false,
    }
}

fn stmt_uses_expression(stmt: &Statement, expression_matches: fn(&Expression) -> bool) -> bool {
    match stmt {
        Statement::VarDecl {
            value, on_error, ..
        } => {
            expression_matches(value)
                || on_error.as_deref().is_some_and(|block| {
                    block
                        .statements
                        .iter()
                        .any(|stmt| stmt_uses_expression(stmt, expression_matches))
                })
        }
        Statement::IndexAssignment { index, value, .. } => {
            expression_matches(index) || expression_matches(value)
        }
        Statement::Assignment { value, .. }
        | Statement::ExpressionStatement { expr: value, .. } => expression_matches(value),
        Statement::ReturnStatement { value, .. } => value
            .as_ref()
            .map(|expr| expression_matches(expr))
            .unwrap_or(false),
        Statement::FieldAssignment { value, .. } => expression_matches(value),
        Statement::IfStatement {
            condition,
            then_block,
            else_block,
            ..
        } => {
            expression_matches(condition)
                || then_block
                    .statements
                    .iter()
                    .any(|stmt| stmt_uses_expression(stmt, expression_matches))
                || else_block
                    .as_ref()
                    .map(|b| {
                        b.statements
                            .iter()
                            .any(|stmt| stmt_uses_expression(stmt, expression_matches))
                    })
                    .unwrap_or(false)
        }
        Statement::WhileLoop {
            condition, body, ..
        } => {
            expression_matches(condition)
                || body
                    .statements
                    .iter()
                    .any(|stmt| stmt_uses_expression(stmt, expression_matches))
        }
        Statement::LoopStatement { body, .. } => body
            .statements
            .iter()
            .any(|stmt| stmt_uses_expression(stmt, expression_matches)),
        Statement::OnBlock { body, .. } => body
            .statements
            .iter()
            .any(|stmt| stmt_uses_expression(stmt, expression_matches)),
        Statement::ForLoop {
            initialization,
            condition,
            update,
            body,
            ..
        } => {
            initialization
                .as_ref()
                .map(|expr| expression_matches(expr))
                .unwrap_or(false)
                || condition
                    .as_ref()
                    .map(|expr| expression_matches(expr))
                    .unwrap_or(false)
                || update
                    .as_ref()
                    .map(|expr| expression_matches(expr))
                    .unwrap_or(false)
                || body
                    .statements
                    .iter()
                    .any(|stmt| stmt_uses_expression(stmt, expression_matches))
        }
        Statement::WhenBlock {
            when_expression,
            cases,
            else_block,
            ..
        } => {
            expression_matches(when_expression)
                || cases.iter().any(|(exprs, block)| {
                    exprs.iter().any(expression_matches)
                        || block
                            .statements
                            .iter()
                            .any(|stmt| stmt_uses_expression(stmt, expression_matches))
                })
                || else_block
                    .as_ref()
                    .map(|b| {
                        b.statements
                            .iter()
                            .any(|stmt| stmt_uses_expression(stmt, expression_matches))
                    })
                    .unwrap_or(false)
        }
        Statement::DangerAssignOnError { args, on_error, .. }
        | Statement::DangerCallOnError { args, on_error, .. } => {
            args.iter().any(expression_matches)
                || on_error
                    .statements
                    .iter()
                    .any(|stmt| stmt_uses_expression(stmt, expression_matches))
        }
        Statement::ListPush { value, .. } => expression_matches(value),
        Statement::ListPopOnError { on_error, .. } => on_error
            .statements
            .iter()
            .any(|stmt| stmt_uses_expression(stmt, expression_matches)),
        Statement::PlaceIn { body, on_error, .. } => {
            body.statements
                .iter()
                .any(|stmt| stmt_uses_expression(stmt, expression_matches))
                || on_error.as_ref().is_some_and(|block| {
                    block
                        .statements
                        .iter()
                        .any(|stmt| stmt_uses_expression(stmt, expression_matches))
                })
        }
        Statement::MemoryDecl { on_error, .. } => on_error.as_ref().is_some_and(|block| {
            block
                .statements
                .iter()
                .any(|stmt| stmt_uses_expression(stmt, expression_matches))
        }),
        Statement::FunctionDef { body, .. } => body
            .statements
            .iter()
            .any(|stmt| stmt_uses_expression(stmt, expression_matches)),
        Statement::StructDecl { methods, .. } => methods.iter().any(|m| {
            m.body
                .statements
                .iter()
                .any(|stmt| stmt_uses_expression(stmt, expression_matches))
        }),
        Statement::BlockStatement { statements, .. }
        | Statement::OnErrorBlock { statements, .. } => statements
            .iter()
            .any(|stmt| stmt_uses_expression(stmt, expression_matches)),
        _ => false,
    }
}

fn stmt_uses_math(stmt: &Statement) -> bool {
    stmt_uses_expression(stmt, expression_uses_math_call)
}

fn program_uses_math_runtime(program: &Program) -> bool {
    program.statements.iter().any(stmt_uses_math)
}

fn expression_uses_bit_call(expr: &Expression) -> bool {
    match expr {
        Expression::Call { name, args } => {
            name.starts_with("bit_") || args.iter().any(expression_uses_bit_call)
        }
        Expression::BinaryOp { left, right, .. } => {
            expression_uses_bit_call(left)
                || right
                    .as_deref()
                    .map(expression_uses_bit_call)
                    .unwrap_or(false)
        }
        Expression::Index { base, index } => {
            expression_uses_bit_call(base) || expression_uses_bit_call(index)
        }
        Expression::ListLiteral(items) => items.iter().any(expression_uses_bit_call),
        Expression::StructConstruction { fields } => {
            fields.values().any(|value| expression_uses_bit_call(value))
        }
        _ => false,
    }
}

fn program_uses_bit_runtime(program: &Program) -> bool {
    program
        .statements
        .iter()
        .any(|stmt| stmt_uses_expression(stmt, expression_uses_bit_call))
}

fn expression_uses_wrapping_call(expr: &Expression) -> bool {
    match expr {
        Expression::Call { name, args } => {
            matches!(
                name.as_str(),
                "wrapping_add" | "wrapping_sub" | "wrapping_mul" | "wrapping_neg"
            ) || args.iter().any(expression_uses_wrapping_call)
        }
        Expression::BinaryOp { left, right, .. } => {
            expression_uses_wrapping_call(left)
                || right
                    .as_deref()
                    .map(expression_uses_wrapping_call)
                    .unwrap_or(false)
        }
        Expression::Index { base, index } => {
            expression_uses_wrapping_call(base) || expression_uses_wrapping_call(index)
        }
        Expression::ListLiteral(items) => items.iter().any(expression_uses_wrapping_call),
        Expression::StructConstruction { fields } => fields
            .values()
            .any(|value| expression_uses_wrapping_call(value)),
        _ => false,
    }
}

fn program_uses_wrapping_runtime(program: &Program) -> bool {
    program
        .statements
        .iter()
        .any(|stmt| stmt_uses_expression(stmt, expression_uses_wrapping_call))
}

fn expression_uses_time_call(expr: &Expression) -> bool {
    match expr {
        Expression::Call { name, args } => {
            matches!(name.as_str(), "now" | "elapsed" | "sleep" | "delay")
                || args.iter().any(expression_uses_time_call)
        }
        Expression::RunTask { args, .. } => args.iter().any(expression_uses_time_call),
        Expression::BinaryOp { left, right, .. } => {
            expression_uses_time_call(left)
                || right
                    .as_ref()
                    .map(|value| expression_uses_time_call(value))
                    .unwrap_or(false)
        }
        Expression::Index { base, index } => {
            expression_uses_time_call(base) || expression_uses_time_call(index)
        }
        Expression::ListLiteral(items) => items.iter().any(expression_uses_time_call),
        Expression::StructConstruction { fields } => fields
            .values()
            .any(|value| expression_uses_time_call(value)),
        _ => false,
    }
}

fn stmt_uses_time(stmt: &Statement) -> bool {
    match stmt {
        Statement::VarDecl {
            value, on_error, ..
        } => {
            expression_uses_time_call(value)
                || on_error
                    .as_deref()
                    .is_some_and(|block| block.statements.iter().any(stmt_uses_time))
        }
        Statement::Assignment { value, .. }
        | Statement::ExpressionStatement { expr: value, .. }
        | Statement::FieldAssignment { value, .. }
        | Statement::ListPush { value, .. } => expression_uses_time_call(value),
        Statement::IndexAssignment { index, value, .. } => {
            expression_uses_time_call(index) || expression_uses_time_call(value)
        }
        Statement::ReturnStatement { value, .. } => value
            .as_ref()
            .map(|expression| expression_uses_time_call(expression))
            .unwrap_or(false),
        Statement::IfStatement {
            condition,
            then_block,
            else_block,
            ..
        } => {
            expression_uses_time_call(condition)
                || then_block.statements.iter().any(stmt_uses_time)
                || else_block
                    .as_ref()
                    .map(|block| block.statements.iter().any(stmt_uses_time))
                    .unwrap_or(false)
        }
        Statement::WhileLoop {
            condition, body, ..
        } => expression_uses_time_call(condition) || body.statements.iter().any(stmt_uses_time),
        Statement::LoopStatement { body, .. } => body.statements.iter().any(stmt_uses_time),
        Statement::ForLoop {
            initialization,
            condition,
            update,
            body,
            ..
        } => {
            initialization
                .as_ref()
                .map(|expression| expression_uses_time_call(expression))
                .unwrap_or(false)
                || condition
                    .as_ref()
                    .map(|expression| expression_uses_time_call(expression))
                    .unwrap_or(false)
                || update
                    .as_ref()
                    .map(|expression| expression_uses_time_call(expression))
                    .unwrap_or(false)
                || body.statements.iter().any(stmt_uses_time)
        }
        Statement::WhenBlock {
            when_expression,
            cases,
            else_block,
            ..
        } => {
            expression_uses_time_call(when_expression)
                || cases.iter().any(|(expressions, block)| {
                    expressions.iter().any(expression_uses_time_call)
                        || block.statements.iter().any(stmt_uses_time)
                })
                || else_block
                    .as_ref()
                    .map(|block| block.statements.iter().any(stmt_uses_time))
                    .unwrap_or(false)
        }
        Statement::DangerAssignOnError { args, on_error, .. }
        | Statement::DangerCallOnError { args, on_error, .. } => {
            args.iter().any(expression_uses_time_call)
                || on_error.statements.iter().any(stmt_uses_time)
        }
        Statement::ListPopOnError { on_error, .. } => {
            on_error.statements.iter().any(stmt_uses_time)
        }
        Statement::FunctionDef { body, .. } => body.statements.iter().any(stmt_uses_time),
        Statement::StructDecl { methods, .. } => methods
            .iter()
            .any(|method| method.body.statements.iter().any(stmt_uses_time)),
        Statement::BlockStatement { statements, .. }
        | Statement::OnErrorBlock { statements, .. } => statements.iter().any(stmt_uses_time),
        _ => false,
    }
}

fn program_uses_time_runtime(program: &Program) -> bool {
    program.statements.iter().any(stmt_uses_time)
}
