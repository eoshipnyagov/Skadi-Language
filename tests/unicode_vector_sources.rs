#[path = "support/builtin_cases.rs"]
mod builtin_cases;
mod support;

fn generate(source: &str) -> Result<String, String> {
    let tokens = v01::lexer::lex(source).unwrap();
    let program = v01::parser::parse_program(&tokens).unwrap();
    v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
        .map(|output| output.c_code)
}
fn run(source: &str, expected: &[&str]) {
    let c = generate(source).unwrap_or_else(|error| panic!("{error}\n{source}"));
    let c = support::check_heap_allocations_at_exit(&c).replace(
        "static size_t sk_test_allocations = 0;",
        "#include <stdatomic.h>\nstatic _Atomic size_t sk_test_allocations = 0;",
    );
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(
            &cc,
            &c,
            &workspace.0,
            &[
                opt,
                "-Werror=implicit-function-declaration",
                "-Werror=incompatible-pointer-types",
            ],
        )
        .unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
    }
}
#[test]
fn vector_builtin_inventory_uses_shared_runtime_on_unicode_backend() {
    let mut source = String::new();
    let mut expected = Vec::new();
    for case in builtin_cases::cases() {
        if !matches!(
            case.name,
            "dot" | "length" | "length_sq" | "normalize" | "distance" | "distance_sq" | "cross"
        ) {
            continue;
        }
        assert!(
            generate(case.invalid.as_ref().unwrap())
                .unwrap_err()
                .contains("SC-SEM-")
        );
        source.push_str(&format!(
            "fn case_{}() returns Int {{\n{}\nreturn 0\n}}\ncase_{}()\n",
            case.name, case.body, case.name
        ));
        expected.extend(case.expected);
    }
    run(&source, &expected);
}
#[test]
fn all_dimensions_arithmetic_fields_borrows_and_tasks_preserve_value_semantics() {
    run(
        r#"
struct Body {
    Text name
    Vec3 position
    fn translate(Vec3 distance) { my.position = my.position + distance }
}
fn change(edit Vec4 value) { value.w = 9.0 }
fn move_body(Vec3 value) returns Vec3 { return value * 2 }
new Vec2 a = {x = 3, y = 4}
new Vec2 b = -a / 2
output(b.x, "|", b.y, "|", length_sq(a))
new Body body = {name = "Я中🙂", position = {x = 1.0, y = 2.0, z = 3.0}}
body.translate({x = 1.0, y = 1.0, z = 1.0})
Task(Vec3) work = run move_body(body.position)
body.position = {x = 0.0, y = 0.0, z = 0.0}
new Vec3 result = wait work
output(result.x, "|", result.y, "|", result.z, "|", body.name)
new Vec4 value = {x = 1, y = 2, z = 2, w = 4}
new Vec4 copy = value
change(edit value)
output(length(copy), "|", value.w)
"#,
        &[
            "-1.500000|-2.000000|25.000000",
            "4.000000|6.000000|8.000000|Я中🙂",
            "5.000000|9.000000",
        ],
    );
}
#[test]
fn finite_vectors_normalize_across_extreme_scales_without_intermediate_square_overflow() {
    let mut source = String::new();
    for (dimension, extra) in [(2, ""), (3, ", z = 0.0"), (4, ", z = 0.0, w = 0.0")] {
        for (name, x, y) in [
            (
                "large",
                "300000000000000000000.0",
                "400000000000000000000.0",
            ),
            (
                "tiny",
                "0.000000000000000000000000000003",
                "0.000000000000000000000000000004",
            ),
        ] {
            source.push_str(&format!("fn {name}{dimension}() {{\nnew Vec{dimension} value = {{x = {x}, y = {y}{extra}}}\nnew Vec{dimension} unit = normalize(value)\noutput(abs(unit.x - 0.6) < 0.0001 and abs(unit.y - 0.8) < 0.0001 and abs(length(unit) - 1.0) < 0.0001)\noutput(is_finite(length(value)) and length(value) > 0.0)\n}}\n{name}{dimension}()\n"));
        }
    }
    run(&source, &["true"; 12]);
}
#[test]
fn vector_calls_evaluate_arguments_once_in_order_and_canvas_accepts_results() {
    run(
        r#"
fn point(Int id) returns Vec2 { output(id)
    return {x = 3, y = 4}
}
output(dot(point(1), point(2)))
new Vec2 direction = normalize(point(3))
Canvas frame = canvas(16, 16)
output(frame.pixel(direction * 10, Color.white))
"#,
        &["1", "2", "25.000000", "3", "0"],
    );
}
#[test]
fn invalid_dimensions_fields_and_scalar_directions_are_rejected() {
    for source in [
        "new Vec3 v = {x = 1, y = 2}",
        "new Vec2 a = {x = 1, y = 2}\nnew Vec3 b = {x = 1, y = 2, z = 3}\nnew Vec2 c = a+b",
        "new Vec2 a = {x = 1, y = 2}\noutput(cross(a,a))",
        "new Vec2 a = {x = 1, y = 2}\nnew Vec2 b = 2/a",
    ] {
        assert!(
            generate(source).unwrap_err().contains("SC-SEM-"),
            "{source}"
        );
    }
    let text_only = generate("output(\"Я中🙂\")").unwrap();
    assert!(!text_only.contains("static float sk_vec2_length("));
}
