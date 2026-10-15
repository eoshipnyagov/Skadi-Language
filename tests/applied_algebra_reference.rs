mod support;

#[test]
fn legacy_reference_keeps_vector_lerp_executable() {
    let c = support::generate(
        r#"
new Vec2 start = {x = 0.0, y = 2.0}
new Vec2 end = {x = 10.0, y = 6.0}
new Vec2 middle = lerp(start, end, 0.5)
output(middle.x, "|", middle.y)
"#,
    );
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        support::assert_lines(
            &support::execute(&exe, &workspace.0, &[], ""),
            &["5.000000|4.000000"],
        );
    }
}

#[test]
fn legacy_preflight_explicitly_rejects_unicode_only_helpers() {
    for source in [
        "new Float degrees = as_degrees(90deg)",
        "new Angle delta = angle_delta(350deg, 10deg)",
        "new Angle middle = lerp_angle(350deg, 10deg, 0.5)",
        "new Vec2 point = {x = 1.0, y = 0.0}\nnew Vec2 turned = rotate(point, 90deg)",
        "new Duration frame = duration_from_seconds(0.016) on error { return 1 }",
    ] {
        let program = support::frontend(source).unwrap();
        let error = v01::codegen::ensure_codegen_supported(&program).unwrap_err();
        assert!(error.contains("[SC-CG-301]"), "{error}");
        assert!(error.contains("require the Unicode backend"), "{error}");
    }
}

#[test]
fn legacy_unit_negation_uses_checked_i64_operations() {
    let c = support::generate(
        "new Duration interval = -16ms\nnew ByteSize difference = -2kb\noutput(as_nanoseconds(interval), \"|\", as_bytes(difference))",
    );
    assert!(c.contains("sk_num_neg_i64("));
    let Some(cc) = support::compiler() else {
        return;
    };
    let workspace = support::Workspace::new();
    let exe = support::build(&cc, &c, &workspace.0, &["-O2"]).unwrap();
    support::assert_lines(
        &support::execute(&exe, &workspace.0, &[], ""),
        &["-16000000|-2048"],
    );
}
