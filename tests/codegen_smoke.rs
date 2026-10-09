use v01::codegen::{
    CodegenOptions, IntWidth, ensure_codegen_supported_with_options, transpile_program_to_c,
    transpile_program_to_c_with_map, transpile_program_to_c_with_options,
};
use v01::lexer::lex;
use v01::parser::parse_program;
use v01::semantic_analysis::semantic_analyze;

#[test]
fn codegen_emits_main_and_assignment() {
    let src = "new x = 1 + 2\n";
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("int main(void)"));
    assert!(c.contains("SkInt x = sk_num_add_int(1, 2);"));
}

#[test]
fn typed_danger_declaration_uses_status_out_without_dummy_value() {
    let src = r#"
label ErrorCode {
    Ok = 0
    Invalid = 1
}

danger fn checked(i32 value) returns i32 {
    if value < 0 {
        return error Invalid
    }
    return value
}

fn use_checked(i32 value) returns i32 {
    new i32 result = checked(value) on error {
        return -1
    }
    return result
}
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("int32_t result;"), "{c}");
    assert!(
        c.contains("if (sk_user_fn_checked(value, &result) != 0)"),
        "{c}"
    );
}

#[test]
fn codegen_configures_platform_int_without_changing_fixed_width_types() {
    let src = "new Int platform_value = 1\nnew i64 fixed_value = 2\n";
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let output = transpile_program_to_c_with_options(
        &program,
        CodegenOptions {
            int_width: IntWidth::I16,
            ..CodegenOptions::default()
        },
    );
    assert!(output.c_code.contains("typedef int16_t SkInt;"));
    assert!(output.c_code.contains("SkInt platform_value = 1;"));
    assert!(output.c_code.contains("int64_t fixed_value = 2;"));
}

#[test]
fn configured_platform_int_rejects_out_of_range_literals() {
    let tokens =
        lex("new Int too_large = 128\nnew i16 allowed = 128\n").expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass before target selection");
    let error = ensure_codegen_supported_with_options(
        &program,
        CodegenOptions {
            int_width: IntWidth::I8,
            ..CodegenOptions::default()
        },
    )
    .expect_err("configured Int width must reject narrowing");
    assert!(error.contains("SC-CG-302"), "{error}");
    assert!(error.contains("128"), "{error}");
}

#[test]
fn codegen_keeps_exact_unit_conversions_at_i64() {
    let src = "new Duration delay = 1ms\nnew exact_delay = as_nanoseconds(delay)\nnew ByteSize storage = 1kb\nnew exact_storage = as_bytes(storage)\n";
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("int64_t exact_delay = delay;"), "{c}");
    assert!(c.contains("int64_t exact_storage = storage;"), "{c}");
}

#[test]
fn codegen_source_map_points_to_generated_statement_ranges() {
    let src = "new Int value = 1\nif value > 0 {\n    value = value + 1\n}\n";
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let output = transpile_program_to_c_with_map(&program);

    assert_eq!(output.source_map.len(), 3);
    let assignment = output
        .source_map
        .iter()
        .find(|entry| entry.statement_kind == "assignment")
        .expect("assignment mapping");
    assert_eq!(assignment.source_line, 3);
    assert!(assignment.statement_id.starts_with("SK-STMT@3:"));
    let generated = output
        .c_code
        .lines()
        .nth(assignment.generated_start_line as usize - 1)
        .expect("mapped generated line");
    assert!(generated.contains("value = sk_num_add_int(value, 1);"));
    assert!(output.c_code.contains("/* SK-STMT@1:1#1 */"));
}

