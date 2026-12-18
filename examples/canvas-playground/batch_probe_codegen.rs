use v01::{codegen::transpile_canvas_batch_probe_to_c, lexer::lex, parser::parse_program};

pub fn source_with_sprites(source: &str) -> String {
    let source = source.replace("\r\n", "\n");
    let entry = source
        .strip_prefix("import \"./sprites.skd\"\n")
        .unwrap_or(&source);
    format!(
        "{}\n{entry}",
        include_str!("src/sprites.skd").replace("\r\n", "\n")
    )
}

fn replace_one(text: &mut String, needle: &str, replacement: &str) -> Result<(), String> {
    if text.matches(needle).count() != 1 {
        return Err(format!("batch probe expected one occurrence of {needle:?}"));
    }
    *text = text.replacen(needle, replacement, 1);
    Ok(())
}

pub fn generate_probe(
    source: &str,
    driver: Option<&str>,
    define: Option<&str>,
) -> Result<(String, String), String> {
    let mut skadi = source_with_sprites(source);
    let headless_verify = define == Some("SK_BATCH_PROBE_HEADLESS");
    let headless_bench = define == Some("SK_BATCH_PROBE_HEADLESS_BENCH");
    if headless_verify {
        replace_one(
            &mut skadi,
            "new ImageFilter sprite_filter = filter",
            r#"new ImageFilter sprite_filter = filter
    if index mod 2 == 1 {
        if filter == ImageFilter.Nearest {
            sprite_filter = ImageFilter.Linear
        } else {
            sprite_filter = ImageFilter.Nearest
        }
    }"#,
        )?;
        replace_one(
            &mut skadi,
            "new Vec2 pivot = {x = 0.5, y = 0.5}",
            "new Vec2 pivot = {x = (index mod 3) / 2.0, y = ((index div 3) mod 3) / 2.0}",
        )?;
    }
    if let Some(driver) = driver {
        let entry = skadi
            .find("\nfn run_playground(")
            .ok_or("missing Canvas playground script entry")?;
        skadi.truncate(entry + 1);
        skadi.push_str(&driver.replace("\r\n", "\n"));
        if headless_bench {
            replace_one(
                &mut skadi,
                "external fn batch_bench_done() returns Bool",
                "external fn batch_bench_done() returns Bool\nexternal fn batch_bench_end_headless_frame()",
            )?;
            replace_one(
                &mut skadi,
                "Window window = windows.open(\"Skadi - Canvas batch A/B\", 960, 540)\n",
                "",
            )?;
            replace_one(
                &mut skadi,
                "while window.is_open() and not batch_bench_done()",
                "while not batch_bench_done()",
            )?;
            replace_one(
                &mut skadi,
                "window.present(edit frame) on error { break }",
                "batch_bench_end_headless_frame()",
            )?;
        }
        let entry = skadi
            .find("\nnew Image atlas = ")
            .ok_or("missing Canvas playground driver entry")?
            + 1;
        let scene = skadi.split_off(entry);
        skadi.push_str("fn run_probe_scene() returns Int {\n");
        for line in scene.lines() {
            skadi.push_str("    ");
            skadi.push_str(line);
            skadi.push('\n');
        }
        skadi.push_str("    return 0\n}\n\n");
        if !headless_verify && !headless_bench {
            skadi.push_str(
                r#"Task(Int) rendering = run run_probe_scene()
new Int status = wait rendering
return status
"#,
            );
        } else {
            skadi.push_str("return run_probe_scene()\n");
        }
    }
    let program = parse_program(&lex(&skadi).map_err(|error| error.to_string())?)?;
    let mut c = transpile_canvas_batch_probe_to_c(&program, include_str!("batch_probe.c"))?.c_code;
    if let Some(define) = define {
        c.insert_str(0, &format!("#define {define} 1\n"));
    }
    Ok((skadi, c))
}
