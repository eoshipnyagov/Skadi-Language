#![allow(dead_code)]

use crate::support;

pub struct Case {
    pub name: &'static str,
    pub source: &'static str,
    pub expected: &'static [&'static str],
    pub defect: Option<&'static str>,
}

const DECLARATIONS: &str = "external fn audit_alloc(i32 skip)\nexternal fn audit_io(i32 kind)\nexternal fn audit_hits() returns i32\n";

// Definitions precede macros, so wrappers call the real libc functions.
const HOOKS: &str = r#"
static int audit_allocation_skip = -1;
static int audit_io_kind = 0;
static int audit_fault_hits = 0;
static int audit_read_error = 0;
static int audit_live_allocations = 0;
static int audit_live_files = 0;
void audit_alloc(int skip) { audit_allocation_skip = skip; }
void audit_io(int kind) { audit_io_kind = kind; }
int audit_hits(void) { return audit_fault_hits; }
static int audit_refuse_allocation(void) {
    if (audit_allocation_skip < 0) return 0;
    if (audit_allocation_skip-- != 0) return 0;
    audit_allocation_skip = -1;
    ++audit_fault_hits;
    return 1;
}
static void *audit_malloc(size_t n) {
    void *p = audit_refuse_allocation() ? NULL : malloc(n);
    if (p) ++audit_live_allocations;
    return p;
}
static void *audit_calloc(size_t n, size_t size) {
    void *p = audit_refuse_allocation() ? NULL : calloc(n, size);
    if (p) ++audit_live_allocations;
    return p;
}
static void *audit_realloc(void *p, size_t n) {
    if (audit_refuse_allocation()) return NULL;
    int had_pointer = p != NULL;
    void *out = realloc(p, n);
    if (out && !had_pointer) ++audit_live_allocations;
    return out;
}
static void audit_free(void *p) { if (p) --audit_live_allocations; free(p); }
static FILE *audit_fopen(const char *path, const char *mode) {
    FILE *f = fopen(path, mode);
    if (f) ++audit_live_files;
    return f;
}
#if defined(_WIN32)
static FILE *audit_wfopen(const wchar_t *path, const wchar_t *mode) {
    FILE *f = _wfopen(path, mode);
    if (f) ++audit_live_files;
    return f;
}
#endif
static void audit_verify_cleanup(void) {
    if (audit_live_allocations || audit_live_files) {
        fprintf(stderr, "fault observer: allocations=%d files=%d hits=%d\n", audit_live_allocations, audit_live_files, audit_fault_hits);
        _Exit(3);
    }
}
static int audit_take_io(int kind) {
    if (audit_io_kind != kind) return 0;
    audit_io_kind = 0;
    ++audit_fault_hits;
    return 1;
}
static size_t audit_fwrite(const void *p, size_t size, size_t n, FILE *f) {
    if (audit_take_io(1)) return fwrite(p, size, n ? n - 1 : 0, f);
    return fwrite(p, size, n, f);
}
static int audit_fflush(FILE *f) {
    if (audit_take_io(2)) return EOF;
    return fflush(f);
}
static int audit_fclose(FILE *f) {
    int fail = audit_take_io(3);
    int result = fclose(f);
    --audit_live_files;
    return fail ? EOF : result;
}
static size_t audit_fread(void *p, size_t size, size_t n, FILE *f) {
    audit_read_error = audit_take_io(4);
    return fread(p, size, audit_read_error && n ? n - 1 : n, f);
}
static int audit_ferror(FILE *f) { return audit_read_error || ferror(f); }
#define malloc audit_malloc
#define calloc audit_calloc
#define realloc audit_realloc
#define free audit_free
#define fopen audit_fopen
#if defined(_WIN32)
#define _wfopen audit_wfopen
#endif
#define fwrite audit_fwrite
#define fflush audit_fflush
#define fclose audit_fclose
#define fread audit_fread
#define ferror audit_ferror
"#;

pub fn instrument(c: &str) -> String {
    let seam = "typedef union {\n    long double long_double_value;";
    assert_eq!(c.matches(seam).count(), 1, "fault injection seam changed");
    let c = c.replacen(seam, &format!("{HOOKS}\n{seam}"), 1);
    let main = [
        "int main(int argc, char **argv) {",
        "int main(void) {",
        "int main() {",
    ]
    .into_iter()
    .find(|signature| c.contains(signature))
    .unwrap();
    c.replace(main, &format!("{main}\natexit(audit_verify_cleanup);"))
}

