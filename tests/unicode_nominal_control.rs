mod support;

fn generate(source: &str) -> Result<String, String> {
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap())?;
    v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
        .map(|output| output.c_code)
}
fn run(source: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for source in [
        source.to_string(),
        v01::formatter::format_source(source).unwrap(),
    ] {
        let c = support::check_heap_allocations_at_exit(&generate(&source).unwrap()).replace(
            "static size_t sk_test_allocations = 0;",
            "#include <stdatomic.h>\nstatic _Atomic size_t sk_test_allocations = 0;",
        );
        for opt in ["-O0", "-O2"] {
            let workspace = support::Workspace::new();
            let exe = support::build(
                &cc,
                &c,
                &workspace.0,
                &[opt, "-Werror=incompatible-pointer-types"],
            )
            .unwrap();
            support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
        }
    }
}

#[test]
fn labels_and_tags_keep_identity_in_fields_methods_lists_and_returns() {
    run(
        r#"
label Status { Off = 0 On = 7 }
tag Direction { North South }
struct Reading { Status state
fn active() returns Bool { return my.state == Status.On } }
fn select(Status state) returns Direction { when state {
is Off { return Direction.North }
is On { return Direction.South }
} }
new Status List states = [Status.Off]
new Status List saved = states
states.push(Status.On)
states[0] = Status.On
new Status popped = Status.Off
popped = states.pop() on error { return 1 }
new Reading reading = {state = popped}
output(reading.active(), "|", saved[0] == Status.Off)
new Direction List directions = [Direction.North]
directions[0] = select(popped)
new Direction direction = Direction.North
direction = directions.pop() on error { return 2 }
when direction { is North { output("wrong") } is South { output("south") } }
"#,
        &["true|true", "south"],
    );
}

#[test]
fn nominal_tasks_channels_and_nested_containers_use_exact_values() {
    run(
        r#"
label Status { Off = 0 On = 7 }
tag Direction { North South }
fn transfer(Channel(Status) channel) returns Direction { channel.send(Status.On)
return Direction.South }
Channel(Status) channel = channel(1)
Task(Direction) task = run transfer(channel)
new Status received = channel.receive()
channel.close()
output(received == Status.On, "|", (wait task) == Direction.South)
Channel(Direction List) messages = channel(1)
new Direction List directions = [Direction.North, Direction.South]
messages.send(directions)
directions[0] = Direction.South
new Direction List copy = messages.receive()
messages.close()
output(copy[0] == Direction.North)
fn echo(Direction List values) returns Direction List { return values }
Task(Direction List) worker = run echo(copy)
new Direction List result = wait worker
new Direction List List nested = [result]
output(nested[0][1] == Direction.South)
"#,
        &["true|true", "true", "true"],
    );
}

#[test]
fn when_preserves_numeric_width_evaluates_subject_once_and_short_circuits_cases() {
    run(
        r#"
fn sample(edit Int count) returns f64 { count++
return 1.0000000001 }
fn next(edit Int count) returns f64 { count++
return 3.0 }
new Int count = 0
when sample(edit count) {
    is 1.0 { output("wrong") }
    is 1.0000000001, next(edit count) { output("exact") }
    is next(edit count) { output("wrong") }
    else { output("wrong") }
}
output(count)
new u64 zero = 0
new u64 high = bit_not(zero)
when high { is high { output("unsigned") } else { output("wrong") } }
new Float value = 1.5
when value { is 1.25, 1.5 { output("float") } else { output("wrong") } }
when true { is false { return 1 } is true { output("bool") } }
"#,
        &["exact", "1", "unsigned", "float", "bool"],
    );
}

#[test]
fn text_subject_snapshot_survives_case_mutation_and_unicode_nul_comparison() {
    run(
        r#"
fn change(edit Text text) returns Text { text = "new"
return "no" }
new Text text = concat("Я", "\0🙂")
when text {
    is change(edit text) { output("wrong") }
    is "Я\0🙂" { output("snapshot") }
    else { output("wrong") }
}
output(text)
new Text List words = [concat("中", "🙂")]
when words[0] { is "A" { return 1 } is "中🙂" { output("indexed") } }
new Symbol symbol = "🙂"
when symbol { is "Я" { return 2 } is "🙂" { output("symbol") } }
"#,
        &["snapshot", "new", "indexed", "symbol"],
    );
}

