//! Build and run the internal Canvas rotation demo without exposing a Skadi API.
#[path = "../src/codegen/runtime_visual.rs"]
mod runtime_visual;

use std::{env, fs, io, path::Path, process::Command};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if !cfg!(windows) {
        return Err("this demo requires the Win32 Canvas presenter".into());
    }
    let build_only = match env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [] => false,
        [flag] if flag == "--build-only" => true,
        _ => return Err("usage: cargo run --example canvas_image_window -- [--build-only]".into()),
    };
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/canvas-image-window");
    fs::create_dir_all(&dir)?;
    let source = dir.join("canvas-image-window.c");
    let exe = dir.join("canvas-image-window.exe");

    let mut c = String::from(
        "#include <stdint.h>\n#include <stdbool.h>\n#include <stdio.h>\n#include <stdlib.h>\n\
         #include <string.h>\n#include <math.h>\n#include <windows.h>\n\
         #define SK_THREAD_LOCAL _Thread_local\n\
         typedef int64_t SkInt;\ntypedef struct { float x, y; } Vec2;\n",
    );
    runtime_visual::emit_visual_runtime(&mut c, true);
    c.push_str(include_str!("../src/codegen/unicode_runtime.c"));
    c.push_str(include_str!("../src/codegen/canvas_text.c"));
    c.push_str(include_str!("../src/codegen/canvas_image.c"));
    c.push_str(include_str!("canvas-image-window/scene.c"));
    fs::write(&source, c)?;

    let cc = env::var_os("CC").unwrap_or_else(|| "gcc".into());
    let status = Command::new(&cc)
        .args(["-std=c11", "-O2"])
        .arg(&source)
        .arg("-o")
        .arg(&exe)
        .args(["-lgdi32", "-luser32", "-lm"])
        .status()
        .map_err(|error| io::Error::new(error.kind(), format!("cannot run {cc:?}: {error}")))?;
    if !status.success() {
        return Err(format!("C compilation failed: {status}").into());
    }
    println!("Built {}", exe.display());
    if !build_only {
        let status = Command::new(exe).status()?;
        if !status.success() {
            return Err(format!("Canvas demo failed: {status}").into());
        }
    }
    Ok(())
}
