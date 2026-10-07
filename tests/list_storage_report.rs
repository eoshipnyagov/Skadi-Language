mod support;

fn instrument(c: &str) -> String {
    let allocation = "header->size = size;\n    return (void*)(header + 1);";
    let free = "if (header->owner_region) return;\n    free(header);";
    let grow = "header = (SkAllocHeader*)realloc(header, total);";
    assert!(c.contains(allocation) && c.contains(free) && c.contains(grow));
    let counters = r#"
static int64_t report_live = 0, report_peak = 0, report_allocs = 0, report_frees = 0;
static int64_t report_requested = 0, report_growth = 0, report_ops = 0, report_snapshot[6];
static void report_added(size_t bytes) {
    report_live += bytes;
    report_requested += bytes;
    if (report_live > report_peak) report_peak = report_live;
}
void report_reset(void) {
    report_peak = report_live; report_allocs = report_frees = report_requested = report_growth = 0;
}
void report_capture(int64_t ns) {
    report_ops = ns;
    report_snapshot[0] = report_live; report_snapshot[1] = report_peak;
    report_snapshot[2] = report_allocs; report_snapshot[3] = report_frees;
    report_snapshot[4] = report_requested; report_snapshot[5] = report_growth;
}
int64_t report_read(int32_t index) { return report_snapshot[index]; }
int64_t report_operations(void) { return report_ops; }
static void report_verify(void) {
    if (report_live != 0 || sk_text_readers != 0 || sk_temp_current) {
        fprintf(stderr, "unreleased report allocations/readers: %lld\n", (long long)report_live);
        _Exit(3);
    }
}
"#;
    let c = c.replacen(
        "static void* sk_alloc_bytes_in(",
        &format!("{counters}\nstatic void* sk_alloc_bytes_in("),
        1,
    );
    let c = c.replace(allocation, "header->size = size;\n    ++report_allocs; report_added(sizeof(*header) + size);\n    return (void*)(header + 1);");
    let c = c.replace(free, "if (header->owner_region) return;\n    ++report_frees; report_live -= sizeof(*header) + header->size;\n    free(header);");
    let c = c.replace("if (header) free(header);", "if (header) { ++report_frees; report_live -= sizeof(*header) + header->size; free(header); }");
    let c = c.replace(grow, "size_t report_old = sizeof(*header) + header->size;\n                header = (SkAllocHeader*)realloc(header, total);\n                if (header) { ++report_growth; report_live += total - report_old; report_requested += total; if (report_live > report_peak) report_peak = report_live; }");
    let main = [
        "int main(int argc, char **argv) {",
        "int main(void) {",
        "int main() {",
    ]
    .into_iter()
    .find(|signature| c.contains(signature))
    .unwrap();
    let c = c.replace(main, &format!("{main}\natexit(report_verify);"));
    let node = if c.contains("typedef struct SkListHeapTextStorage") {
        "SkListHeapTextStorage"
    } else {
        "SkListTextStorage"
    };
    format!(
        "{c}\nint64_t report_node_size(void) {{ return sizeof({node}); }}\nint64_t report_header_size(void) {{ return sizeof(SkAllocHeader); }}\n"
    )
}

fn source(scenario: &str, n: usize, bytes: usize) -> String {
    let a = "a".repeat(bytes);
    let b = "b".repeat(bytes);
    let (setup, operation, check) = match scenario {
        "build" => ("new Text List words = []".to_string(), format!("while i < n {{ words.push(\"{a}\")\ni = i + 1 }}"), "len(words) == n"),
        "replace" => (format!("new Text List words = [\"{a}\"]"), format!("while i < n {{ if i mod 2 == 0 {{ words[0] = \"{a}\" }} else {{ words[0] = \"{b}\" }}\ni = i + 1 }}"), "len(words) == 1"),
        "reuse" => (format!("new Text List words = [\"{a}\", \"{b}\", \"temp\"]"), "while i < n { words[2] = words[0]\nwords[0] = words[1]\nwords[1] = words[2]\ni = i + 1 }".to_string(), "len(words) == 3"),
        "pop_push" => (format!("new Text List words = [\"{a}\"]\nnew Text removed = \"\""), format!("while i < n {{ removed = words.pop() on error {{ return 0 }}\nwords.push(\"{b}\")\ni = i + 1 }}"), "len(words) == 1"),
        "copy" => (format!("new Text List words = []\nnew Int setup_index = 0\nwhile setup_index < n {{ words.push(\"{a}\")\nsetup_index = setup_index + 1 }}"), "new Text List copied = words".to_string(), "len(copied) == n"),
        _ => unreachable!(),
    };
    let mut source = format!(
        r#"
external fn report_reset()
external fn report_capture(i64 ns)
external fn report_read(i32 index) returns i64
external fn report_operations() returns i64
external fn report_node_size() returns i64
external fn report_header_size() returns i64
fn work(Int n) returns Int {{
    {setup}
    new Int i = 0
    report_reset()
    new Time start = now()
    {operation}
    report_capture(as_nanoseconds(elapsed(start)))
    if not ({check}) {{ return 0 }}
    return 1
}}
new Time start = now()
new Int valid = work({n})
new Duration total = elapsed(start)
output(valid)
output(as_nanoseconds(total))
output(report_operations())
"#
    );
    for index in 0..6 {
        source.push_str(&format!("output(report_read({index}))\n"));
    }
    source.push_str("output(report_node_size())\noutput(report_header_size())\n");
    source
}

