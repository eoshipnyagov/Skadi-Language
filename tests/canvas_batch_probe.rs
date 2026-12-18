#[path = "../examples/canvas-playground/batch_probe_codegen.rs"]
mod batch_probe_codegen;
mod support;

const PLAYGROUND: &str = include_str!("../examples/canvas-playground/src/main.skd");
const HEADLESS: &str = include_str!("../examples/canvas-playground/batch_probe_headless.skd");
const HEADLESS_MODE: Option<&str> = Some("SK_BATCH_PROBE_HEADLESS");

#[test]
fn canvas_batch_probe_rejects_an_incompatible_sprite_record() {
    use v01::{codegen, lexer::lex, parser::parse_program};

    let source = r#"
struct SpriteDraw { Rect source Rect destination Angle angle Float pivot ImageFilter filter }
fn submit_probe(edit Canvas frame, view Image atlas, view SpriteDraw List commands, Int count) {}
"#;
    let program = parse_program(&lex(source).unwrap()).unwrap();
    assert!(
        codegen::transpile_unicode_program_to_c_with_options(&program, Default::default()).is_ok()
    );
    let result = codegen::transpile_canvas_batch_probe_to_c(&program, "");
    assert!(matches!(result, Err(error) if error.contains("missing or invalid field 'pivot'")));

    let source = source.replace("fn submit_probe", "fn unused_submit");
    let program = parse_program(&lex(&source).unwrap()).unwrap();
    let result = codegen::transpile_canvas_batch_probe_to_c(&program, "");
    assert!(matches!(result, Err(error) if error.contains("requires a submit_probe function")));
}

#[test]
fn headless_bench_accepts_windows_line_endings() {
    let source = include_str!("../examples/canvas-playground/src/main.skd").replace("\r\n", "\n");
    let driver =
        include_str!("../examples/canvas-playground/batch_probe_bench.skd").replace("\r\n", "\n");
    let mode = Some("SK_BATCH_PROBE_HEADLESS_BENCH");
    let expected = batch_probe_codegen::generate_probe(&source, Some(&driver), mode).unwrap();
    let actual = batch_probe_codegen::generate_probe(
        &source.replace('\n', "\r\n"),
        Some(&driver.replace('\n', "\r\n")),
        mode,
    )
    .unwrap();
    assert!(
        actual == expected,
        "line endings changed generated Skadi or C"
    );
}

#[test]
fn generated_skadi_batch_matches_sequential_without_a_window() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let (skadi, c) = batch_probe_codegen::generate_probe(PLAYGROUND, Some(HEADLESS), HEADLESS_MODE)
        .expect("generate headless Skadi batch probe");
    let workspace = support::Workspace::new();
    std::fs::create_dir(workspace.0.join("assets")).unwrap();
    std::fs::write(
        workspace.0.join("assets/atlas.rgba"),
        include_bytes!("../examples/canvas-playground/assets/atlas.rgba"),
    )
    .unwrap();
    // Compare the batch and sequential renderers at the same optimization
    // level; pixel checksums are not a cross-compiler-flags contract.
    let baseline = support::build(&cc, &c, &workspace.0, &["-O2"]).unwrap();
    let baseline = support::execute(&baseline, &workspace.0, &[], "");
    assert!(
        baseline.status.success(),
        "{}",
        String::from_utf8_lossy(&baseline.stderr)
    );
    let stdout = String::from_utf8_lossy(&baseline.stdout);
    let expected: Vec<_> = stdout.lines().collect();
    assert_eq!(expected.len(), 14);
    assert_eq!(
        expected[13],
        "Skadi batch probe passed: 13 headless frames match sequential drawing"
    );
    assert!(
        expected[..13]
            .iter()
            .all(|line| line.parse::<u64>().is_ok())
    );
    for flags in [
        vec!["-O2"],
        vec!["-O2", "-DSK_BATCH_PROBE_WORKERS=0"],
        vec!["-O2", "-DSK_IMAGE_BATCH_NO_THREADS"],
        vec![
            "-O2",
            "-DSK_IMAGE_TILE_WIDTH=64",
            "-DSK_IMAGE_TILE_HEIGHT=64",
        ],
        vec![
            "-O2",
            "-DSK_IMAGE_TILE_WIDTH=128",
            "-DSK_IMAGE_TILE_HEIGHT=32",
        ],
        vec![
            "-O2",
            "-DSK_IMAGE_TILE_WIDTH=32",
            "-DSK_IMAGE_TILE_HEIGHT=128",
        ],
        vec![
            "-O2",
            "-DSK_IMAGE_TILE_WIDTH=64",
            "-DSK_IMAGE_TILE_HEIGHT=128",
        ],
        vec![
            "-O2",
            "-DSK_IMAGE_TILE_WIDTH=128",
            "-DSK_IMAGE_TILE_HEIGHT=128",
        ],
    ] {
        eprintln!("canvas batch probe flags: {flags:?}");
        let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &expected);
    }

    use v01::{codegen::transpile_canvas_batch_probe_to_c, lexer::lex, parser::parse_program};
    let program = parse_program(&lex(&skadi).unwrap()).unwrap();
    let direct = transpile_canvas_batch_probe_to_c(&program, "").unwrap();
    let exe = support::build(&cc, &direct.c_code, &workspace.0, &["-O2"]).unwrap();
    support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &expected);

    let scene = skadi
        .strip_suffix("return run_probe_scene()\n")
        .expect("headless entry point");
    let concurrent = format!(
        "{scene}{}",
        r#"
Task(Int) first = run run_probe_scene()
Task(Int) second = run run_probe_scene()
new Int first_status = wait first
new Int second_status = wait second
return first_status + second_status
"#
    );
    let program = parse_program(&lex(&concurrent).unwrap()).unwrap();
    let generated = transpile_canvas_batch_probe_to_c(
        &program,
        include_str!("../examples/canvas-playground/batch_probe.c"),
    )
    .unwrap();
    let c = format!("#define SK_BATCH_PROBE_HEADLESS 1\n{}", generated.c_code);
    let exe = support::build(
        &cc,
        &c,
        &workspace.0,
        &["-O2", "-DSK_BATCH_PROBE_WORKERS=2"],
    )
    .unwrap();
    let run = support::execute(&exe, &workspace.0, &[], "");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let stdout = String::from_utf8(run.stdout).unwrap();
    let mut actual: Vec<_> = stdout.lines().collect();
    let mut both = [expected.as_slice(), expected.as_slice()].concat();
    actual.sort_unstable();
    both.sort_unstable();
    assert_eq!(actual, both);
}
