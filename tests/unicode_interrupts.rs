mod support;

fn generate(source: &str) -> Result<String, String> {
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap())?;
    v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
        .map(|output| output.c_code)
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
            let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
            support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
        }
    }
}

#[test]
fn periodic_interrupt_produces_ticks_without_heap_work_in_handler() {
    let source = r#"
Channel(Int) ticks = channel(4)
Interrupt timer = interrupts.periodic(5ms)
on interrupt timer { ticks.try_send(1) }
new Int count = 0
while count < 3 { new Int value = ticks.receive()
    count = count + value
}
ticks.close()
output(count)
"#;
    let c = generate(source).unwrap();
    let start = c.find("static void SK_INTERRUPT_ATTR __sku_").unwrap();
    let end = c[start..].find("\n}\n").unwrap() + start;
    let handler = &c[start..end];
    assert!(handler.contains("sk_channel_try_send_raw("));
    assert!(
        !handler.contains("sk_temp_begin")
            && !handler.contains("calloc(")
            && !handler.contains("sk_debug_probe")
    );
    run(source, &["3"]);
}

#[test]
fn interrupt_capture_keeps_closed_channel_alive_after_owning_binding_is_moved() {
    run(
        r#"
fn discard(move Channel(Int) values) { values.close() }
Channel(Int) ticks = channel(2)
Interrupt timer = interrupts.periodic(1ms)
on interrupt timer { ticks.try_send(1) }
discard(move ticks)
sleep(20ms)
output("closed")
"#,
        &["closed"],
    );
}

#[test]
fn destruction_cancels_long_and_i64_max_period_without_waiting_for_the_period() {
    for period in ["1h", "9223372036854775807ns"] {
        run(
            &format!(
                "Interrupt timer = interrupts.periodic({period})\non interrupt timer {{ pass }}\noutput(\"done\")"
            ),
            &["done"],
        );
    }
}

#[test]
fn duplicate_binding_has_existing_runtime_error_code_and_no_silent_replacement() {
    let c=generate("Interrupt timer = interrupts.periodic(1ms)\non interrupt timer { pass }\non interrupt timer { pass }").unwrap();
    let Some(cc) = support::compiler() else {
        return;
    };
    let workspace = support::Workspace::new();
    let exe = support::build(&cc, &c, &workspace.0, &[]).unwrap();
    let result = support::execute(&exe, &workspace.0, &[], "");
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("SC-RT-320"));
}

#[test]
fn managed_or_blocking_interrupt_payload_operations_are_frontend_errors() {
    for source in [
        "Interrupt timer = interrupts.periodic(1ms)\non interrupt timer { output(1) }",
        "Interrupt timer = interrupts.periodic(1ms)\non interrupt timer { sleep(1ms) }",
        "Channel(Text) values = channel(1)\nInterrupt timer = interrupts.periodic(1ms)\non interrupt timer { values.try_send(\"text\") }",
        "Channel(Int) values = channel(1)\nInterrupt timer = interrupts.periodic(1ms)\non interrupt timer { values.send(1) }",
    ] {
        let error = match generate(source) {
            Err(error) => error,
            Ok(_) => panic!("source accepted: {source}"),
        };
        assert!(error.contains("SC-SEM-"), "{error}");
    }
}
