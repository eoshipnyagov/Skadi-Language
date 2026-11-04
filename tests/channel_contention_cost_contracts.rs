mod support;

fn generate() -> String {
    let source = r#"
external fn audit_channels() returns Bool
fn worker() returns Int { return 1 }
fn include_runtime() {
    Channel(Int) numbers = channel(1)
    Channel(Text) words = channel(1)
    Task(Int) work = run worker()
    new Int result = wait work
}
output(audit_channels())
"#;
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap();
    v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
        .unwrap()
        .c_code
}

fn probe(c: &str) -> String {
    use std::fmt::Write;
    let c = c.replace(
        "typedef struct SkChannel {\n",
        "typedef struct SkChannel {\n    size_t audit_waiting[2], audit_waits[2], audit_signals[2], audit_idle[2];\n",
    );
    let mut out = "#define SK_CHANNEL_AUDIT_PROBE 1\n".to_owned();
    let mut waits = 0;
    let mut signals = 0;
    for line in c.lines() {
        let side = usize::from(line.contains("&channel->not_full"));
        if (line.contains("BOOL woke = SleepConditionVariableCS")
            || line.contains("int wait_result = timeout_ns"))
            && line.contains("&channel->not_")
        {
            writeln!(
                out,
                "++channel->audit_waiting[{side}]; ++channel->audit_waits[{side}];"
            )
            .unwrap();
            writeln!(out, "{line}\n--channel->audit_waiting[{side}];").unwrap();
            waits += 1;
        } else {
            let suffix = if side == 1 { "not_full" } else { "not_empty" };
            let mut line = line.to_owned();
            for operation in ["WakeConditionVariable", "pthread_cond_signal"] {
                let call = format!("{operation}(&channel->{suffix})");
                if line.contains(&call) {
                    line = line.replace(&call, &format!("(++channel->audit_signals[{side}], channel->audit_idle[{side}] += channel->audit_waiting[{side}] == 0, {call})"));
                    signals += 1;
                }
            }
            writeln!(out, "{line}").unwrap();
        }
    }
    assert_eq!((waits, signals), (4, 6), "channel probe anchors changed");
    out
}

#[test]
fn contended_channels_deliver_once_and_unpark_on_cancel_or_close() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let c = format!(
        "#define SK_CHANNEL_AUDIT_CONTRACT 1\n{}\n{}",
        probe(&generate()),
        include_str!("support/channel_contention.c")
    );
    for opt in ["-O0", "-O2"] {
        let ws = support::Workspace::new();
        let exe = support::build(&cc, &c, &ws.0, &[opt]).unwrap();
        support::assert_lines(&support::execute(&exe, &ws.0, &[], ""), &["true"]);
    }
}

#[test]
fn report_native_channel_contention() {
    let Some(root) = std::env::var_os("SKADI_CHANNEL_REPORT_DIR").map(std::path::PathBuf::from)
    else {
        return;
    };
    let cc = support::compiler().expect("native C compiler required");
    let replay = std::env::var_os("SKADI_CHANNEL_REPLAY").is_some();
    std::fs::create_dir_all(&root).unwrap();
    for (kind, instrument) in [("timing", false), ("probe", true)] {
        let capture = root.join(format!("{kind}.c"));
        let c = if replay {
            std::fs::read_to_string(&capture).unwrap()
        } else {
            let generated = generate();
            let generated = if instrument {
                probe(&generated)
            } else {
                generated
            };
            let c = format!(
                "{generated}\n{}",
                include_str!("support/channel_contention.c")
            );
            std::fs::write(&capture, &c).unwrap();
            c
        };
        let ws = support::Workspace::new();
        let exe = support::build(&cc, &c, &ws.0, &["-O2"]).unwrap();
        let output = support::execute(&exe, &ws.0, &[], "");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert_eq!(stdout.lines().last(), Some("true"), "{stdout}");
        let csv = stdout
            .lines()
            .filter(|line| *line != "true")
            .collect::<Vec<_>>()
            .join("\n");
        std::fs::write(root.join(format!("{kind}.csv")), format!("{csv}\n")).unwrap();
    }
    let compiler = std::process::Command::new(cc)
        .arg("--version")
        .output()
        .unwrap();
    std::fs::write(root.join("compiler.txt"), compiler.stdout).unwrap();
}
