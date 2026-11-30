//! Exercise the internal Canvas batch executor in a real Win32 window.
#[path = "../src/codegen/runtime_visual.rs"]
mod runtime_visual;

use std::{env, fs, path::Path, process::Command};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if !cfg!(windows) {
        return Err("the Canvas batch benchmark requires Win32".into());
    }
    if env::args_os().len() != 1 {
        return Err("usage: cargo run --example canvas_image_batch_bench".into());
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let playground = root.join("examples/canvas-playground");
    let dir = playground.join("build/batch-bench");
    fs::create_dir_all(&dir)?;
    let source = dir.join("bench.c");
    let exe = dir.join("bench.exe");

    let mut c = String::from(
        "#include <stdint.h>\n#include <stdbool.h>\n#include <stdio.h>\n#include <stdlib.h>\n\
         #include <string.h>\n#include <math.h>\n#include <windows.h>\n\
         #define SK_THREAD_LOCAL _Thread_local\n\
         typedef int64_t SkInt;\ntypedef struct { float x, y; } Vec2;\n",
    );
    runtime_visual::emit_visual_runtime(&mut c, true);
    c.push_str(include_str!("../src/codegen/canvas_image.c"));
    c.push_str(include_str!("../src/codegen/canvas_image_batch.c"));
    c.push_str(include_str!("canvas-playground/batch_bench.c"));
    fs::write(&source, c)?;

    let cc = env::var_os("CC").unwrap_or_else(|| "gcc".into());
    let status = Command::new(cc)
        .arg(source)
        .arg("-o")
        .arg(&exe)
        .args(["-lgdi32", "-luser32", "-lm"])
        .status()?;
    if !status.success() {
        return Err(format!("C compilation failed: {status}").into());
    }
    let status = Command::new(exe).current_dir(playground).status()?;
    if !status.success() {
        return Err(format!("Canvas batch benchmark failed: {status}").into());
    }
    Ok(())
}