#[test]
fn when_return_break_continue_and_nested_blocks_release_subject_owners() {
    run(
        r#"
fn choose(Text text) returns Text {
    when concat(text,"!") { is "A!" { return "chosen" } else { return "other" } }
}
output(choose("A"))
new Int index = 0
while index < 4 {
    index++
    when concat("a","b") { is "ab" {
        when index { is 1 { continue } is 3 { break } else { output(index) } }
    } }
}
output(index)
"#,
        &["chosen", "2", "3"],
    );
}

#[test]
fn nominal_and_when_errors_remain_coded_in_the_frontend() {
    for source in [
        "label Status { Off = 0 }\ntag Direction { North }\nnew Status value = Direction.North",
        "label Status { Off = 0 }\nnew Status value = 0",
        "tag Direction { North South }\nnew Direction direction = Direction.North\nwhen direction { is West { pass } }",
        "label Status { Off = 0 }\nnew Status value = Status.Off\noutput(value)",
        "label Status { Off = 0 }\nnew Status value = Status.Off\nwhen value { is 0 { pass } }",
        "new Int value = 1\nwhen value { is true { pass } }",
        "danger fn choose(Int value) returns Int { when value { is 1 { return 1 } } }",
        "danger fn choose(Int value) returns Int { when value { is 1 { pass } else { return 2 } } }",
    ] {
        let error = match generate(source) {
            Err(error) => error,
            Ok(_) => panic!("source accepted: {source}"),
        };
        assert!(error.contains("SC-SEM-"), "{error}");
    }
}

#[test]
fn equal_variant_names_stay_qualified_and_errorcode_keeps_its_separate_role() {
    run(
        r#"
label First { Ready = -7 Other = 9 }
tag Second { Ready Other }
label ErrorCode { Ok = 0 Failed = 2 }
danger fn fail() returns Int { return error Failed }
new First first = First.Ready
new Second second = Second.Ready
when first { is Ready { output("first") } is Other { output("wrong") } }
when second { is Second.Ready { output("second") } is Other { output("wrong") } }
new ErrorCode errcode = ErrorCode.Failed
when errcode { is Failed { output("error variant") } else { return 1 } }
new Int value = 8
value = fail() on error { output("caught") }
output(value)
"#,
        &["first", "second", "error variant", "caught", "8"],
    );
    let error = generate("label First { Ready = 0 }\ntag Second { Ready }\nnew First first = First.Ready\nwhen first { is Second.Ready { pass } }").unwrap_err();
    assert!(error.contains("SC-SEM-"));
}

#[test]
fn unused_nominal_container_fields_and_signatures_emit_required_types() {
    run(
        "label Status { Off = 0 On = 7 }\nstruct State { Status status Status List states }\nfn count(view Status List List values) returns Int { return len(values) }\noutput(\"ok\")",
        &["ok"],
    );
}

#[test]
fn signed_radix_and_boundary_discriminants_are_exact_and_overflow_is_coded() {
    run(
        r#"
label Code { Minimum = -9223372036854775808 Maximum = 9223372036854775807 Hex = 0xff Binary = -0b10 }
new Code List values = [Code.Minimum, Code.Maximum, Code.Hex, Code.Binary]
output(values[0] == Code.Minimum, "|", values[1] == Code.Maximum, "|", values[2] == Code.Hex, "|", values[3] == Code.Binary)
when values[0] { is Minimum { output("minimum") } else { return 1 } }
label ErrorCode { Ok = 0 Negative = -9223372036854775808 }
danger fn fail() returns Int { return error Negative }
new Int value = 1
value = fail() on error { output("negative caught") }
"#,
        &["true|true|true|true", "minimum", "negative caught"],
    );
    for source in [
        "label Code { A = -9223372036854775809 }",
        "label Code { A = 9223372036854775808 }",
        "label Code { A = - }",
        "label Code { A = 1.5 }",
        "label Code { A = -(1) }",
    ] {
        let error = generate(source).unwrap_err();
        assert!(error.contains("SC-PARSE-143"), "{error}");
    }
    assert!(
        generate("label Code { A = -1 B = -1 }")
            .unwrap_err()
            .contains("SC-SEM-")
    );
}

