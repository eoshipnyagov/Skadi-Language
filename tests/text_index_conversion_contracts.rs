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
fn local_owned_literal_and_inferred_text_index_without_data_members() {
    let source = r#"
new Text block = concat("cat", ", dog")
new Text option = "ok"
new inferred = block
output(block[0])
output(option[0])
output(inferred[5])
output(block[-1] == '\0')
output(block[len(block)] == '\0')
"#;
    let c = support::generate(source);
    assert!(!c.contains("block.data[") && !c.contains("option.data["));
    run(source, &["c", "o", "d", "true", "true"]);
}

#[test]
fn cached_lengths_follow_replacement_edit_and_struct_fields() {
    run(
        r#"
fn replace_value(edit Text value) { value = concat("long", "er") }
fn inspect(view Text value) returns Int { return len(value) }
struct Item { Text name }
new Text value = "x"
new Item item = {name = value}
replace_value(edit value)
output(len(value))
output(value[5])
output(inspect(view value))
value = "z"
output(len(value))
output(value[1] == '\0')
item.name = "other"
output(len(item.name))
output(item.name[4])
"#,
        &["6", "r", "6", "1", "true", "5", "r"],
    );
}

#[test]
fn index_side_effects_read_the_current_binding_and_evaluate_once() {
    run(
        r#"
fn choose(edit Text value, edit Int calls) returns Int {
    value = "changed"
    calls = calls + 1
    return 1
}
new Text value = concat("o", "ld")
new Int calls = 0
output(value[choose(edit value, edit calls)])
output(calls)
output(len(value))
"#,
        &["h", "1", "7"],
    );
}

#[test]
fn checked_conversion_declarations_cover_all_narrowing_targets() {
    let targets = [
        ("i8", "127"),
        ("i16", "32767"),
        ("i32", "2147483647"),
        ("i64", "9223372036854775807"),
        ("u8", "255"),
        ("u16", "65535"),
        ("u32", "4294967295"),
        ("u64", "18446744073709551615"),
    ];
    let mut source = String::new();
    for (ty, value) in targets {
        source.push_str(&format!("new {ty} x_{ty} = as_{ty}({value}) on error {{ return 1 }}\noutput(x_{ty} == {value})\n"));
    }
    source.push_str("new f32 value = as_f32(1.25) on error { return 1 }\noutput(value == 1.25)\n");
    run(&source, &["true"; 9]);
}

#[test]
fn conversion_failure_terminates_before_using_the_undeclared_binding() {
    run(
        r#"
new f64 value = 1.5
new i64 converted = as_i64(value) on error { output("fraction rejected")
    return 0 }
output("unreachable")
"#,
        &["fraction rejected"],
    );
    run(
        r#"
new i8 converted = as_i8(128) on error { output("overflow rejected")
    return 0 }
output("unreachable")
"#,
        &["overflow rejected"],
    );
}

#[test]
fn conversion_initializer_is_evaluated_once() {
    run(
        r#"
fn value(edit Int calls) returns f64 { calls = calls + 1
    return 42.0 }
new Int calls = 0
new i64 converted = as_i64(value(edit calls)) on error { return 1 }
output(converted)
output(calls)
"#,
        &["42", "1"],
    );
}

#[test]
fn conversion_declarations_retain_negative_semantic_guards() {
    for (source, wording) in [
        ("new i64 value = as_i64(1.0)", "on error"),
        (
            "new i64 value = as_i64(1.0) on error { output(\"ignored\") }",
            "terminate",
        ),
        (
            "new i64 value = as_i64(1.0) on error { output(value)\nreturn 0 }",
            "use-before-definition",
        ),
        (
            "new i64 value = as_i64(\"text\") on error { return 0 }",
            "numeric argument",
        ),
        (
            "new i32 value = as_i64(1.0) on error { return 0 }",
            "type mismatch",
        ),
        (
            "new i64 value = as_i64() on error { return 0 }",
            "expects 1 argument",
        ),
    ] {
        let error = support::frontend(source).unwrap_err();
        assert!(
            error.contains("SC-SEM-") && error.contains(wording),
            "{error}"
        );
    }
}

#[test]
fn a_text_scan_does_not_rescan_strlen_per_character_without_optimization() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let source = format!(
        r#"
external fn reset_counts()
external fn length_calls() returns i64
fn scan(view Text value) returns Int {{
    new Int count = 0
    new Int i = 0
    while i < len(value) {{ if value[i] == 'a' {{ count = count + 1 }}
        i = i + 1 }}
    return count
}}
new Text text = "{}"
reset_counts()
new Int count = 0
new Int i = 0
while i < len(text) {{ if text[i] == 'a' {{ count = count + 1 }}
    i = i + 1 }}
output(count)
output(length_calls())
reset_counts()
output(scan(view text))
output(length_calls())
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
static int64_t counted_lengths = 0;
static size_t counted_strlen(const char *value) {{ ++counted_lengths; return strlen(value); }}
void reset_counts(void) {{ counted_lengths = 0; }}
int64_t length_calls(void) {{ return counted_lengths; }}
#undef strlen
#define strlen counted_strlen
{seam}"#
        ),
    );
    for flags in [vec![], vec!["-O2"]] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
        support::assert_lines(
            &support::execute(&exe, &workspace.0, &[], ""),
            &["4096", "0", "4096", "0"],
        );
    }
}
