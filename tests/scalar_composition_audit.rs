mod support;

fn native(source: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    let mut failures = Vec::new();
    for formatted in [false, true] {
        let source = if formatted {
            v01::formatter::format_source(source).unwrap()
        } else {
            source.into()
        };
        let c = support::generate(&source);
        for flags in [vec![], vec!["-O2"]] {
            if std::panic::catch_unwind(|| {
                let workspace = support::Workspace::new();
                let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
                support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
            })
            .is_err()
            {
                failures.push(format!("formatted={formatted} flags={flags:?}"));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

#[test]
#[ignore = "KR-035: floating when subjects are narrowed to int64_t"]
fn e2e_when_float_subject_preserves_fractional_value() {
    let mut failures = Vec::new();
    for (source, expected) in [
        (
            r#"
new Float value = 1.5
when value {
    is 1.25 { output("wrong") }
    is 1.5 { output("matched") }
    else { output("not matched") }
}
"#,
            "matched",
        ),
        (
            r#"
new f64 exact = 1.0000000001
new f64 expected = 1.0000000001
when exact {
    is expected { output("precise") }
    else { output("lost precision") }
}
"#,
            "precise",
        ),
    ] {
        if std::panic::catch_unwind(|| native(source, &[expected])).is_err() {
            failures.push(expected);
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

#[test]
#[ignore = "KR-036: output casts high u64 values to signed int64_t"]
fn e2e_unsigned_64_bit_output_preserves_value_and_sign() {
    native(
        r#"
new u64 zero = 0
new u64 high = bit_not(zero)
new u64 midpoint = bit_shift_left(high, 63)
output(high)
output(midpoint)
output("value: ", high, " bytes")
"#,
        &[
            "18446744073709551615",
            "9223372036854775808",
            "value: 18446744073709551615 bytes",
        ],
    );
}

#[test]
#[ignore = "KR-037: independent when statements reuse a generated temporary name"]
fn e2e_independent_when_blocks_do_not_collide() {
    native(
        r#"
new Int first = 1
when first { is 1 { output("one") } else { output("wrong") } }
new Int second = 2
when second { is 2 { output("two") } else { output("wrong") } }
"#,
        &["one", "two"],
    );
}

#[test]
fn e2e_specialized_integer_bounds_and_truncating_division() {
    native(
        r#"
new Duration high = 9223372036854775807ns
new Duration lower = high - 1ns
new Duration minimum = 0ns - high - 1ns
output(as_nanoseconds(lower) == 9223372036854775806)
output(as_nanoseconds(minimum) < 0)
new Duration negative = 0ns - 5ns
new Duration divided = negative / 2
output(as_nanoseconds(divided) == -2)
new ByteSize largest = 9223372036854775807b
new ByteSize smaller = largest - 1b
new ByteSize least = 0kb - largest - 1b
output(as_bytes(smaller) == 9223372036854775806)
output(as_bytes(least) < 0)
new ByteSize deficit = 0kb - 5b
new ByteSize fraction = deficit / 2
output(as_bytes(fraction) == -2)
"#,
        &["true"; 6],
    );
}

#[test]
fn e2e_specialized_integer_overflow_uses_checked_runtime() {
    let Some(cc) = support::compiler() else {
        return;
    };
    for source in [
        "new Duration high = 9223372036854775807ns\noutput(as_nanoseconds(high + 1ns))\n",
        "new ByteSize high = 9223372036854775807b\noutput(as_bytes(high * 2))\n",
        "new ByteSize high = 9223372036854775807b\nnew ByteSize low = 0kb - high - 1b\noutput(as_bytes(low - 1b))\n",
        "new Duration amount = 5ns\nnew Int zero = 0\nnew Duration divided = amount / zero\noutput(as_nanoseconds(divided))\n",
    ] {
        let source = v01::formatter::format_source(source).unwrap();
        let c = support::generate(&source);
        for flags in [vec![], vec!["-O2"]] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
            let output = support::execute(&exe, &workspace.0, &[], "");
            assert_eq!(output.status.code(), Some(1), "{source}: {output:?}");
            assert!(
                String::from_utf8_lossy(&output.stderr).contains("SC-RT-350"),
                "{output:?}"
            );
        }
    }
}

#[test]
#[ignore = "KR-038: abs of i64 MIN returns a negative magnitude instead of rejecting overflow"]
fn e2e_absolute_minimum_never_silently_returns_a_negative_result() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let c = support::generate(
        "new i64 high = 9223372036854775807\nnew i64 low = -high - 1\noutput(abs(low))\n",
    );
    let mut failures = Vec::new();
    for flags in [vec![], vec!["-O2"]] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
        let output = support::execute(&exe, &workspace.0, &[], "");
        let stdout = String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n");
        let stderr = String::from_utf8_lossy(&output.stderr);
        let correct = (output.status.success()
            && stdout.trim().parse::<i128>() == Ok(9223372036854775808))
            || (output.status.code() == Some(1) && stderr.contains("SC-RT-350"));
        if !correct {
            failures.push(format!("flags={flags:?}: {output:?}"));
        }
    }
    assert!(
        failures.is_empty(),
        "abs must return the magnitude or report its range error: {failures:?}"
    );
}

#[test]
fn e2e_math_arguments_with_side_effects_are_evaluated_once() {
    native(
        r#"
fn next(edit Int count) returns Int {
    count = count + 1
    return count
}
new Int count = 0
new Int first = min(next(edit count), 10)
output(first)
output(count)
count = 0
new Int second = max(next(edit count), 0)
output(second)
output(count)
count = 0
new Int third = clamp(next(edit count), 0, 10)
output(third)
output(count)
count = 0
new Int fourth = sign(next(edit count))
output(fourth)
output(count)
"#,
        &["1"; 8],
    );
}
