//! Internal Canvas batch verification and benchmark launcher.
use std::{env, fs, path::Path, process::Command};
#[path = "canvas-playground/batch_probe_codegen.rs"]
mod batch_probe_codegen;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    let playground = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/canvas-playground");
    let verify_cli = args == ["--prepare-cli-verify"];
    if verify_cli || args == ["--prepare-cli-bench"] {
        let source = batch_probe_codegen::source_with_sprites(&fs::read_to_string(
            playground.join("src/main.skd"),
        )?);
        let (shared, _) = source
            .split_once("\nfn run_playground(")
            .ok_or("missing Canvas playground script entry")?;
        let driver = include_str!("canvas-playground/batch_cli_bench.skd");
        let project = playground.join(if verify_cli {
            "build/cli-verify"
        } else {
            "build/cli-bench"
        });
        fs::create_dir_all(project.join("src"))?;
        fs::create_dir_all(project.join("assets"))?;
        fs::write(
            project.join("src/main.skd"),
            format!("{shared}\n{driver}\nreturn run_cli_probe({verify_cli})\n"),
        )?;
        fs::copy(playground.join("Skadi.toml"), project.join("Skadi.toml"))?;
        fs::copy(
            playground.join("assets/atlas.rgba"),
            project.join("assets/atlas.rgba"),
        )?;
        println!("{}", project.display());
        return Ok(());
    }
    let (define, mut options) = match args.as_slice() {
        [flag, rest @ ..] if flag == "--verify" => (Some("SK_BATCH_PROBE_VERIFY"), rest),
        [flag, rest @ ..] if flag == "--verify-headless" => (Some("SK_BATCH_PROBE_HEADLESS"), rest),
        [flag, rest @ ..] if flag == "--bench" => (Some("SK_BATCH_PROBE_BENCH"), rest),
        [flag, rest @ ..] if flag == "--bench-headless" => {
            (Some("SK_BATCH_PROBE_HEADLESS_BENCH"), rest)
        }
        _ => (None, args.as_slice()),
    };
    let headless_verify = define == Some("SK_BATCH_PROBE_HEADLESS");
    let headless_bench = define == Some("SK_BATCH_PROBE_HEADLESS_BENCH");
    let verify = headless_verify || define == Some("SK_BATCH_PROBE_VERIFY");
    let headless = headless_verify || headless_bench;
    let bench = headless_bench || define == Some("SK_BATCH_PROBE_BENCH");
    let mut workers = None;
    let mut tile = None;
    let mut optimized = false;
    while !options.is_empty() {
        options = match options {
            [flag, rest @ ..] if flag == "--optimized" && !optimized => {
                optimized = true;
                rest
            }
            [flag, value, rest @ ..] if flag == "--workers" && workers.is_none() => {
                workers = Some(
                    value.parse::<u8>().ok().filter(|count| *count <= 5)
                        .ok_or("--workers expects an integer from 0 to 5")?,
                );
                rest
            }
            [flag, value, rest @ ..] if flag == "--tile" && tile.is_none() => {
                let dimension = |value: &str| {
                    value.parse::<u16>().ok().filter(|n| matches!(n, 32 | 64 | 128))
                };
                tile = Some(
                    value.split_once('x')
                        .and_then(|(width, height)| Some((dimension(width)?, dimension(height)?)))
                        .ok_or("--tile expects WIDTHxHEIGHT with each dimension 32, 64, or 128")?,
                );
                rest
            }
            _ => return Err(
                "usage: cargo run --example canvas_playground_batch_probe -- [--prepare-cli-bench | --prepare-cli-verify]\n       cargo run --example canvas_playground_batch_probe -- [--verify | --verify-headless | --bench | --bench-headless] [--optimized] [--tile WIDTHxHEIGHT] [--workers N]"
                    .into(),
            ),
        };
    }
    if !headless && !cfg!(windows) {
        return Err("window modes require Win32; use --verify-headless or --bench-headless".into());
    }
    let dir = playground.join(if headless {
        "build/batch-probe-headless"
    } else {
        "build/batch-probe"
    });
    fs::create_dir_all(&dir)?;
    let source = playground.join("src/main.skd");
    let driver = if headless_verify {
        Some(include_str!("canvas-playground/batch_probe_headless.skd"))
    } else {
        bench.then_some(include_str!("canvas-playground/batch_probe_bench.skd"))
    };
    let (skadi, c) =
        batch_probe_codegen::generate_probe(&fs::read_to_string(source)?, driver, define)?;
    fs::write(dir.join("probe.skd"), skadi)?;
    let source = dir.join("probe.c");
    let exe = dir.join(format!("probe{}", env::consts::EXE_SUFFIX));
    fs::write(&source, c)?;
    let cc = env::var_os("CC").unwrap_or_else(|| "gcc".into());
    let mut compile = Command::new(cc);
    compile.arg(source).arg("-o").arg(&exe).arg("-lm");
    if optimized {
        compile.args(["-O2", "-DSK_BATCH_PROBE_C_OPT=2"]);
    } else {
        compile.arg("-O0");
    }
    if let Some(workers) = workers {
        compile.arg(format!("-DSK_BATCH_PROBE_WORKERS={workers}"));
    }
    if let Some((width, height)) = tile {
        compile.arg(format!("-DSK_IMAGE_TILE_WIDTH={width}"));
        compile.arg(format!("-DSK_IMAGE_TILE_HEIGHT={height}"));
    }
    if !headless {
        compile.args(["-lgdi32", "-luser32"]);
    } else if cfg!(unix) {
        compile.arg("-pthread");
    }
    let status = compile.status()?;
    if !status.success() {
        return Err(format!("C compilation failed: {status}").into());
    }
    let mut run = Command::new(exe);
    run.current_dir(playground);
    let status = if verify {
        let output = run.output()?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        print!("{stdout}");
        eprint!("{}", String::from_utf8_lossy(&output.stderr));
        if output.status.success() && !stdout.contains("Skadi batch probe passed:") {
            return Err("Skadi batch probe closed before verification completed".into());
        }
        output.status
    } else {
        run.status()?
    };
    if !status.success() {
        return Err(format!("Skadi batch probe failed: {status}").into());
    }
    Ok(())
}
