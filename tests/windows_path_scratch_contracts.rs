#![cfg(windows)]

#[path = "support/memory_probe.rs"]
mod probe;
mod support;

use std::fmt::Write;

const HOOK: &str = r#"
static int64_t wp_sizing, wp_fill;
int64_t wp_calls(int fill) { return fill ? wp_fill : wp_sizing; }
static int WINAPI wp_convert(UINT page, DWORD flags, LPCCH in, int bytes, LPWSTR out, int cap) {
    if (mp_active) { if (cap) ++wp_fill; else ++wp_sizing; }
    return MultiByteToWideChar(page, flags, in, bytes, out, cap);
}
#define MultiByteToWideChar wp_convert
"#;

fn generate(source: &str) -> String {
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap();
    v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
        .unwrap_or_else(|error| panic!("{error}\n{source}"))
        .c_code
}

fn run(timing: bool) {
    let root = std::env::var_os("SKADI_WIN_PATH_REPORT").map(std::path::PathBuf::from);
    if timing && root.is_none() {
        return;
    }
    let Some(cc) = support::compiler() else {
        return;
    };
    let repeat = if timing { 256 } else { 32 };
    let mut csv = if timing {
        "scenario,repeat,internal_ns\n".to_owned()
    } else {
        format!(
            "scenario,opt,repeat,sizing,fill,{}\n",
            probe::METRICS.join(",")
        )
    };
    for (name, dir) in [
        ("short", "a".repeat(32)),
        ("edge", "a".repeat(125)),
        ("over_edge", "a".repeat(126)),
        ("long", "a".repeat(130)),
        ("multibyte", format!("{}🙂", "Я".repeat(79))),
    ] {
        let (decl, begin, end, print) = if timing {
            (
                String::new(),
                "new Time start = now()",
                "new Duration spent = elapsed(start)",
                "output(as_nanoseconds(spent))".into(),
            )
        } else {
            (
                format!(
                    "{}external fn wp_calls(i32 fill) returns i64\n",
                    probe::DECLARATIONS
                ),
                "mp_begin()",
                "mp_end()",
                format!(
                    "output(wp_calls(0))\noutput(wp_calls(1))\n{}",
                    (0..probe::METRICS.len())
                        .map(|i| format!("output(mp_read({i}))\n"))
                        .collect::<String>()
                ),
            )
        };
        let source = format!(
            r#"{decl}
fn main() returns Int {{
    Memory arena = memory(1mb)
    new Path dir = "{dir}"
    new Path file_path = "{dir}/x"
    {begin}
    place in arena {{
        iterate range({repeat}) as i {{
            if not fs.is_dir(dir) {{ return 1 }}
            new File file = fs.open(file_path, FileMode.Read) on error {{ return 2 }}
            file.close() on error {{ return 3 }}
            new Path List names = fs.list(dir) on error {{ return 4 }}
            if len(names) != 1 or names[0] != "x" {{ return 5 }}
        }}
    }} on error {{ return 6 }}
    {end}
    {print}
    return 0
}}
"#
        );
        let c = generate(&source);
        let c = if timing {
            c
        } else {
            let c = probe::instrument(&c);
            assert_eq!(c.matches("#include <fcntl.h>").count(), 1);
            c.replacen(
                "#include <fcntl.h>",
                &format!("#include <fcntl.h>\n{HOOK}"),
                1,
            )
        };
        let opts = if timing {
            &["-O2"][..]
        } else {
            &["-O0", "-O2"][..]
        };
        for opt in opts {
            let ws = support::Workspace::new();
            std::fs::create_dir(ws.0.join(&dir)).unwrap();
            std::fs::write(ws.0.join(&dir).join("x"), b"ok").unwrap();
            let exe = support::build(&cc, &c, &ws.0, &[*opt]).unwrap();
            let mut times = Vec::new();
            for sample in 0..if timing { 6 } else { 1 } {
                let result = support::execute(&exe, &ws.0, &[], "");
                assert!(
                    result.status.success(),
                    "{name}: {} {}",
                    result.status,
                    String::from_utf8_lossy(&result.stderr)
                );
                let stdout = String::from_utf8(result.stdout).unwrap();
                if timing {
                    if sample > 0 {
                        times.push(stdout.trim().parse::<u64>().unwrap());
                    }
                } else {
                    let m: Vec<usize> = stdout.lines().map(|line| line.parse().unwrap()).collect();
                    assert_eq!(m.len(), probe::METRICS.len() + 2);
                    let (sizing, scratch) = match name {
                        "short" | "edge" => (0, 0),
                        "over_edge" => (2, 2),
                        "long" => (3, 3),
                        "multibyte" => (3, 0),
                        _ => unreachable!(),
                    };
                    assert_eq!(&m[..2], &[repeat * sizing, repeat * 3], "{name}");
                    assert_eq!(&m[2..5], &[0, 0, 0], "no host fallback");
                    assert_eq!(
                        m[5],
                        repeat * (scratch + 2),
                        "entry and backing still allocate"
                    );
                    writeln!(
                        csv,
                        "{name},{opt},{repeat},{}",
                        stdout.lines().collect::<Vec<_>>().join(",")
                    )
                    .unwrap();
                }
            }
            if timing {
                times.sort_unstable();
                writeln!(csv, "{name},{repeat},{}", times[2]).unwrap();
            }
        }
        if let Some(root) = &root {
            std::fs::create_dir_all(root).unwrap();
            let kind = if timing { "timing" } else { "probe" };
            std::fs::write(root.join(format!("{name}-{kind}.c")), c).unwrap();
        }
    }
    eprint!("{csv}");
    if let Some(root) = root {
        std::fs::write(
            root.join(if timing { "timing.csv" } else { "probe.csv" }),
            csv,
        )
        .unwrap();
    }
}

#[test]
fn win32_path_scratch_budget() {
    run(false);
}

#[test]
fn report_win32_path_scratch_timing() {
    run(true);
}

#[test]
fn short_paths_fit_small_region_but_long_fallback_respects_oom() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let long = "a".repeat(130);
    let source = format!(
        r#"
new Path long = "{long}/x"
new Path bad = "\x80"
new Text previous = "old"
previous = read(bad) on error {{ output("invalid") }}
output(previous)
Memory tiny = memory(64b)
place in tiny {{
    iterate range(32) as i {{
        new File file = fs.open("x", FileMode.Read) on error {{ return 1 }}
        file.close() on error {{ return 2 }}
    }}
}} on error {{ return 3 }}
place in tiny {{
    new File file = fs.open(long, FileMode.Read) on error {{ output("long failed")
        return 0 }}
    file.close() on error {{ return 4 }}
    return 5
}} on error {{ output("long failed") }}
"#
    );
    let c = support::check_heap_allocations_at_exit(&generate(&source));
    for opt in ["-O0", "-O2"] {
        let ws = support::Workspace::new();
        std::fs::write(ws.0.join("x"), "").unwrap();
        std::fs::create_dir(ws.0.join(&long)).unwrap();
        std::fs::write(ws.0.join(&long).join("x"), "").unwrap();
        let exe = support::build(&cc, &c, &ws.0, &[opt]).unwrap();
        support::assert_lines(
            &support::execute(&exe, &ws.0, &[], ""),
            &["invalid", "old", "long failed"],
        );
    }
}
