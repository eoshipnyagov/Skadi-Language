use v01::codegen::transpile_program_to_c;
use v01::lexer::lex;
use v01::parser::parse_program;
use v01::semantic_analysis::semantic_analyze;

fn pipeline_ok(src: &str) -> String {
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    transpile_program_to_c(&program)
}

fn semantic_err(src: &str) -> String {
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect_err("semantic should fail")
}

#[test]
fn conformance_control_flow_family() {
    let src = r#"
new Int x = 3
if x > 0 {
    x = x - 1
} else {
    x = 0
}
while x > 0 {
    x = x - 1
}
loop {
    x = x + 1
    return
}
"#;
    let c = pipeline_ok(src);
    assert!(c.contains("if ("));
    assert!(c.contains("while ("));
}

#[test]
fn conformance_when_label_and_errorcode_family() {
    let src = r#"
label ErrorCode {
    Ok = 0
    Invalid = 1
}
danger fn parse_value(Int x) Int {
    if x < 0 {
        return error Invalid
    } else {
        return x
    }
}
new Int mode = 2
when mode {
    is 1 { new Int y = 10 }
    is 2, 3 { new Int y = 20 }
    else { new Int y = 0 }
}
"#;
    let c = pipeline_ok(src);
    assert!(c.contains("typedef enum ErrorCode"));
    assert!(c.contains("return ErrorCode_Invalid;"));
    let temporary = c
        .lines()
        .find_map(|line| {
            line.trim()
                .strip_prefix("int64_t ")?
                .strip_suffix(" = mode;")
        })
        .unwrap();
    assert!(c.contains(&format!(
        "else if (({temporary} == 2) || ({temporary} == 3)) {{"
    )));
}

#[test]
fn conformance_list_family() {
    let src = r#"
new i32 List xs = [1, 2, 3]
new i32 current = 0
for item in xs {
    current = item
}
xs.push(4)
current = xs.pop() on error {
    current = -1
}
new Int n = len(xs)
"#;
    let c = pipeline_ok(src);
    assert!(c.contains("SkadiList_i32"));
    assert!(c.contains("sk_list_i32_push(&xs, 4)"));
    assert!(c.contains("sk_list_i32_pop(&xs, &current)"));
}

#[test]
fn conformance_text_family() {
    let src = r#"
new Text t = "weather station"
new Int n = len(t)
new char ch = t[0]
new bool ok = contains(t, "station")
new Int idx = find(t, "ther")
new Text part = slice(t, 3, 7)
"#;
    let c = pipeline_ok(src);
    assert!(c.contains("->length"));
    assert!(c.contains("sk_text_find(t, \"ther\")"));
    assert!(c.lines().any(
        |line| line.contains("sk_text_binding_slice(&t, &__sk_text_owner_")
            && line.contains(", 3, 7)")
    ));
}

#[test]
fn conformance_interrupt_context_rejects_ordinary_io() {
    let src = r#"
Interrupt tick = interrupts.periodic(10ms)
on interrupt tick {
    output(1)
}
"#;
    let err = semantic_err(src);
    assert!(err.contains("SC-SEM-040"), "{err}");
    assert!(err.contains("interrupt-safe"), "{err}");
}

#[test]
fn conformance_on_error_requires_danger_call() {
    let src = r#"
fn parse_value(Int x) Int {
    return x
}
new Int x = 1
x = parse_value(x) on error {
    x = 0
}
"#;
    let err = semantic_err(src);
    assert!(err.contains("on error requires danger fn call"));
}

#[test]
fn conformance_errorcode_must_start_with_ok() {
    let src = r#"
label ErrorCode {
    Invalid = 1
    Ok = 0
}
"#;
    let err = semantic_err(src);
    assert!(err.contains("must start with 'Ok = 0'"));
}

#[test]
fn conformance_typed_function_calls_family() {
    let src = r#"
fn add(Int a, Int b) Int {
    return a + b
}
new Int x = 10
new Int y = add(x, 2)
"#;
    let c = pipeline_ok(src);
    assert!(c.contains("SkInt sk_user_fn_add(SkInt a, SkInt b)"));
    assert!(c.contains("SkInt y = sk_user_fn_add(x, 2);"));
}

#[test]
fn conformance_typed_function_argument_mismatch_rejected() {
    let src = r#"
fn add(Int a, Int b) Int {
    return a + b
}
new bool x = true
new Int y = add(x, 2)
"#;
    let err = semantic_err(src);
    assert!(err.contains("SC-SEM-032"));
    assert!(err.contains("argument type mismatch"));
}
