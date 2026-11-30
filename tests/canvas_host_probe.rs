#[path = "../src/codegen/runtime_visual.rs"]
mod runtime_visual;
mod support;

#[test]
fn headless_host_exchanges_frames_with_a_skadi_task() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let program = support::frontend(include_str!("fixtures/canvas_host_probe.skd")).unwrap();
    let mut c =
        v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
            .unwrap()
            .c_code;
    runtime_visual::emit_visual_runtime(&mut c, false);
    c.push_str(include_str!("../examples/canvas-host/frame_exchange.c"));
    c.push('\n');
    c.push_str(include_str!("fixtures/canvas_host_probe.c"));
    for flags in [&["-O0"][..], &["-O2"][..]] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, flags).unwrap();
        support::assert_lines(
            &support::execute(&exe, &workspace.0, &[], ""),
            &["canvas host probe passed"],
        );
    }
}
