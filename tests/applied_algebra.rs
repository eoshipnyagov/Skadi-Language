mod support;

fn generate(source: &str) -> Result<String, String> {
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap();
    v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
        .map(|out| out.c_code)
}
fn run(source: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for source in [
        source.to_string(),
        v01::formatter::format_source(source).unwrap(),
    ] {
        let c = support::check_heap_allocations_at_exit(&generate(&source).unwrap());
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
}

#[test]
fn duration_seconds_rounds_recovers_and_keeps_previous_destination() {
    run(
        r#"
new Duration value = duration_from_seconds(0.25) on error { return 1 }
output(as_nanoseconds(value))
value = duration_from_seconds(-1.5) on error { return 2 }
output(as_nanoseconds(value))
new f64 half = as_f64(1.0) / 2000000000.0
value = duration_from_seconds(half) on error { return 3 }
output(as_nanoseconds(value))
value = duration_from_seconds(-half) on error { return 4 }
output(as_nanoseconds(value))
value = duration_from_seconds(sqrt(-1.0)) on error { output("nan") }
value = duration_from_seconds(1.0 / 0.0) on error { output("infinity") }
value = duration_from_seconds(1000000000000000000000000000000.0) on error { output("range") }
output(as_nanoseconds(value))
value = duration_from_seconds(0.0) on error { return 5 }
output(as_nanoseconds(value))
"#,
        &[
            "250000000",
            "-1500000000",
            "1",
            "-1",
            "nan",
            "infinity",
            "range",
            "-1",
            "0",
        ],
    );
}

#[test]
fn integer_seconds_are_exact_and_float_bounds_are_safe_before_cast() {
    run(
        r#"
new Duration value = duration_from_seconds(9223372036) on error { return 1 }
output(as_nanoseconds(value))
value = duration_from_seconds(-9223372036) on error { return 2 }
output(as_nanoseconds(value))
value = duration_from_seconds(9223372037) on error { output("integer range") }
new u64 huge = as_u64(18446744073709551615) on error { return 3 }
value = duration_from_seconds(huge) on error { output("unsigned range") }
new f64 edge = as_f64(9223372036854775807) / 1000000000.0
value = duration_from_seconds(edge) on error { output("positive edge") }
value = duration_from_seconds(-edge) on error { return 4 }
output(as_nanoseconds(value))
"#,
        &[
            "9223372036000000000",
            "-9223372036000000000",
            "integer range",
            "unsigned range",
            "positive edge",
            "-9223372036854775808",
        ],
    );
}

#[test]
fn vectors_lerp_rotate_and_compose_without_unit_mixing() {
    run(
        r#"
new Vec2 a = {x = 0.0, y = 0.0}
new Vec2 b = {x = 10.0, y = 20.0}
new Vec2 middle = lerp(a, b, 0.5)
output(middle.x, "|", middle.y)
new Vec2 rotated = rotate(b, 90deg)
output(abs(rotated.x + 20.0) < 0.001 and abs(rotated.y - 10.0) < 0.001)
new Vec3 three = {x = 1.0, y = 2.0, z = 3.0}
new Vec3 other = three * 3.0
new Vec3 extra = lerp(three, other, 2.0)
output(extra.x, "|", extra.z)
new Vec4 four = {x = 1.0, y = 2.0, z = 3.0, w = 4.0}
new Vec4 result = lerp(four, -four, 0.5)
output(length(result) == 0.0)
new Vec2 List points = [a, b]
new Vec2 nested = lerp(lerp(points[0], points[1], 0.5), rotate(b, 0deg), 0.5)
output(nested.x, "|", nested.y)
"#,
        &[
            "5.000000|10.000000",
            "true",
            "5.000000|15.000000",
            "true",
            "7.500000|15.000000",
        ],
    );
}

#[test]
fn degree_first_angle_api_handles_wrap_ties_and_extrapolation() {
    run(
        r#"
output(abs(as_degrees(angle_delta(350deg, 10deg)) - 20.0) < 0.001)
output(abs(as_degrees(angle_delta(10deg, 350deg)) + 20.0) < 0.001)
output(abs(as_degrees(angle_delta(0deg, 180deg)) + 180.0) < 0.001)
output(abs(as_degrees(angle_delta(0deg, -180deg)) + 180.0) < 0.001)
output(abs(as_degrees(lerp_angle(350deg, 10deg, 0.5))) < 0.001)
output(abs(as_degrees(lerp_angle(350deg, 10deg, 2.0)) - 30.0) < 0.001)
output(abs(as_degrees(lerp_angle(350deg, 10deg, 0.0)) + 10.0) < 0.001)
output(is_nan(lerp_angle(0deg, 90deg, sqrt(-1.0))))
new Angle large = 1000000000000000000000000000000.0rad
output(is_finite(angle_delta(-large, large)))
"#,
        &[
            "true", "true", "true", "true", "true", "true", "true", "true", "true",
        ],
    );
}

#[test]
fn typed_diagnostics_reject_wrong_units_dimensions_and_missing_handlers() {
    for source in [
        "new Duration value = duration_from_seconds(0.5)",
        "new Duration value = duration_from_seconds(true) on error { return 1 }",
        "new Duration value = duration_from_seconds(1s) on error { return 1 }",
        "new Int value = duration_from_seconds(0.5) on error { return 1 }",
        "as_degrees(90)",
        "angle_delta(1, 2)",
        "lerp_angle(0deg, 90deg, 1s)",
        "new Vec2 a = {x=1.0,y=2.0}\nrotate(a, 90)",
        "new Vec3 a = {x=1.0,y=2.0,z=3.0}\nrotate(a, 90deg)",
        "new Vec2 a = {x=1.0,y=2.0}\nnew Vec3 b = {x=1.0,y=2.0,z=3.0}\nlerp(a,b,0.5)",
        "new Vec2 a = {x=1.0,y=2.0}\nlerp(a,a,90deg)",
        "duration_from_seconds()",
        "angle_delta(90deg)",
        "rotate(1)",
    ] {
        let error = generate(source).unwrap_err();
        assert!(
            error.contains("Semantic error") && error.contains("SC-SEM-"),
            "{error}\n{source}"
        );
    }
}

#[test]
fn arguments_are_snapshots_in_left_to_right_order() {
    run(
        r#"
fn change(edit Vec2 point, edit Int calls) returns Vec2 {
    point.x = 99.0
    calls++
    return {x = 10.0, y = 20.0}
}

new Vec2 a = {x = 0.0, y = 0.0}
new Int calls = 0
new Vec2 result = lerp(a, change(edit a, edit calls), 0.5)
output(result.x, "|", a.x, "|", calls)
"#,
        &["5.000000|99.000000|1"],
    );
}

#[test]
fn source_helpers_compose_through_task_results_and_lists() {
    run(
        r#"
fn advance(Vec2 position, Angle heading, Duration step) returns Vec2 {
    new Vec2 direction = {x = 100.0, y = 0.0}
    return position + rotate(direction, heading) * (step / 1s)
}
new Duration step = duration_from_seconds(0.25) on error { return 1 }
new Vec2 origin = {x = 0.0, y = 0.0}
Task(Vec2) worker = run advance(origin, 90deg, step)
new Vec2 result = wait worker
new Vec2 List history = [origin, result]
new Vec2 middle = lerp(history[0], history[1], 0.5)
output(abs(middle.x) < 0.001 and abs(middle.y - 12.5) < 0.001)
"#,
        &["true"],
    );
}
