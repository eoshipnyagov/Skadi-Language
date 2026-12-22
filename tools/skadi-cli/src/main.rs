mod actions;
mod commands;
mod debug_session;
mod embedded;
mod git_status;
mod pipeline;
mod process_io;
mod project;
mod targets;
mod tui;
mod tui_palette;

use std::env;

fn help_text() -> String {
    [
        concat!("skadi v", env!("CARGO_PKG_VERSION")),
        concat!("Canonical CLI workflow for Skadi v", env!("CARGO_PKG_VERSION"), "."),
        "Default backend: Unicode Text carrier; target restrictions are coded errors (no fallback).",
        "Usage:",
        "  skadi <command> [args]",
        "",
        "Commands:",
        "  new <name>         Create a new Skadi project",
        "  init               Initialize Skadi project in current directory",
        "  check              Run frontend checks",
        "  analyze [--json]   Explain lifecycle and blocking behavior",
        "  build [--target name] [--cc compiler]  Build project",
        "  run [--target name] [--cc compiler] [-- <args>]  Build and run project",
        "  debug [-b file.skd:line] [--cc compiler]  Build and debug project",
        "  quick-run <file.skd> [--cc compiler] [-- <args>]  Run one file",
        "  embedded <command>  Prepare, build, flash, or monitor an ESP-IDF project",
        "  target list        List supported targets",
        "  tui                Full-screen interactive workflow",
        "  format [--check] [path ...]  Format Skadi source files",
        "  doctor             Verify toolchain environment",
        "",
        "Options:",
        "  -V, --version      Print release version",
        "  -h, --help         Show this help",
    ]
    .join("\n")
}

fn print_help() {
    println!("{}", help_text());
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let Some(cmd) = args.get(1).map(|s| s.as_str()) else {
        print_help();
        return;
    };

    let result = match cmd {
        "new" | "init" | "check" | "build" | "run" | "format" | "doctor" | "target"
        | "embedded"
            if args
                .get(2)
                .is_some_and(|arg| matches!(arg.as_str(), "--help" | "-h")) =>
        {
            print_help();
            Ok(())
        }
        "new" => commands::new_cmd::run(&args[2..]),
        "init" => commands::init_cmd::run(&args[2..]),
        "check" => commands::check_cmd::run(&args[2..]),
        "analyze" => commands::analyze_cmd::run(&args[2..]),
        "build" => commands::build_cmd::run(&args[2..]),
        "run" => commands::run_cmd::run(&args[2..]),
        "debug" => commands::debug_cmd::run(&args[2..]),
        "quick-run" => commands::quick_run_cmd::run(&args[2..]),
        "embedded" => commands::embedded_cmd::run(&args[2..]),
        "target" => commands::target_cmd::run(&args[2..]),
        "tui" => commands::tui_cmd::run(&args[2..]),
        "format" => commands::format_cmd::run(&args[2..]),
        "doctor" => commands::doctor_cmd::run(&args[2..]),
        "--version" | "-V" => {
            println!("skadi {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        "help" | "--help" | "-h" => {
            print_help();
            Ok(())
        }
        _ => Err(format!("unknown command: {cmd}. Use 'skadi help'.")),
    };

    if let Err(err) = result {
        if cmd == "analyze" && args[2..].iter().any(|arg| arg == "--json") {
            println!("{err}");
        } else {
            eprintln!("error: {err}");
        }
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::help_text;

    #[test]
    fn help_text_mentions_release_identity_and_format_status() {
        let help = help_text();
        assert!(help.contains(concat!("skadi v", env!("CARGO_PKG_VERSION"))));
        assert!(help.contains(concat!(
            "Canonical CLI workflow for Skadi v",
            env!("CARGO_PKG_VERSION"),
            "."
        )));
        assert!(help.contains("target restrictions are coded errors (no fallback)"));
        assert!(!help.contains("partial rollout"));
        assert!(help.contains("skadi <command> [args]"));
        assert!(help.contains("-V, --version"));
        assert!(help.contains("format [--check] [path ...]  Format Skadi source files"));
        assert!(help.contains("quick-run <file.skd> [--cc compiler] [-- <args>]"));
        assert!(help.contains("embedded <command>"));
        assert!(help.contains("debug [-b file.skd:line] [--cc compiler]"));
        assert!(help.contains("build [--target name] [--cc compiler]"));
        assert!(help.contains("analyze [--json]"));
        assert!(help.contains("tui                Full-screen interactive workflow"));
    }
}