#[test]
fn codegen_debug_probes_are_opt_in() {
    let tokens = lex("new Int value = 1\nvalue = value + 1\n").expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");

    let normal = transpile_program_to_c_with_map(&program);
    let debug = transpile_program_to_c_with_options(
        &program,
        CodegenOptions {
            debug_probes: true,
            ..CodegenOptions::default()
        },
    );

    assert!(!normal.c_code.contains("sk_debug_probe("));
    assert!(debug.c_code.contains("static void sk_debug_probe("));
    assert!(debug.c_code.contains("sk_debug_probe(\"SK-STMT@1:1#1\");"));
    assert!(debug.c_code.contains("sk_debug_probe(\"SK-STMT@2:1#1\");"));
    assert!(debug.c_code.contains("sk_debug_enter(\"<main>\");"));
    assert!(
        debug
            .c_code
            .contains("sk_debug_local_i64(\"value\", \"Int\", value);")
    );
    assert!(debug.c_code.contains("sk_debug_leave();"));
    assert_eq!(
        normal
            .source_map
            .iter()
            .map(|entry| &entry.statement_id)
            .collect::<Vec<_>>(),
        debug
            .source_map
            .iter()
            .map(|entry| &entry.statement_id)
            .collect::<Vec<_>>()
    );
}

#[test]
fn codegen_debug_runtime_tracks_function_frames_and_parameters() {
    let source = "fn add(Int value) Int {\n    new Int next = value + 1\n    return next\n}\nnew Int answer = add(4)\n";
    let tokens = lex(source).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let debug = transpile_program_to_c_with_options(
        &program,
        CodegenOptions {
            debug_probes: true,
            ..CodegenOptions::default()
        },
    );

    assert!(debug.c_code.contains("sk_debug_enter(\"add\");"));
    assert!(
        debug
            .c_code
            .contains("sk_debug_local_i64(\"value\", \"Int\", value);")
    );
    assert!(
        debug
            .c_code
            .contains("sk_debug_local_i64(\"next\", \"Int\", next);")
    );
    assert!(debug.c_code.contains("sk_debug_send_text(\"FRAME\\t\")"));
    assert!(debug.c_code.contains("sk_debug_send_text(\"LOCAL\\t\")"));
}

#[test]
fn codegen_emits_function_signature() {
    let src = r#"
fn add(Int a, Int b) Int {
    new c = a + b
}
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("SkInt sk_user_fn_add(SkInt a, SkInt b)"));
}

#[test]
fn codegen_emits_control_flow_and_return() {
    let src = r#"
fn f(x) {
    if x {
        new y = 1
    } else {
        y = 2
    }
    while y {
        y = y - 1
    }
    return y
}
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("if (x) {"));
    assert!(c.contains("while (y) {"));
    assert!(c.contains("return y;"));
}

#[test]
fn codegen_respects_typed_new() {
    let src = "new Float temperature = 21.5\n";
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("float temperature = 21.5;"));
}

#[test]
fn codegen_emits_danger_on_error_shape() {
    let src = r#"
new x = 0
x = parse_value(x) on error {
    x = 1
}
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("if (sk_user_fn_parse_value(x, &x) != 0) {"));
}

#[test]
fn codegen_emits_danger_fn_with_out_param() {
    let src = r#"
danger fn parse_value(Int x) Int {
    return x
}
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("int sk_user_fn_parse_value(SkInt x, SkInt *out)"));
    assert!(c.contains("*out = x;"));
}

#[test]
fn codegen_emits_error_status_for_empty_return_in_danger_fn() {
    let src = r#"
danger fn parse_value(Int x) Int {
    return
}
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("int sk_user_fn_parse_value(SkInt x, SkInt *out)"));
    assert!(c.contains("return 1;"));
}

#[test]
fn codegen_emits_error_enum_and_return_error() {
    let src = r#"
label ErrorCode {
    Ok = 0
    ZeroDivision = 1
}

danger fn parse_value(Int x) Int {
    return error ZeroDivision
}
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("typedef enum ErrorCode"));
    assert!(c.contains("ErrorCode_ZeroDivision = 1"));
    assert!(c.contains("return ErrorCode_ZeroDivision;"));
}

#[test]
fn codegen_emits_return_error_for_qualified_variant() {
    let src = r#"
label ErrorCode {
    Ok = 0
    ZeroDivision = 1
}

danger fn parse_value(Int x) Int {
    return error core.ZeroDivision
}
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("return ErrorCode_ZeroDivision;"));
}

#[test]
fn codegen_emits_regular_call_expression() {
    let src = r#"
fn add(Int a, Int b) Int {
    return a + b
}
new Int x = 1
new Int y = add(x, 2)
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("SkInt y = sk_user_fn_add(x, 2);"));
}