pub fn instrument_before_native_runtime(c: &str) -> String {
    let c = instrument(c);
    let native = "#define SK_INTERRUPT_ATTR\n\n";
    assert_eq!(c.matches(native).count(), 1, "desktop runtime seam changed");
    assert_eq!(c.matches(HOOKS).count(), 1);
    c.replace(HOOKS, "")
        .replacen(native, &format!("{native}{HOOKS}\n"), 1)
}

pub fn run(case: &Case) {
    let Some(cc) = support::compiler() else {
        return;
    };
    let mut failures = Vec::new();
    for formatted in [false, true] {
        let original = format!("{DECLARATIONS}{}", case.source);
        let source = if formatted {
            let once = v01::formatter::format_source(&original).unwrap();
            assert_eq!(v01::formatter::format_source(&once).unwrap(), once);
            once
        } else {
            original
        };
        let c = instrument(&support::generate(&source));
        for flags in [vec![], vec!["-O2"]] {
            let observations = if case.defect == Some("KR-033") {
                &[true, false][..]
            } else {
                &[true][..]
            };
            for &observe_cleanup in observations {
                let c = if observe_cleanup {
                    c.clone()
                } else {
                    c.replace("atexit(audit_verify_cleanup);", "")
                };
                if std::panic::catch_unwind(|| {
                    let workspace = support::Workspace::new();
                    std::fs::write(workspace.0.join("data.txt"), "abcdef").unwrap();
                    let exe = support::build(&cc, &c, &workspace.0, &flags)
                        .unwrap_or_else(|error| panic!("{}: {error}", case.name));
                    support::assert_lines(
                        &support::execute(&exe, &workspace.0, &[], ""),
                        case.expected,
                    );
                })
                .is_err()
                {
                    failures.push(format!(
                        "formatted={formatted} flags={flags:?} cleanup={observe_cleanup}"
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}: {failures:?}", case.name);
}

pub fn cases() -> Vec<Case> {
    vec![
        Case {
            name: "nested_growth_failure_restores_parent_region",
            source: r#"
Memory parent = memory(1kb)
Memory child = memory(128b, allow grow)
place in parent {
    new Text retained = concat("parent", " value")
    place in child {
        new Text first = concat("hel", "lo")
        audit_alloc(0)
        new Text large = concat("abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz", "abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz")
    } on error { output("child oom") }
    output(retained)
    new Text after = concat("parent", " restored")
    output(after)
} on error { return 1 }
output(audit_hits())
child.clear()
parent.clear()
"#,
            expected: &["child oom", "parent value", "parent restored", "1"],
            defect: None,
        },
        Case {
            name: "region_growth_chunk_failure",
            source: r#"
Memory space = memory(128b, allow grow)
place in space {
    new Text first = concat("hel", "lo")
    audit_alloc(0)
    new Text large = concat("abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz", "abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz")
    output("unexpected")
} on error { output("oom") }
output(audit_hits())
space.clear()
place in space {
    new Text text = concat("o", "k")
    output(text)
} on error { return 1 }
"#,
            expected: &["oom", "1", "ok"],
            defect: None,
        },
        Case {
            name: "region_growth_buffer_failure",
            source: r#"
Memory space = memory(128b, allow grow)
place in space {
    new Text first = concat("hel", "lo")
    audit_alloc(1)
    new Text large = concat("abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz", "abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz")
    output("unexpected")
} on error { output("oom") }
output(audit_hits())
space.clear()
place in space {
    new Text text = concat("o", "k")
    output(text)
} on error { return 1 }
"#,
            expected: &["oom", "1", "ok"],
            defect: None,
        },
        Case {
            name: "outer_list_failed_realloc_preserves_data",
            source: r#"
new Int List values = [1, 2, 3, 4]
Memory space = memory(1kb)
place in space {
    audit_alloc(0)
    values.push(5)
} on error { output("oom") }
output(audit_hits())
output(len(values))
output(values[0])
output(values[3])
values.push(5)
output(values[4])
"#,
            expected: &["oom", "1", "4", "1", "4", "5"],
            defect: None,
        },
        Case {
            name: "text_list_failed_snapshot_preserves_data",
            source: r#"
Memory space = memory(256b, allow grow)
place in space {
    new Text List words = ["cat", "dog"]
    audit_alloc(0)
    words.push("abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz")
    output("unexpected")
} on error { output("oom") }
output(audit_hits())
space.clear()
place in space {
    new Text List recovered_words = ["cat"]
    new Text first = recovered_words[0]
    output(first)
} on error { return 1 }
"#,
            expected: &["oom", "1", "cat"],
            defect: None,
        },
        Case {
            name: "file_read_all_allocation_failure",
            source: r#"
fn attempt(edit File reader) returns Int {
    audit_alloc(0)
    new Text failed = reader.read_all() on error {
        output("oom")
        return 0
    }
    return 1
}
new File reader = fs.open("data.txt", FileMode.Read) on error { return 1 }
output(attempt(edit reader))
output(audit_hits())
new Text recovered = reader.read_all() on error { return 2 }
output(recovered)
reader.close() on error { return 3 }
"#,
            expected: &["oom", "0", "1", "abcdef"],
            defect: None,
        },
        Case {
            name: "file_short_read_error_recovery",
            source: r#"
fn attempt(edit File reader) returns Int {
    audit_io(4)
    new Text failed = reader.read_all() on error {
        output("read failed")
        return 0
    }
    return 1
}
new File reader = fs.open("data.txt", FileMode.Read) on error { return 1 }
output(attempt(edit reader))
output(audit_hits())
new Text recovered = reader.read_all() on error { return 2 }
output(recovered)
reader.close() on error { return 3 }
"#,
            expected: &["read failed", "0", "1", "abcdef"],
            defect: None,
        },
        Case {
            name: "file_short_write_recovery",
            source: r#"
new File writer = fs.open("written.txt", FileMode.Write) on error { return 1 }
audit_io(1)
writer.write("abc") on error { output("write failed") }
writer.write("Z") on error { return 2 }
writer.close() on error { return 3 }
new Text actual = read("written.txt")
output(actual)
output(audit_hits())
"#,
            expected: &["write failed", "abZ", "1"],
            defect: None,
        },
        Case {
            name: "file_flush_failure_recovery",
            source: r#"
new File writer = fs.open("written.txt", FileMode.Write) on error { return 1 }
audit_io(2)
writer.write("abc") on error { output("flush failed") }
writer.write("Z") on error { return 2 }
writer.close() on error { return 3 }
new Text actual = read("written.txt")
output(actual)
output(audit_hits())
"#,
            expected: &["flush failed", "abcZ", "1"],
            defect: None,
        },
        Case {
            name: "file_close_error_reported",
            source: r#"
new File writer = fs.open("written.txt", FileMode.Write) on error { return 1 }
writer.write("abc") on error { return 2 }
audit_io(3)
writer.close() on error { output("close failed") }
output(audit_hits())
"#,
            expected: &["close failed", "1"],
            defect: None,
        },
        Case {
            name: "builtin_write_short_write_status",
            source: r#"
audit_io(1)
new Int status = write("written.txt", "abc")
output(status != 0)
new Text actual = read("written.txt")
output(actual)
output(audit_hits())
"#,
            expected: &["true", "ab", "1"],
            defect: None,
        },
        Case {
            name: "builtin_write_close_error_status",
            source: r#"
audit_io(3)
new Int status = write("written.txt", "abc")
output(status != 0)
output(audit_hits())
"#,
            expected: &["true", "1"],
            defect: None,
        },
        Case {
            name: "region_indexed_text_oom_handler",
            source: r#"
Memory space = memory(256b, allow grow)
place in space {
    new Text List words = ["cat"]
    audit_alloc(0)
    words[0] = "abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz"
    output("unexpected")
} on error { output("oom") }
output(audit_hits())
space.clear()
place in space {
    new Text List recovered_words = ["cat"]
    recovered_words[0] = "ox"
    new Text recovered = recovered_words[0]
    output(recovered)
} on error { return 1 }
"#,
            expected: &["oom", "1", "ox"],
            defect: Some("KR-033"),
        },
    ]
}

pub fn run_defect(id: &str) {
    let cases: Vec<_> = cases()
        .into_iter()
        .filter(|case| case.defect == Some(id))
        .collect();
    assert!(!cases.is_empty(), "no fault reproducer {id}");
    let mut failures = Vec::new();
    for case in cases {
        if std::panic::catch_unwind(|| run(&case)).is_err() {
            failures.push(case.name);
        }
    }
    assert!(failures.is_empty(), "{id}: {failures:?}");
}