#[test]
fn nominal_storage_is_bounded_by_declared_range_without_per_element_allocations() {
    let source = "tag Direction { North South }\nlabel Tiny { A = -1 B = 7 }\nlabel Medium { A = -129 B = 128 }\nlabel Large { A = 32768 }\nlabel Wide { A = 9223372036854775807 }\nnew Direction List directions = [Direction.North]\nnew Tiny List values = [Tiny.A]\noutput(values[0] == Tiny.A)";
    let c = generate(source).unwrap();
    for declaration in [
        "typedef int8_t SkUnicodeNominal_0;",
        "typedef int8_t SkUnicodeNominal_1;",
        "typedef int16_t SkUnicodeNominal_2;",
        "typedef int32_t SkUnicodeNominal_3;",
        "typedef int64_t SkUnicodeNominal_4;",
    ] {
        assert!(
            c.contains(declaration),
            "missing range-appropriate declaration: {declaration}"
        );
    }
    let copy_start = c
        .find("static bool sk_unicode_pod_list_nominal_1_copy")
        .unwrap();
    let copy = &c[copy_start
        ..c[copy_start..]
            .find("static bool sk_unicode_pod_list_nominal_1_take")
            .unwrap()
            + copy_start];
    assert!(copy.contains("memcpy(") && !copy.contains("sk_unicode_binding_copy("));
    run(source, &["true"]);
}

#[test]
fn when_else_empty_cases_and_text_lexical_snapshot_cover_no_match_paths() {
    run(
        r#"
fn tick(edit Int count) returns Int { count++
return count }
new Int count = 0
when tick(edit count) { else { output("else") } }
when tick(edit count) { is 1, 3 { output("wrong") } }
output(count)
new Text text = "Я\0中"
when text { is "Я" { output("wrong") } is "Я\0中🙂" { output("wrong") } else { output("different") } }
new Char byte = 'A'
when byte { is 'B' { output("wrong") } is 'A' { output("char") } }
new Duration duration = 1ms
when duration { is 1ms { output("duration") } else { return 1 } }
"#,
        &["else", "2", "different", "char", "duration"],
    );
}

#[test]
fn path_when_uses_opaque_bytes_and_preserves_snapshot_after_case_edit() {
    run(
        r#"
fn change(edit Path path) returns Path { path = "new"
return "wrong" }
new Path path = "Я/🙂"
new Path expected = "Я/🙂"
when path {
    is change(edit path) { return 1 }
    is expected { output("path snapshot") }
    else { return 2 }
}
output(path)
"#,
        &["path snapshot", "new"],
    );
}

#[test]
fn reading_when_subjects_and_literal_cases_does_not_allocate_or_decode_text() {
    let source = r#"
fn inspect(view Text value) returns Int {
    new Int hits = 0
    new Int i = 0
    while i < 1000 {
        when value { is "Я🙂" { hits++ } else { return 0 } }
        i++
    }
    return hits
}
new Text value = concat("Я", "🙂")
output(inspect(view value))
"#;
    let mut c = generate(source).unwrap().replace(
        "static void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
        "static bool sk_test_reading;\nstatic void *sk_unicode_memory_allocate(void *context, size_t bytes) {\nif (sk_test_reading) abort();",
    );
    let start = c.find("*__sku_out) {\n").unwrap() + "*__sku_out) {\n".len();
    c.insert_str(start, "sk_test_reading = true;\n");
    let body = &c[start..c.find("int main(void)").unwrap()];
    assert!(!body.contains("sk_utf8_decode") && !body.contains("sk_unicode_binding_copy("));
    let c = support::check_heap_allocations_at_exit(&c);
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["1000"]);
    }
}

#[test]
fn when_subject_and_case_allocation_failures_unwind_before_checked_recovery() {
    let source = r#"
danger fn choose() returns Text {
    when concat("Я", "🙂") {
        is concat("Я", "🙂") { return concat("chosen", "!") }
        else { return "wrong" }
    }
}

new Text saved = "old"
saved = choose() on error { output("caught") }
output(saved)
"#;
    let c = generate(source).unwrap().replace(
        "static void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
        "static size_t sk_test_budget;\nstatic void *sk_unicode_memory_allocate(void *context, size_t bytes) {\nif (!sk_test_budget) return NULL; --sk_test_budget;",
    ).replace("int main(void) {", "int main(int argc, char **argv) {\nsk_test_budget = argc > 1 ? (size_t)strtoull(argv[1],NULL,10) : 0;");
    let c = support::check_heap_allocations_at_exit(&c);
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        let mut failures = 0;
        let mut success = false;
        for budget in 0..32 {
            let output = support::execute(&exe, &workspace.0, &[&budget.to_string()], "");
            if String::from_utf8_lossy(&output.stdout).starts_with("caught") {
                support::assert_lines(&output, &["caught", "old"]);
                failures += 1;
            } else {
                support::assert_lines(&output, &["chosen!"]);
                success = true;
                break;
            }
        }
        assert!(
            success && failures >= 3,
            "insufficient allocation coverage: {failures}"
        );
    }
}
