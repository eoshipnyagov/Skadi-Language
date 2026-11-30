//! Opt-in measurements and semantic probes; no wall-clock CI thresholds.
#[path = "support/cost_probe.rs"]
mod cost_probe;
mod support;

use std::fmt::Write;

fn enabled() -> bool {
    std::env::var_os("SKADI_TYPE_AUDIT_REPORT").is_some()
}

fn output_root() -> std::path::PathBuf {
    std::env::var_os("SKADI_TYPE_AUDIT_OUTPUT_DIR").map_or_else(
        || std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/type-cost-audit-20261008"),
        std::path::PathBuf::from,
    )
}

fn observe(name: &str, n: usize, body: &str, expected: Option<&str>, flags: &[&str]) -> String {
    let cc = support::compiler().expect("native compiler required for cost report");
    let mut source = format!(
        "{}new Int List dependency = []\n{body}\n",
        cost_probe::DECLARATIONS
    );
    for index in 0..cost_probe::METRICS.len() {
        writeln!(source, "output(cost_read({index}))").unwrap();
    }
    let mut c = cost_probe::instrument(&support::generate(&source));
    if name == "canvas_offscreen" {
        let seam = "static void sk_canvas_blend_pixel(SkCanvas *canvas, int64_t x, int64_t y, SkColor source) {";
        assert_eq!(c.matches(seam).count(), 1);
        // storage_visits slot is unused here; repurpose it for attempted pixels.
        c = c.replace(seam, &format!("{seam}\n    cost_pixel_tick();"));
        c = format!(
            "void cost_pixel_tick(void);\n{c}\nvoid cost_pixel_tick(void) {{ ++cost_values[6]; }}\n"
        );
    }
    let workspace = support::Workspace::new();
    if name == "path_list" {
        let directory = workspace.0.join("entries");
        std::fs::create_dir(&directory).unwrap();
        for index in 0..n {
            std::fs::write(directory.join(format!("entry_{index:04}")), "").unwrap();
        }
    }
    let exe = support::build(&cc, &c, &workspace.0, flags).unwrap();
    let result = support::execute(&exe, &workspace.0, &[], "");
    assert!(
        result.status.success(),
        "{name}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let stdout = String::from_utf8(result.stdout).unwrap();
    let lines: Vec<_> = stdout.lines().collect();
    assert_eq!(lines.len(), 11, "{name}: {stdout}");
    if let Some(expected) = expected {
        assert_eq!(lines[0], expected, "{name}: semantic result");
    }
    let opt = if flags.is_empty() { "O0" } else { "O2" };
    let row = format!("{name},{n},{opt},{}\n", lines.join(","));
    eprint!("EXTENDED_COST {row}");
    row
}

#[test]
fn report_uncovered_type_operation_costs() {
    if !enabled() {
        eprintln!("Extended cost report NOT EXECUTED; set SKADI_TYPE_AUDIT_REPORT=1");
        return;
    }
    let mut csv = format!("scenario,n,opt,result,{}\n", cost_probe::METRICS.join(","));
    for flags in [vec![], vec!["-O2"]] {
        for n in [32, 128, 512] {
            let payload = "x".repeat(n);
            let source = format!(
                "fn query(Text text) returns Int {{ return len(text) }}\nnew Text text = \"{payload}\"\ncost_reset()\nnew Int sum = 0\nnew Int i = 0\nwhile i < {n} {{ sum = sum + query(text)\ni = i + 1 }}\ncost_end()\noutput(sum)"
            );
            csv.push_str(&observe(
                "text_parameter_len",
                n,
                &source,
                Some(&(n * n).to_string()),
                &flags,
            ));
            let source = format!(
                "new Text List words = [\"{payload}\"]\ncost_reset()\nnew Int sum = 0\nnew Int i = 0\nwhile i < {n} {{ sum = sum + len(words[0])\ni = i + 1 }}\ncost_end()\noutput(sum)"
            );
            csv.push_str(&observe(
                "text_list_element_len",
                n,
                &source,
                Some(&(n * n).to_string()),
                &flags,
            ));
            for mode in ["full", "closed"] {
                let setup = if mode == "full" {
                    "messages.send(\"occupied\")"
                } else {
                    "messages.close()"
                };
                let source = format!(
                    "new Text text = \"{payload}\"\nChannel(Text) messages = channel(1)\n{setup}\ncost_reset()\nnew Int rejected = 0\nnew Int i = 0\nwhile i < {n} {{ if not messages.try_send(text) {{ rejected = rejected + 1 }}\ni = i + 1 }}\ncost_end()\noutput(rejected)"
                );
                csv.push_str(&observe(
                    &format!("channel_rejected_{mode}"),
                    n,
                    &source,
                    Some(&n.to_string()),
                    &flags,
                ));
            }
            let source = format!(
                "struct Leaf {{ Int value }}\nstruct Container {{ Text payload\nLeaf leaf }}\nnew Container item = {{payload = \"{payload}\", leaf = {{value = 0}}}}\ncost_reset()\nnew Int i = 0\nwhile i < {n} {{ new Leaf changed = {{value = i}}\nitem.leaf = changed\ni = i + 1 }}\ncost_end()\nnew Leaf result = item.leaf\noutput(result.value)"
            );
            csv.push_str(&observe(
                "nested_scalar_field",
                n,
                &source,
                Some(&(n - 1).to_string()),
                &flags,
            ));
            let source = format!(
                "struct Leaf {{ Text value }}\nstruct Container {{ Text payload\nLeaf leaf }}\nnew Container item = {{payload = \"{payload}\", leaf = {{value = \"a\"}}}}\nnew Leaf changed = {{value = \"z\"}}\ncost_reset()\nnew Int i = 0\nwhile i < {n} {{ item.leaf = changed\ni = i + 1 }}\ncost_end()\noutput(len(item.payload))"
            );
            csv.push_str(&observe(
                "nested_text_field",
                n,
                &source,
                Some(&n.to_string()),
                &flags,
            ));
            let source = format!(
                "new File writer = fs.open(\"payload.txt\", FileMode.Write) on error {{ return 1 }}\nwriter.write(\"{payload}\") on error {{ return 2 }}\nwriter.close() on error {{ return 3 }}\nnew File reader = fs.open(\"payload.txt\", FileMode.Read) on error {{ return 4 }}\ncost_reset()\nnew Text contents = reader.read_all() on error {{ return 5 }}\nreader.close() on error {{ return 6 }}\ncost_end()\noutput(len(contents))"
            );
            csv.push_str(&observe(
                "file_read",
                n,
                &source,
                Some(&n.to_string()),
                &flags,
            ));
            let source = "cost_reset()\nnew Text List entries = fs.list(\"entries\")\ncost_end()\noutput(len(entries))";
            csv.push_str(&observe(
                "path_list",
                n,
                source,
                Some(&n.to_string()),
                &flags,
            ));
            let source = format!(
                "new Vec2 original = {{x = 3.0, y = 4.0}}\ncost_reset()\nnew Int count = 0\nnew Int i = 0\nwhile i < {n} {{ new Vec2 unit = normalize(original)\nif length(original) == 5.0 and unit.x > 0.59 and unit.x < 0.61 {{ count = count + 1 }}\ni = i + 1 }}\ncost_end()\noutput(count)"
            );
            csv.push_str(&observe(
                "vector_math",
                n,
                &source,
                Some(&n.to_string()),
                &flags,
            ));
            let source = format!(
                "Canvas frame = canvas(8, 8)\nframe.clear(Color.terminal_black)\nnew Int before = frame.checksum()\ncost_reset()\nframe.fill_rect(rect(1000.0, 1000.0, {n}.0, {n}.0), Color.terminal_white)\ncost_end()\noutput(before == frame.checksum())"
            );
            csv.push_str(&observe(
                "canvas_offscreen",
                n,
                &source,
                Some("true"),
                &flags,
            ));
        }
    }
    let path = output_root();
    std::fs::create_dir_all(&path).unwrap();
    std::fs::write(path.join("extended-counters.csv"), csv).unwrap();
}

#[test]
fn report_task_throughput_without_racy_counters() {
    if !enabled() {
        return;
    }
    let cc = support::compiler().expect("native compiler required");
    let mut csv = String::from("scenario,n,opt,internal_ns\n");
    for flags in [vec![], vec!["-O2"]] {
        for n in [32usize, 128, 512] {
            for text_payload in [false, true] {
                let (name, definitions, task, expected) = if text_payload {
                    (
                        "task_text_struct",
                        format!(
                            "struct Item {{ Text payload }}\nfn worker(Item item) returns Int {{ return len(item.payload) }}\nnew Item item = {{payload = \"{}\"}}",
                            "x".repeat(n)
                        ),
                        "run worker(item)",
                        n * n,
                    )
                } else {
                    (
                        "task_scalar",
                        "fn worker(Int value) returns Int { return value }".to_owned(),
                        "run worker(1)",
                        n,
                    )
                };
                let source = format!(
                    "{definitions}\nnew Time start = now()\nnew Int sum = 0\nnew Int i = 0\nwhile i < {n} {{ Task(Int) job = {task}\nnew Int value = wait job\nsum = sum + value\ni = i + 1 }}\nnew Duration spent = elapsed(start)\noutput(sum)\noutput(as_nanoseconds(spent))"
                );
                let workspace = support::Workspace::new();
                let exe =
                    support::build(&cc, &support::generate(&source), &workspace.0, &flags).unwrap();
                let mut times = Vec::new();
                for run in 0..6 {
                    let result = support::execute(&exe, &workspace.0, &[], "");
                    assert!(
                        result.status.success(),
                        "{}",
                        String::from_utf8_lossy(&result.stderr)
                    );
                    let stdout = String::from_utf8(result.stdout).unwrap();
                    let lines: Vec<_> = stdout.lines().collect();
                    assert_eq!(lines[0], expected.to_string());
                    assert_eq!(lines.len(), 2);
                    if run != 0 {
                        times.push(lines[1].parse::<u64>().unwrap());
                    }
                }
                times.sort_unstable();
                let opt = if flags.is_empty() { "O0" } else { "O2" };
                let row = format!("{name},{n},{opt},{}\n", times[2]);
                eprint!("TASK_TIMING {row}");
                csv.push_str(&row);
            }
        }
    }
    let root = output_root();
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("task-timings.csv"), csv).unwrap();
}