#[test]
fn codegen_lowers_qualified_module_style_call_to_function_call() {
    let src = r#"
fn add(Int a, Int b) Int {
    return a + b
}
new Int y = util.add(1, 2)
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("SkInt y = sk_user_fn_add(1, 2);"));
}

#[test]
fn codegen_normalizes_qualified_struct_type_references() {
    let src = r#"
struct Point {
    Int x
}
new util.Point p = {x = 1}
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(
        c.contains("Point p = (Point){.x = 1};"),
        "generated C:\n{}",
        c
    );
    assert!(!c.contains("util.Point"), "generated C:\n{}", c);
}

#[test]
fn codegen_emits_typed_struct_literal_for_return_statement() {
    let src = r#"
struct Point {
    Int x
}
fn make(Int x) returns Point {
    return {x = x}
}
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("return (Point){.x = x};"), "generated C:\n{}", c);
}

#[test]
fn codegen_lowers_when_to_if_chain() {
    let src = r#"
new Int x = 2
when x {
    is 1 {
        new y = 10
    }
    is 2, 3 {
        new y = 20
    }
    else {
        new y = 0
    }
}
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    let temporary = c
        .lines()
        .find_map(|line| line.trim().strip_prefix("int64_t ")?.strip_suffix(" = x;"))
        .unwrap();
    assert!(temporary.starts_with("__when_tmp_"));
    assert!(c.contains(&format!("if (({temporary} == 1)) {{")));
    assert!(c.contains(&format!(
        "else if (({temporary} == 2) || ({temporary} == 3)) {{"
    )));
    assert!(c.contains("else {"));
}

#[test]
fn codegen_lowers_for_in_to_list_iteration_shape() {
    let src = r#"
new Int sum = 0
for item in items {
    sum = sum + item
}
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("for (size_t __i = 0; __i < items.len; ++__i) {"));
    assert!(c.contains("SkInt item = items.data[__i];"));
}

#[test]
fn codegen_lowers_for_in_with_typed_list_element() {
    let src = r#"
new u8 List items = [1, 2, 3]
for item in items {
    new Int x = 1
}
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("for (size_t __i = 0; __i < items.len; ++__i) {"));
    assert!(c.contains("uint8_t item = items.data[__i];"));
}

#[test]
fn codegen_emits_list_runtime_push_pop_shape() {
    let src = r#"
new i32 List xs = [1, 2]
new i32 x = 0
xs.push(3)
x = xs.pop() on error {
    x = 0
}
new Int n = len(xs)
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("typedef struct {"));
    assert!(c.contains("SkadiList_i32 xs = sk_list_i32_new();"));
    assert!(c.contains("sk_list_i32_push(&xs, 3)"));
    assert!(c.contains("if (sk_list_i32_pop(&xs, &x) != 0) {"));
    assert!(c.contains("SkInt n = ((int64_t)xs.len);"));
}

#[test]
fn codegen_emits_list_runtime_for_multiple_scalar_types() {
    let src = r#"
new u8 List bu = [1, 2]
new f64 List fd = [1.0, 2.0]
new bool List bb = [true, false]
bu.push(3)
fd.push(3.5)
bb.push(true)
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("SkadiList_u8 bu = sk_list_u8_new();"));
    assert!(c.contains("SkadiList_f64 fd = sk_list_f64_new();"));
    assert!(c.contains("SkadiList_bool bb = sk_list_bool_new();"));
    assert!(c.contains("sk_list_u8_push(&bu, 3)"));
    assert!(c.contains("sk_list_f64_push(&fd, 3.5)"));
    assert!(c.contains("sk_list_bool_push(&bb, true)"));
}

#[test]
fn codegen_emits_text_len_and_index_shape() {
    let src = r#"
new Text t = "weather"
new Int n = len(t)
new char c = t[0]
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("const char* t = \"weather\";"));
    assert!(c.lines().any(
        |line| line.contains("SkInt n = ((int64_t)(&__sk_text_owner_")
            && line.ends_with(")->length);")
    ));
    assert!(c.lines().any(
        |line| line.contains("char c = sk_text_binding_at(&t, &__sk_text_owner_")
            && line.ends_with(", 0);")
    ));
}

