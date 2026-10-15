mod support;

#[test]
fn applied_scalar_operations_do_not_allocate_at_small_or_large_iteration_counts() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let source = r#"
fn compute(Int count) returns Float {
    new Vec2 a = {x = 0.0, y = 0.0}
    new Vec2 b = {x = 1.0, y = 1.0}
    new Int i = 0
    while i < count {
        new Duration step = duration_from_seconds(0.25) on error { return 0.0 }
        new Angle angle = lerp_angle(350deg, 10deg, step / 1s)
        a = rotate(lerp(a, b, 0.5), angle_delta(angle, angle))
        i++
    }
    return a.x
}
output(compute(ITERATIONS) > 0.0)
"#;
    for count in [1, 4096] {
        let program = v01::parser::parse_program(
            &v01::lexer::lex(&source.replace("ITERATIONS", &count.to_string())).unwrap(),
        )
        .unwrap();
        let mut c =
            v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
                .unwrap()
                .c_code;
        let body = c.find("*__sku_out) {\n").unwrap() + "*__sku_out) {\n".len();
        c.insert_str(body, "sk_test_active = true;\n");
        let allocation = "static void *sk_unicode_memory_allocate(void *context, size_t bytes) {";
        assert!(c.contains(allocation));
        let c = c
            .replace(
                allocation,
                &format!("static bool sk_test_active;\n{allocation}\nif (sk_test_active) abort();"),
            )
            .replace(
                "*__sku_out = __sku_",
                "sk_test_active = false; *__sku_out = __sku_",
            );
        for opt in ["-O0", "-O2"] {
            let workspace = support::Workspace::new();
            let exe = support::build(
                &cc,
                &support::check_heap_allocations_at_exit(&c),
                &workspace.0,
                &[opt],
            )
            .unwrap();
            support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["true"]);
        }
    }
}
