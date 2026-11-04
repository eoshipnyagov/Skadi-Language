#[path = "support/record_probe.rs"]
mod probe;
mod support;

use std::fmt::Write;

const SCENE: &str = include_str!("../benchmarks/robot-logistics-cost.skd");

fn generate(source: &str) -> String {
    let ast = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap();
    v01::codegen::transpile_unicode_program_to_c_with_options(&ast, Default::default())
        .unwrap_or_else(|error| panic!("{error}\n{source}"))
        .c_code
}

fn scenario(carts: usize, route: usize, steps: usize) -> String {
    SCENE.replace(
        "scenario(96, 32, 160)",
        &format!("scenario({carts}, {route}, {steps})"),
    )
}

fn instrument(source: &str) -> String {
    let mut counters = "output(\"metrics\"".to_owned();
    for i in 0..probe::METRICS.len() {
        write!(counters, ", \",\", rp_read({i})").unwrap();
    }
    counters.push(')');
    format!(
        "{}{}",
        probe::DECLARATIONS,
        source
            .replace("// audit: begin", "rp_begin()")
            .replace("// audit: end", &format!("rp_end()\n{counters}"))
    )
}

fn expected(carts: usize, route: usize, steps: usize) -> String {
    let cursor = steps % route;
    let score: usize = (0..carts)
        .map(|id| id + (steps / route) * (id % 5 + 1) + 4 + (cursor * 3) % 97)
        .sum();
    let mut pixels = [[33_u8, 31, 29, 255]; 128 * 64];
    for id in 0..carts {
        let x = ((id % 32) * 4 + steps) % 128;
        let y = (id / 32) * 4;
        pixels[y * 128 + x] = [104, 189, 181, 255];
    }
    let hash = pixels
        .iter()
        .flatten()
        .fold(1469598103934665603_u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(1099511628211)
        });
    format!("scene,{score},{}", hash & 0x7fff_ffff)
}

fn execute(exe: &std::path::Path, ws: &support::Workspace, state: &str) -> String {
    let output = support::execute(exe, &ws.0, &[], "");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(stdout.lines().last(), Some(state), "{stdout}");
    stdout
}

#[test]
fn game_tick_prepares_one_owned_snapshot_per_indexed_cart() {
    let Some(cc) = support::compiler() else {
        return;
    };
    for (carts, route) in [(8, 4), (16, 32)] {
        let steps = 5;
        let c = probe::instrument(&generate(&instrument(&scenario(carts, route, steps))));
        let c = support::check_heap_allocations_at_exit(&c);
        for opt in ["-O0", "-O2"] {
            let ws = support::Workspace::new();
            let exe = support::build(&cc, &c, &ws.0, &[opt]).unwrap();
            let stdout = execute(&exe, &ws, &expected(carts, route, steps));
            let counters = stdout
                .lines()
                .find_map(|l| l.strip_prefix("metrics,"))
                .unwrap();
            let counters: Vec<usize> = counters.split(',').map(|v| v.parse().unwrap()).collect();
            let updates = carts * steps;
            assert_eq!(counters.len(), probe::METRICS.len());
            // Tick argument + render local, each with an independent route and name.
            assert_eq!(counters[0], 4 * updates);
            assert_eq!(counters[2], 2 * updates * (4 * route + 5));
            assert_eq!(counters[12], 2 * updates);
            // Return and write-back remain; index-to-destination takes must not recur.
            assert_eq!(counters[13], 2 * updates);
            assert_eq!(counters[11], 4 * updates);
        }
    }
}

