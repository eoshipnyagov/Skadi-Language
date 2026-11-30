//! Build and run the internal SDL3 Canvas host prototype.
#[path = "../src/codegen/runtime_visual.rs"]
mod runtime_visual;
#[path = "../tests/support/mod.rs"]
mod support;

use std::process::Command;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let pkg = Command::new("pkg-config")
        .args(["--cflags", "--libs", "sdl3"])
        .output()?;
    if !pkg.status.success() {
        return Err(format!(
            "SDL3 development package required: {}",
            String::from_utf8_lossy(&pkg.stderr)
        )
        .into());
    }
    let linker_flags = String::from_utf8(pkg.stdout)?;
    let mut flags = vec!["-O2"];
    flags.extend(linker_flags.split_whitespace());
    let program = support::frontend(include_str!("canvas-host/sdl_scene.skd"))?;
    let mut c =
        v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())?
            .c_code;
    runtime_visual::emit_visual_runtime(&mut c, false);
    c.push_str(include_str!("canvas-host/frame_exchange.c"));
    c.push('\n');
    c.push_str(include_str!("canvas-host/sdl_host.c"));
    let cc = support::compiler().ok_or("no C compiler")?;
    let workspace = support::Workspace::new();
    let exe = support::build(&cc, &c, &workspace.0, &flags)?;
    if !Command::new(exe).status()?.success() {
        return Err("Canvas SDL host probe failed".into());
    }
    Ok(())
}
