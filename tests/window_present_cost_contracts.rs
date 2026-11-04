#![cfg(windows)]
mod support;

fn generate() -> String {
    let source = r#"
external fn audit_present() returns Bool
fn include_window_runtime() {
    Window window = windows.open("unused", 8, 8)
    window.close()
    Canvas frame = canvas(8, 8)
    frame.text({x = 0.0, y = 0.0}, "A", Color.white)
}
output(audit_present())
"#;
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap();
    v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
        .unwrap()
        .c_code
        .replace(
            "ShowWindow(hwnd, SW_SHOW);",
            "ShowWindow(hwnd, SW_SHOWNOACTIVATE);",
        )
}

fn attach(c: String, probe: &str, body: &str) -> String {
    let seam = "static SkWindow sk_window_open(";
    assert_eq!(c.matches(seam).count(), 1);
    format!("{}\n{body}", c.replace(seam, &format!("{probe}\n{seam}")))
}

#[test]
fn window_damage_respects_pixels_lifetimes_repaint_and_input() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let c = attach(
        generate().replace("SW_SHOWNOACTIVATE);", "SW_HIDE);"),
        include_str!("support/window_present_mock.c"),
        include_str!("support/window_present_cases.c"),
    );
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt, "-luser32", "-lgdi32"]).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["true"]);
    }
}

#[test]
fn report_native_window_present_cost() {
    let Some(root) = std::env::var_os("SKADI_PRESENT_REPORT_DIR").map(std::path::PathBuf::from)
    else {
        return;
    };
    let cc = support::compiler().expect("native Win32 compiler required for present report");
    std::fs::create_dir_all(&root).unwrap();
    let capture = root.join("capture.c");
    let c = if std::env::var_os("SKADI_PRESENT_REPLAY").is_some() {
        std::fs::read_to_string(&capture).unwrap()
    } else {
        let c = attach(
            generate().replace(
                "static void sk_window_pump(void)",
                "static void audit_pump_impl(void)",
            ),
            include_str!("support/window_present_probe.c"),
            include_str!("support/window_present_report.c"),
        );
        std::fs::write(&capture, &c).unwrap();
        c
    };
    let workspace = support::Workspace::new();
    let exe = support::build(&cc, &c, &workspace.0, &["-O2", "-luser32", "-lgdi32"]).unwrap();
    let result = support::execute(&exe, &workspace.0, &[], "");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let stdout = String::from_utf8(result.stdout).unwrap();
    assert_eq!(stdout.lines().last(), Some("true"), "{stdout}");
    let csv = stdout
        .lines()
        .filter(|line| *line != "true")
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(root.join("timings.csv"), format!("{csv}\n")).unwrap();
    let version = std::process::Command::new(cc)
        .arg("--version")
        .output()
        .unwrap();
    std::fs::write(root.join("compiler.txt"), version.stdout).unwrap();
}
