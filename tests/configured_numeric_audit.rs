mod support;
use v01::codegen::{
    CodegenOptions, IntWidth, ensure_codegen_supported_with_options,
    transpile_program_to_c_with_options,
};

#[test]
fn e2e_configured_int_preserves_fixed_width_math() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let mut failures = Vec::new();
    for width in [IntWidth::I8, IntWidth::I16, IntWidth::I32, IntWidth::I64] {
        let source = "new Int base = 12\nnew Int result = base * 2 + 3\noutput(result)\nnew i64 wide = 5000000000\noutput(min(wide, wide) == wide)\noutput(abs(wide) == wide)\nnew Duration minute = 1min\noutput(as_nanoseconds(minute) == 60000000000)\n";
        let program = support::frontend(source).unwrap();
        let options = CodegenOptions {
            int_width: width,
            ..CodegenOptions::default()
        };
        ensure_codegen_supported_with_options(&program, options).unwrap();
        let c = transpile_program_to_c_with_options(&program, options).c_code;
        let outcome = std::panic::catch_unwind(|| {
            for flags in [vec![], vec!["-O2"]] {
                let workspace = support::Workspace::new();
                let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
                support::assert_lines(
                    &support::execute(&exe, &workspace.0, &[], ""),
                    &["27", "true", "true", "true"],
                );
            }
        });
        if outcome.is_err() {
            failures.push(width);
        }
    }
    assert!(failures.is_empty(), "configured failures: {failures:?}");
}

#[test]
fn e2e_as_int_respects_configured_int_width() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let mut failures = Vec::new();
    for (width, accepted, rejected) in [
        (IntWidth::I8, "127.0", "128.0"),
        (IntWidth::I16, "32767.0", "32768.0"),
        (IntWidth::I32, "2147483647.0", "2147483648.0"),
        (
            IntWidth::I64,
            "-9223372036854775808.0",
            "9223372036854775808.0",
        ),
    ] {
        let source = format!(
            "new f64 ok_source = {accepted}\nnew Int value = as_int(ok_source) on error {{\n    output(\"ok-rejected\")\n    return 1\n}}\noutput(value)\nnew Int preserved = 5\npreserved = as_int({rejected}) on error {{ output(\"bad-rejected\") }}\noutput(preserved)\n"
        );
        let program = support::frontend(&source).unwrap();
        let options = CodegenOptions {
            int_width: width,
            ..CodegenOptions::default()
        };
        let c = transpile_program_to_c_with_options(&program, options).c_code;
        let printed = accepted.trim_end_matches(".0");
        let outcome = std::panic::catch_unwind(|| {
            for flags in [vec![], vec!["-O2"]] {
                let workspace = support::Workspace::new();
                let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
                support::assert_lines(
                    &support::execute(&exe, &workspace.0, &[], ""),
                    &[printed, "bad-rejected", "5"],
                );
            }
        });
        if outcome.is_err() {
            failures.push(width);
        }
    }
    assert!(failures.is_empty(), "configured failures: {failures:?}");
}

#[test]
fn kr030_configured_int_minimum_literal() {
    let mut failures = Vec::new();
    for (width, literal) in [
        (IntWidth::I8, "-128"),
        (IntWidth::I16, "-32768"),
        (IntWidth::I32, "-2147483648"),
        (IntWidth::I64, "-9223372036854775808"),
    ] {
        let source = format!("new Int minimum = {literal}\noutput(minimum)\n");
        let program = support::frontend(&source).unwrap();
        let options = CodegenOptions {
            int_width: width,
            ..CodegenOptions::default()
        };
        if let Err(error) = ensure_codegen_supported_with_options(&program, options) {
            failures.push(format!("{width:?}: {error}"));
        }
        if let Some(cc) = support::compiler() {
            let c = transpile_program_to_c_with_options(&program, options).c_code;
            for flags in [vec![], vec!["-O2"]] {
                let workspace = support::Workspace::new();
                let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
                support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &[literal]);
            }
        }
        let positive = support::frontend(&format!("new Int value = {}\n", &literal[1..])).unwrap();
        assert!(
            ensure_codegen_supported_with_options(&positive, options)
                .unwrap_err()
                .contains("SC-CG-302")
        );
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
