mod support;

#[test]
fn e2e_checked_conversions_reject_fractional_nan_infinite_and_out_of_range() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let mut source = String::new();
    let mut expected = Vec::new();
    for (index, ty) in ["i8", "i16", "i32", "i64", "u8", "u16", "u32", "u64"]
        .iter()
        .enumerate()
    {
        source.push_str(&format!("fn test_{index}() returns Int {{\nnew {ty} target = 7\nnew f64 fractional = 1.25\ntarget = as_{ty}(fractional) on error {{ output(\"fractional\") }}\noutput(target == 7)\nnew f64 invalid = as_f64(sqrt(-1.0))\ntarget = as_{ty}(invalid) on error {{ output(\"nan\") }}\noutput(target == 7)\nnew f64 infinity = as_f64(root(0.0, -1.0))\ntarget = as_{ty}(infinity) on error {{ output(\"infinity\") }}\noutput(target == 7)\nreturn 0\n}}\n"));
        expected.extend(["fractional", "true", "nan", "true", "infinity", "true"]);
    }
    for index in 0..8 {
        source.push_str(&format!("test_{index}()\n"));
    }
    source.push_str("new i64 negative = -1\nnew u64 unsigned_value = 7\nunsigned_value = as_u64(negative) on error { output(\"negative\") }\noutput(unsigned_value == 7)\nnew u16 large = 256\nnew u8 small = 7\nsmall = as_u8(large) on error { output(\"range\") }\noutput(small == 7)\nnew f64 invalid_float = as_f64(root(0.0, -1.0))\nnew f32 compact = 7.0\ncompact = as_f32(invalid_float) on error { output(\"float range\") }\noutput(compact == 7.0)\n");
    expected.extend(["negative", "true", "range", "true", "float range", "true"]);
    let c = support::generate(&source);
    for flags in [vec![], vec!["-O2"]] {
        let workspace = support::Workspace::new();
        let exe =
            support::build(&cc, &c, &workspace.0, &flags).unwrap_or_else(|error| panic!("{error}"));
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &expected);
    }
}

#[test]
fn e2e_as_int_requires_integral_value_inside_int_range() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let source = r#"
fn probe() returns Int {
new Int target = 7
target = as_int(1.25) on error { output("fractional") }
output(target == 7)
target = as_int(sqrt(-1.0)) on error { output("nan") }
output(target == 7)
target = as_int(root(0.0, -1.0)) on error { output("infinite") }
output(target == 7)
target = as_int(2147483648.0) on error { output("range") }
output(target == 7)
target = as_int(42.0) on error { return 1 }
output(target == 42)
new i64 source = 12
target = as_int(source) on error { return 2 }
output(target == 12)
new i64 negative = -7
target = as_int(negative) on error { return 3 }
output(target == -7)
new i32 wide = 2147483647
target = as_int(wide) on error { return 4 }
output(target == 2147483647)
new u64 huge = 18446744073709551615
target = as_int(huge) on error { output("unsigned-range") }
output(target == 2147483647)
return 0
}
probe()
"#;
    let c = support::generate(source);
    for flags in [vec![], vec!["-O2"]] {
        let workspace = support::Workspace::new();
        let exe =
            support::build(&cc, &c, &workspace.0, &flags).unwrap_or_else(|error| panic!("{error}"));
        support::assert_lines(
            &support::execute(&exe, &workspace.0, &[], ""),
            &[
                "fractional",
                "true",
                "nan",
                "true",
                "infinite",
                "true",
                "range",
                "true",
                "true",
                "true",
                "true",
                "true",
                "unsigned-range",
                "true",
            ],
        );
    }
}

#[test]
fn e2e_fixed_width_arithmetic_and_bit_failures_report_runtime_codes() {
    let Some(cc) = support::compiler() else {
        return;
    };
    for (source, code) in [
        ("new u8 value = 255\noutput(value + 1)\n", "SC-RT-350"),
        ("new i8 value = 127\noutput(value + 1)\n", "SC-RT-350"),
        ("new Int zero = 0\noutput(12 div zero)\n", "SC-RT-350"),
        (
            "new u8 value = 1\nnew Int index = 8\noutput(bit_set(value, index))\n",
            "SC-RT-340",
        ),
        (
            "new u16 value = 1\nnew Int index = -1\noutput(bit_shift_right(value, index))\n",
            "SC-RT-340",
        ),
        (
            "new Int List values = [1]\nnew Int index = -1\nvalues[index] = 2\n",
            "SC-RT-351",
        ),
    ] {
        let workspace = support::Workspace::new();
        let c = support::generate(source);
        let exe = support::build(&cc, &c, &workspace.0, &["-O2"])
            .unwrap_or_else(|error| panic!("{error}"));
        let run = support::execute(&exe, &workspace.0, &[], "");
        assert!(!run.status.success(), "expected {code}: {source}");
        assert!(
            String::from_utf8_lossy(&run.stderr).contains(code),
            "{source}: {run:?}"
        );
    }
}

#[test]
fn e2e_vector_dimensions_and_ieee_math_edge_domains() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let source = r#"
new Vec2 a2 = {x = 3.0, y = 4.0}
new Vec2 zero2 = {x = 0.0, y = 0.0}
new Vec2 norm2 = normalize(a2)
output(abs(length(norm2) - 1.0) < 0.0001)
output(dot(a2, a2) == length_sq(a2))
output(distance_sq(a2, zero2) == 25.0)
new Vec4 a4 = {x = 1.0, y = 2.0, z = 2.0, w = 4.0}
new Vec4 norm4 = normalize(a4)
output(abs(length(norm4) - 1.0) < 0.0001)
output(length_sq(a4) == 25.0)
output(distance_sq(a4, a4) == 0.0)
new Angle invalid = asin(2.0)
output(is_nan(invalid))
new Float root_result = root(-8.0, 3.0)
output(is_nan(root_result))
output(lerp(0.0, 1.0, 2.0) == 2.0)
output(is_nan(inverse_lerp(4.0, 4.0, 4.0)))
output(is_nan(remap(4.0, 4.0, 4.0, 7.0, 9.0)))
output(smoothstep(0.0, 1.0, 2.0) == 1.0)
"#;
    let workspace = support::Workspace::new();
    let exe = support::build(&cc, &support::generate(source), &workspace.0, &["-O2"])
        .unwrap_or_else(|error| panic!("{error}"));
    support::assert_lines(
        &support::execute(&exe, &workspace.0, &[], ""),
        &["true"; 12],
    );
}