#[test]
fn indexed_record_slots_preserve_order_nested_independence_and_oom_cleanup() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let c = generate(
        r#"
struct Route { Int List cells }
struct Cart { Int id Text name Route route }
fn select(edit Int calls) returns Int {
    calls++
    return 0
}
fn replace_fleet(edit Cart List fleet) returns Int {
    fleet = [{id = 20, name = "new", route = {cells = [8]}}]
    return 7
}
fn inspect(Cart item, Int extra) returns Int {
    item.route.cells[0] = 99
    output(item.name, "|", item.route.cells[0])
    return item.id + extra
}
fn later(view Text long_name) returns Int {
    output("later entered")
    new Text text = concat(long_name, long_name)
    return len(text)
}
new Cart List fleet = [{id = 10, name = "old", route = {cells = [3]}}]
new Int calls = 0
new Cart kept = fleet[select(edit calls)]
new Int result = inspect(fleet[select(edit calls)], replace_fleet(edit fleet))
output(result, "|", calls, "|", kept.route.cells[0])
new Cart List List matrix = [fleet]
new Cart copy = matrix[0][0]
copy.route.cells[0] = 33
new Cart original = matrix[0][0]
output(original.name, "|", original.route.cells[0], "|", copy.route.cells[0])
Memory tiny = memory(1b)
place in tiny {
    new Cart failed = fleet[0]
    output("unreachable")
} on error { output("copy caught") }
Memory partial = memory(512b)
new Text long_name = "LONG_NAME"
place in partial {
    output(inspect(fleet[0], later(view long_name)))
} on error { output("later caught") }
new Cart saved = fleet[0]
output(saved.name, "|", saved.route.cells[0])
"#
        .replace("LONG_NAME", &"x".repeat(512))
        .as_str(),
    );
    let c = support::check_heap_allocations_at_exit(&c).replace(
        "if (sk_test_allocations)",
        "if (sk_test_allocations || sk_temp_current || sk_text_readers || sk_mem_current())",
    );
    for opt in ["-O0", "-O2"] {
        let ws = support::Workspace::new();
        let exe = support::build(&cc, &c, &ws.0, &[opt]).unwrap();
        support::assert_lines(
            &support::execute(&exe, &ws.0, &[], ""),
            &[
                "old|99",
                "17|2|3",
                "new|8|33",
                "copy caught",
                "later entered",
                "later caught",
                "new|8",
            ],
        );
    }
}

#[test]
fn report_game_aggregate_cost() {
    let Some(root) = std::env::var_os("SKADI_GAME_COST_DIR").map(std::path::PathBuf::from) else {
        return;
    };
    assert!(support::audit_sanitizer_mode().is_none());
    let cc = support::compiler().expect("native compiler required");
    let replay = std::env::var_os("SKADI_GAME_COST_REPLAY").is_some();
    std::fs::create_dir_all(&root).unwrap();
    let mut metrics = format!("carts,route,steps,{}\n", probe::METRICS.join(","));
    let mut timings = "carts,route,steps,run,internal_ns,process_ns\n".to_owned();
    for (carts, route) in [(24, 32), (96, 4), (96, 32), (96, 128), (240, 32)] {
        let steps = 160;
        let source = scenario(carts, route, steps);
        let stem = format!("{carts}_{route}");
        let state = expected(carts, route, steps);
        let capture = root.join(format!("{stem}.skd"));
        if replay {
            assert_eq!(std::fs::read_to_string(capture).unwrap(), source);
        } else {
            std::fs::write(capture, &source).unwrap();
        }
        for kind in ["timing", "probe"] {
            let path = root.join(format!("{stem}_{kind}.c"));
            let c = if replay {
                std::fs::read_to_string(path).unwrap()
            } else {
                let c = if kind == "probe" {
                    probe::instrument(&generate(&instrument(&source)))
                } else {
                    generate(&source)
                };
                std::fs::write(path, &c).unwrap();
                c
            };
            let ws = support::Workspace::new();
            let exe = support::build(&cc, &c, &ws.0, &["-O2"]).unwrap();
            if kind == "probe" {
                let stdout = execute(&exe, &ws, &state);
                let counters = stdout
                    .lines()
                    .find_map(|l| l.strip_prefix("metrics,"))
                    .unwrap();
                writeln!(metrics, "{carts},{route},{steps},{counters}").unwrap();
            } else {
                execute(&exe, &ws, &state);
                for run in 0..5 {
                    let start = std::time::Instant::now();
                    let stdout = execute(&exe, &ws, &state);
                    let process = start.elapsed().as_nanos();
                    let nanos = stdout
                        .lines()
                        .find_map(|l| l.strip_prefix("elapsed,"))
                        .unwrap();
                    writeln!(timings, "{carts},{route},{steps},{run},{nanos},{process}").unwrap();
                }
            }
        }
    }
    std::fs::write(root.join("counters.csv"), metrics).unwrap();
    std::fs::write(root.join("timings.csv"), timings).unwrap();
    let version = std::process::Command::new(cc)
        .arg("--version")
        .output()
        .unwrap();
    std::fs::write(root.join("compiler.txt"), version.stdout).unwrap();
}
