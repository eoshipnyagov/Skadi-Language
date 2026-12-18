#![allow(dead_code)]

use crate::support;

pub const DECLARATIONS: &str = "external fn cost_reset()\nexternal fn cost_end()\nexternal fn cost_read(i32 index) returns i64\n";
pub const METRICS: [&str; 10] = [
    "allocations",
    "requested_heap_bytes",
    "reallocations",
    "strlen_calls",
    "scanned_bytes",
    "copied_bytes",
    "storage_visits",
    "temporary_frames",
    "forget_visits",
    "frame_bytes",
];

pub fn instrument(c: &str) -> String {
    // Native Task/Channel runtimes precede the memory runtime. Insert after
    // platform headers so raw queue memcpy calls are counted too.
    let seam = if c.contains("#define SK_INTERRUPT_ATTR\n\n") {
        "#define SK_INTERRUPT_ATTR\n\n"
    } else {
        "typedef struct SkTempEntry SkTempEntry;"
    };
    assert_eq!(
        c.matches(seam).count(),
        1,
        "cost probe runtime seam changed"
    );
    let hooks = r#"
static int64_t cost_values[10] = {0}, cost_snapshot[10] = {0};
void cost_reset(void) { memset(cost_values, 0, sizeof(cost_values)); }
void cost_end(void) { memcpy(cost_snapshot, cost_values, sizeof(cost_values)); }
int64_t cost_read(int index) { return cost_snapshot[index]; }
static void *cost_malloc(size_t n) { ++cost_values[0]; cost_values[1] += n; return malloc(n); }
static void *cost_calloc(size_t n, size_t s) { ++cost_values[0]; cost_values[1] += n*s; return calloc(n,s); }
static void *cost_realloc(void *p, size_t n) { ++cost_values[2]; cost_values[1] += n; return realloc(p,n); }
static size_t cost_strlen(const char *p) { size_t n=strlen(p); ++cost_values[3]; cost_values[4] += n; return n; }
static void *cost_memcpy(void *d, const void *s, size_t n) { cost_values[5] += n; return memcpy(d,s,n); }
#define malloc cost_malloc
#define calloc cost_calloc
#define realloc cost_realloc
#define strlen cost_strlen
#undef memcpy
#define memcpy cost_memcpy
"#;
    let c = c.replacen(seam, &format!("{hooks}\n{seam}"), 1);
    let storage = "if (node->data == value)";
    assert!(
        c.contains(storage) || c.contains("if (already_stored && value)"),
        "cost probe needs a List runtime"
    );
    let c = c.replace(storage, "++cost_values[6]; if (node->data == value)");
    let forget = "if (frame->entries[i].value == value)";
    assert!(c.contains(forget));
    let c = c.replace(
        forget,
        "++cost_values[8]; if (frame->entries[i].value == value)",
    );
    let begin = "    *frame = (SkTempFrame){";
    assert_eq!(c.matches(begin).count(), 1);
    c.replace(begin, "    ++cost_values[7]; cost_values[9] += capacity*sizeof(SkTempEntry)+sizeof(SkTempFrame);\n    *frame = (SkTempFrame){")
}

pub fn measure(body: &str, expected: &str, flags: &[&str]) -> Option<[i64; 10]> {
    let cc = support::compiler()?;
    // The empty List ensures all typed storage helpers exist for instrumentation.
    let mut source = format!("{DECLARATIONS}new Int List cost_dependency = []\n{body}\n");
    for index in 0..METRICS.len() {
        source.push_str(&format!("output(cost_read({index}))\n"));
    }
    let c = instrument(&support::generate(&source));
    let workspace = support::Workspace::new();
    let exe = support::build(&cc, &c, &workspace.0, flags).unwrap();
    let output = support::execute(&exe, &workspace.0, &[], "");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<_> = stdout.lines().collect();
    assert_eq!(lines[0], expected, "{stdout}");
    assert_eq!(lines.len(), METRICS.len() + 1, "{stdout}");
    Some(std::array::from_fn(|index| {
        lines[index + 1].parse().unwrap()
    }))
}