#[test]
fn codegen_emits_text_contains_find_slice_shape() {
    let src = r#"
new Text t = "weather station"
new bool has = contains(t, "station")
new Int idx = find(t, "ther")
new Text tail = slice(t, 3, 7)
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("bool has = sk_text_contains(t, \"station\");"));
    assert!(c.contains("SkInt idx = sk_text_find(t, \"ther\");"));
    assert!(
        c.lines().any(|line| line.contains(
            "const char* tail = sk_temp_text(sk_text_binding_slice(&t, &__sk_text_owner_"
        ) && line.ends_with(", 3, 7));"))
    );
}

#[test]
fn codegen_emits_fs_list_and_is_dir_shape() {
    let src = r#"
new Text root = "."
new Text List entries = fs.list(root)
new bool d = fs.is_dir(root)
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("SkadiList_text entries = sk_list_text_new();"));
    assert!(c.contains("entries = sk_list_text_temporary(sk_fs_list(root));"));
    assert!(c.contains("bool d = sk_fs_is_dir(root);"));
}

#[test]
fn codegen_lowers_path_list_to_text_list_runtime_shape() {
    let src = r#"
new Path List entries = fs.list(".")
new Path first = entries[0]
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("SkadiList_text entries = sk_list_text_new();"));
    assert!(c.contains("entries = sk_list_text_temporary(sk_fs_list(\".\"));"));
    assert!(c.contains("const char* first = sk_text_dup(sk_list_text_get(&entries, 0));"));
}

#[test]
fn codegen_emits_output_input_read_write_shape() {
    let src = r#"
output("hello")
new Text name = input("name: ")
new Text body = read("in.txt")
new Int ok = write("out.txt", body)
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("(void)(sk_output_text(\"hello\"));"));
    assert!(c.contains("const char* name = sk_temp_text(sk_input(\"name: \"));"));
    assert!(c.contains("const char* body = sk_temp_text(sk_read_file(\"in.txt\"));"));
    assert!(c.contains("SkInt ok = sk_write_file(\"out.txt\", body);"));
}

#[test]
fn codegen_emits_args_and_fs_join_shape() {
    let src = r#"
new Text List cli_args = args()
new Text p = fs.join(".", "src")
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("int main(int argc, char **argv) {"));
    assert!(c.contains("SkadiList_text cli_args = sk_list_text_new();"));
    assert!(
        c.contains("cli_args = sk_list_text_temporary(sk_args(sk_process_argc, sk_process_argv));")
    );
    assert!(c.contains("const char* p = sk_temp_text(sk_fs_argument_join(sk_text_argument_raw(\".\"), sk_text_argument_raw(\"src\")));"));
}

#[test]
fn codegen_emits_concat_and_text_compare_shape() {
    let src = r#"
new Text a = "ab"
new Text b = "cd"
new Text c = concat(a, b)
if c == "abcd" {
    output(c)
}
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("const char* c = sk_temp_text(sk_text_argument_concat(sk_text_argument_binding(&a, &__sk_text_owner_0), sk_text_argument_binding(&b, &__sk_text_owner_1)));"));
    assert!(c.contains("if ((strcmp(c, \"abcd\") == 0)) {"));
}

#[test]
fn codegen_emits_struct_typedef_and_typed_literal() {
    let src = r#"
struct Sensor {
    Int id
    Text name
}

new Sensor s = {id = 7, name = "cpu"}
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("typedef struct {"));
    assert!(c.contains("SkInt id;"));
    assert!(c.contains("const char* name;"));
    assert!(c.contains("} Sensor;"));
    assert!(c.contains(
        "Sensor s = sk_struct_Sensor_copy((Sensor){.id = 7, .name = \"cpu\"}, sk_mem_current());"
    ));
}

#[test]
fn codegen_emits_struct_method_with_my_and_call_lowering() {
    let src = r#"
struct Counter {
    Int value
    fn inc(Int delta) Int {
        my.value = my.value + delta
        return my.value
    }
}

new Counter c = {value = 1}
new Int next = c.inc(2)
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("SkInt Counter_inc(Counter *my, SkInt delta)"));
    assert!(c.contains("my->value = sk_num_add_int(my->value, delta);"));
    assert!(c.contains("SkInt next = Counter_inc(&c, 2);"));
}

