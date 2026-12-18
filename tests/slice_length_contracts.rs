mod support;

fn run(source: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for formatted in [false, true] {
        let source = if formatted {
            v01::formatter::format_source(source).unwrap()
        } else {
            source.to_string()
        };
        let c = support::check_heap_allocations_at_exit(&support::generate(&source));
        for flags in [vec![], vec!["-O2"]] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
            support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
        }
    }
}

#[test]
fn cached_slices_preserve_byte_bounds_and_unbound_fallback() {
    run(
        r#"
new Text text = concat("hel", "lo")
new Text all = slice(text, -9223372036854775808, 9223372036854775807)
new Text reversed = slice(text, 4, 1)
new Text beyond = slice(text, 100, 200)
new Text negative = slice(text, -100, -1)
new Text fresh = slice(concat("wo", "rld"), 1, 4)
new Text List words = ["alpha"]
new Text element = slice(words[0], 1, 4)
new Text utf8 = "Пр"
new Text first = slice(utf8, 0, 2)
output(all)
output(len(reversed))
output(len(beyond))
output(len(negative))
output(fresh)
output(element)
output(first == "П")
"#,
        &["hello", "0", "0", "0", "orl", "lph", "true"],
    );
}

#[test]
fn replacement_and_struct_field_lengths_are_current() {
    run(
        r#"
struct Item { Text name }
fn cut(view Text value) returns Text { return slice(value, 1, 4) }
fn replace_value(edit Text value) { value = "world" }
new Text text = "x"
new Item item = {name = text}
replace_value(edit text)
item.name = text
new Text direct_slice = slice(text, 1, 4)
new Text field = slice(item.name, 1, 4)
new Text borrowed = cut(view text)
text = "z"
item.name = "longer"
new Text changed = slice(item.name, 4, 99)
output(direct_slice)
output(field)
output(borrowed)
output(changed)
"#,
        &["orl", "orl", "orl", "er"],
    );
}

#[test]
fn bounds_side_effects_use_the_updated_binding_once() {
    run(
        r#"
fn start(edit Text text, edit Int calls) returns Int {
    text = "world"
    calls = calls + 1
    return 1
}
new Text text = concat("o", "ld")
new Int calls = 0
new Text result = slice(text, start(edit text, edit calls), 4)
output(result)
output(calls)
"#,
        &["orl", "1"],
    );
}

#[test]
fn cached_slice_oom_still_reaches_placement_recovery() {
    run(
        r#"
new Text source = "hello"
Memory tiny = memory.static(1b)
place in tiny {
    new Text result = slice(source, 0, 5)
    output("unreachable")
} on error { output("handled") }
output(source)
"#,
        &["handled", "hello"],
    );
}

#[test]
fn repeated_small_slices_do_not_scan_the_large_source_at_o0() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let source = format!(
        r#"
external fn reset_counts()
external fn full_scans() returns i64
new Text text = "{}"
reset_counts()
new Int i = 0
while i < 256 {{
    new Text piece = slice(text, i, i + 1)
    if len(piece) != 1 {{ return 1 }}
    i = i + 1
}}
output(full_scans())
"#,
        "a".repeat(4096)
    );
    let c = support::generate(&source);
    let seam = "typedef union {\n    long double long_double_value;";
    assert_eq!(c.matches(seam).count(), 1);
    let c = c.replace(
        seam,
        &format!(
            r#"
static const char *watched_source = NULL;
static int64_t watched_scans = 0;
static size_t watched_strlen(const char *value) {{
    if (value == watched_source) ++watched_scans;
    return strlen(value);
}}
void reset_counts(void) {{ watched_scans = 0; }}
int64_t full_scans(void) {{ return watched_scans; }}
#undef strlen
#define strlen watched_strlen
{seam}"#
        ),
    );
    assert_eq!(c.matches("(void)(reset_counts());").count(), 1);
    let c = c.replace(
        "(void)(reset_counts());",
        "watched_source = text; (void)(reset_counts());",
    );
    let c = support::check_heap_allocations_at_exit(&c);
    for flags in [vec![], vec!["-O2"]] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["0"]);
    }
}