#[test]
fn report_list_storage_before_and_after() {
    let Ok(phase) = std::env::var("SKADI_LIST_REPORT_PHASE") else {
        eprintln!("Report NOT EXECUTED: set SKADI_LIST_REPORT_PHASE=before or after.");
        return;
    };
    assert!(matches!(phase.as_str(), "before" | "after"));
    assert!(
        support::audit_sanitizer_mode().is_none(),
        "timings require an unsanitized build"
    );
    let Some(cc) = support::compiler() else {
        return;
    };
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/list-storage-report")
        .join(&phase);
    std::fs::create_dir_all(&root).unwrap();
    let replay = std::env::var_os("SKADI_LIST_REPORT_REPLAY").is_some();
    let mut rows = "scenario,size,payload_bytes,optimization,operations_ns,total_ns,live_bytes,peak_bytes,allocations,frees,requested_bytes,reallocations,node_bytes,header_bytes\n".to_string();
    for flags in [vec![], vec!["-O2"]] {
        for scenario in ["build", "replace", "reuse", "pop_push", "copy"] {
            for n in [4096, 65536] {
                for bytes in [8, 64] {
                    let opt = if flags.is_empty() { "O0" } else { "O2" };
                    let saved = root.join(format!("{scenario}-{n}-{bytes}-{opt}.c"));
                    let saved_counters =
                        root.join(format!("{scenario}-{n}-{bytes}-{opt}-counters.c"));
                    let original = support::generate(&source(scenario, n, bytes));
                    assert!(
                        phase != "before"
                            || replay
                            || !original.contains("typedef struct SkListHeapTextStorage"),
                        "before requires the old compiler or saved C with SKADI_LIST_REPORT_REPLAY=1"
                    );
                    let c = if replay {
                        std::fs::read_to_string(&saved_counters).expect("saved counter baseline")
                    } else {
                        instrument(&original)
                    };
                    let workspace = support::Workspace::new();
                    let measured = support::build(&cc, &c, &workspace.0, &flags).unwrap();
                    let output = support::execute(&measured, &workspace.0, &[], "");
                    assert!(
                        output.status.success(),
                        "{}",
                        String::from_utf8_lossy(&output.stderr)
                    );
                    let metrics = String::from_utf8(output.stdout)
                        .unwrap()
                        .lines()
                        .map(|value| value.parse::<i64>().unwrap())
                        .collect::<Vec<_>>();
                    assert_eq!(metrics.len(), 11);
                    assert_eq!(metrics[0], 1);
                    let node = if original.contains("typedef struct SkListHeapTextStorage") {
                        "SkListHeapTextStorage"
                    } else {
                        "SkListTextStorage"
                    };
                    let plain = format!(
                        "{original}\nstatic int64_t report_ops;\nvoid report_reset(void) {{}}\nvoid report_capture(int64_t ns) {{ report_ops = ns; }}\nint64_t report_read(int32_t i) {{ (void)i; return 0; }}\nint64_t report_operations(void) {{ return report_ops; }}\nint64_t report_node_size(void) {{ return sizeof({node}); }}\nint64_t report_header_size(void) {{ return sizeof(SkAllocHeader); }}\n"
                    );
                    let plain = if replay {
                        std::fs::read_to_string(&saved).expect("saved timing baseline")
                    } else {
                        plain
                    };
                    let exe = support::build(&cc, &plain, &workspace.0, &flags).unwrap();
                    let mut runs = Vec::new();
                    for run in 0..6 {
                        let output = support::execute(&exe, &workspace.0, &[], "");
                        assert!(
                            output.status.success(),
                            "{scenario}: {}",
                            String::from_utf8_lossy(&output.stderr)
                        );
                        let values = String::from_utf8(output.stdout)
                            .unwrap()
                            .lines()
                            .map(|value| value.parse::<i64>().unwrap())
                            .collect::<Vec<_>>();
                        assert_eq!(values.len(), 11);
                        assert_eq!(values[0], 1, "{scenario} checksum");
                        if run > 0 {
                            runs.push(values);
                        }
                    }
                    runs.sort_by_key(|values| values[1]);
                    let values = &runs[2];
                    let opt = if flags.is_empty() { "O0" } else { "O2" };
                    let row = format!(
                        "{scenario},{n},{bytes},{opt},{},{},{},{},{},{},{},{},{},{}\n",
                        values[2],
                        values[1],
                        metrics[3],
                        metrics[4],
                        metrics[5],
                        metrics[6],
                        metrics[7],
                        metrics[8],
                        metrics[9],
                        metrics[10]
                    );
                    eprint!("STORAGE {row}");
                    rows.push_str(&row);
                    std::fs::write(root.join(format!("{scenario}-{n}-{bytes}-{opt}.c")), &plain)
                        .unwrap();
                    std::fs::write(
                        root.join(format!("{scenario}-{n}-{bytes}-{opt}-counters.c")),
                        &c,
                    )
                    .unwrap();
                }
            }
        }
    }
    std::fs::write(root.join("report.csv"), rows).unwrap();
    let compiler = std::process::Command::new(&cc)
        .arg("--version")
        .output()
        .unwrap();
    std::fs::write(root.join("environment.txt"), format!("phase={phase}\nreplay={replay}\nos={}\narch={}\nwarmup=1\nruns=5\nstatistic=median total; paired operations duration\nmanaged heap bytes include Skadi headers, not libc metadata/RSS\ncounters are measured in a separate build; timings are uninstrumented\ntotal includes setup and scope cleanup, excludes launch and output\n{}", std::env::consts::OS, std::env::consts::ARCH, String::from_utf8_lossy(&compiler.stdout))).unwrap();
}