#[test]
fn codegen_emits_struct_list_runtime_shape() {
    let src = r#"
struct Account {
    Int balance
}

new Account List accounts = []
new Account a = {balance = 10}
accounts.push(a)
new Account first = accounts[0]
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("typedef struct {"));
    assert!(c.contains("} SkadiList_Account;"));
    assert!(c.contains("SkadiList_Account accounts = sk_list_Account_new();"));
    assert!(c.contains("sk_list_Account_push(&accounts, a)"));
    assert!(c.contains("Account first = sk_list_Account_get(&accounts, 0);"));
}

#[test]
fn codegen_list_index_runtime_contract_is_fail_soft_zero() {
    let src = r#"
new i32 List xs = [1]
new i32 v = xs[999]
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("static int32_t sk_list_i32_get(const SkadiList_i32 *xs, int64_t idx) {"));
    assert!(c.contains("if (!xs || idx < 0 || (size_t)idx >= xs->len) return 0;"));
}

#[test]
fn codegen_text_index_runtime_contract_is_fail_soft_nul() {
    let src = r#"
new Text t = "ab"
new char c = t[999]
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("static char sk_text_char_at(const char *s, int64_t idx) {"));
    assert!(c.contains("if (!s || idx < 0) return '\\0';"));
    assert!(c.contains("if ((size_t)idx >= n) return '\\0';"));
}

#[test]
fn codegen_emits_when_and_danger_invariants() {
    let src = r#"
label ErrorCode {
    Ok = 0
    Bad = 1
}

danger fn parse(Int x) Int {
    if x > 0 {
        return x
    }
    return error Bad
}

new Int x = 1
new Int y = 0
y = parse(x) on error {
    y = -1
}
when y {
    is 0, 1 {
        y = y + 1
    }
    else {
        y = 0
    }
}
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("int sk_user_fn_parse(SkInt x, SkInt *out)"));
    assert!(c.contains("if (sk_user_fn_parse(x, &y) != 0) {"));
    assert!(c.contains("if ((__when_tmp_"));
    assert!(c.contains("||"));
}

#[test]
fn codegen_emits_increment_decrement_lowering() {
    let src = r#"
new Int i = 0
i++
i--
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("i = sk_num_add_int(i, 1);"));
    assert!(c.contains("i = sk_num_sub_int(i, 1);"));
}

#[test]
fn codegen_emits_break_continue_pass_lowering() {
    let src = r#"
new Int i = 0
while i < 5 {
    i++
    pass
    if i == 2 {
        continue
    }
    break
}
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("continue;"));
    assert!(c.contains("break;"));
}

#[test]
fn codegen_emits_math_constants_and_helpers() {
    let src = r#"
new Float pi = PI
new Float tau = TAU
new Float eps = EPSILON
new Angle angle = deg_to_rad(90)
new Float x = cos(angle)
new Float y = sin(angle)
new Angle a = atan2(y, x)
new Float n = sqrt(9)
new Float r = root(27, 3)
new Float lo = min(1, 2)
new Float hi = max(1.0, 2.0)
new Float cl = clamp(3, 0, 2)
new Float up = ceil(2.1)
new Float dn = floor(2.9)
new Float rr = round(2.5)
new Int sg = sign(-4)
new Float tr = trunc(-1.75)
new Float fr = fract(-1.25)
new Float mix = lerp(10, 20, 0.25)
new Float unit = inverse_lerp(0, 100, 25)
new Float mapped = remap(50, 0, 100, -1, 1)
new Float eased = smoothstep(0, 1, 0.5)
new Float tangent = tan(angle)
new Angle arc = asin(0.5) + acos(0.5) + atan(1)
new Angle wrapped = normalize_angle(arc)
new Bool valid = is_finite(wrapped)
new Bool invalid = is_nan(sqrt(-1))
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("#include <math.h>"));
    assert!(c.contains("float pi = ((float)M_PI);"));
    assert!(c.contains("float tau = (2.0f * (float)M_PI);"));
    assert!(c.contains("float angle = ((90 * (float)M_PI) / 180.0f);"));
    assert!(c.contains("float x = cosf(angle);"));
    assert!(c.contains("float y = sinf(angle);"));
    assert!(c.contains("float a = atan2f(y, x);"));
    assert!(c.contains("float n = sqrtf(9);"));
    assert!(c.contains("float r = powf(27, (1.0f / 3));"));
    assert!(c.contains("SkInt sg = sk_math_sign_int(-4);"));
    assert!(c.contains("float fr = sk_math_fract_float((-1.25"));
    assert!(c.contains("float mix = sk_math_lerp_float(10, 20, 0.25"));
    assert!(c.contains("float mapped = sk_math_remap_float(50, 0, 100, -1, 1);"));
    assert!(c.contains("float tangent = tanf(angle);"));
    assert!(c.contains("float wrapped = sk_math_normalize_angle(arc);"));
    assert!(c.contains("bool valid = isfinite(wrapped);"));
}

#[test]
fn codegen_preserves_explicit_f64_literals_and_math() {
    let src = r#"
new f64 precise = 1.23456789012345
new f64 square_root = sqrt(precise)
new f64 fraction = fract(precise)
new f64 midpoint = lerp(precise, 3.0, 0.5)
new f64 power = precise ^ 2.0
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("double precise = 1.23456789012345;"), "{c}");
    assert!(c.contains("double square_root = sqrt(precise);"), "{c}");
    assert!(
        c.contains("double fraction = sk_math_fract_f64(precise);"),
        "{c}"
    );
    assert!(
        c.contains("double midpoint = sk_math_lerp_f64(precise, 3.0, 0.5);"),
        "{c}"
    );
    assert!(c.contains("double power = pow(precise, 2.0);"), "{c}");
}

#[test]
fn codegen_math_selection_helpers_evaluate_each_argument_once() {
    let src = r#"
fn mark(Int value) returns Int {
    output(value)
    return value
}

new Int low = min(mark(2), mark(1))
new Int high = max(mark(2), mark(1))
new Int bounded = clamp(mark(3), mark(0), mark(2))
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(
        c.contains("sk_math_min_int(sk_user_fn_mark(2), sk_user_fn_mark(1))"),
        "{c}"
    );
    assert!(
        c.contains("sk_math_max_int(sk_user_fn_mark(2), sk_user_fn_mark(1))"),
        "{c}"
    );
    assert!(
        c.contains("sk_math_clamp_int(sk_user_fn_mark(3), sk_user_fn_mark(0), sk_user_fn_mark(2))"),
        "{c}"
    );
}

#[test]
fn codegen_infers_float_for_specialized_type_ratios() {
    let src = r#"
new Duration frame = 16ms
new Duration second = 1s
new frame_ratio = second / frame

new ByteSize used = 1mb
new ByteSize capacity = 4mb
new usage_ratio = used / capacity
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("float frame_ratio = (((float)"), "{c}");
    assert!(c.contains("float usage_ratio = (((float)"), "{c}");
}

#[test]
fn codegen_output_lowers_text_calls_as_text_output() {
    let src = r#"
new Text a = "x"
new Text b = "y"
output(concat(a, b))
output(read("in.txt"))
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("sk_output_text(sk_temp_text(sk_text_argument_concat("));
    assert!(c.contains("(void)(sk_output_text(sk_temp_text(sk_read_file(\"in.txt\"))));"));
}

#[test]
fn codegen_variadic_output_emits_one_composed_line() {
    let src = r#"
new Text name = "Skadi"
new Int count = 3
new Bool ready = true
output(name, ": ", count, ", ready=", ready)
"#;
    let tokens = lex(src).expect("lex should succeed");
    let program = parse_program(&tokens).expect("parse should succeed");
    semantic_analyze(&program).expect("semantic should pass");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("sk_output_text_part(name)"), "{c}");
    assert!(c.contains("sk_output_int_part(count)"), "{c}");
    assert!(c.contains("sk_output_bool_part(ready)"), "{c}");
    assert!(c.contains("sk_output_end()"), "{c}");
}
