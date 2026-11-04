//! Private record ABI: compiler stack reports and uninstrumented program timings.
#[path = "support/record_carrier_report.rs"]
mod carriers;
#[path = "support/record_probe.rs"]
mod probe;
mod support;
use std::fmt::Write;

fn generate(source: &str) -> String {
    let ast = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap();
    v01::codegen::transpile_unicode_program_to_c_with_options(&ast, Default::default())
        .unwrap_or_else(|e| panic!("{e}\n{source}"))
        .c_code
}
fn declarations(managed: bool, width: usize) -> String {
    let mut s = "struct Packet {\n".to_owned();
    if managed {
        s.push_str("Text caption\n");
    }
    for i in 0..width {
        writeln!(s, "Int f{i:03}").unwrap();
    }
    s.push_str("}\n");
    s
}
fn literal(managed: bool, width: usize) -> String {
    let mut fields = if managed {
        vec!["caption=concat(\"Я\",\"🙂\")".to_owned()]
    } else {
        Vec::new()
    };
    fields.extend((0..width).map(|i| format!("f{i:03}=1")));
    format!("{{{}}}", fields.join(","))
}
fn fixture(managed: bool, width: usize) -> String {
    let last = format!("f{:03}", width - 1);
    let mut s = format!(
        r#"
external fn sp_start()
external fn sp_tick()
external fn sp_peak() returns i64
{}
fn make_packet() returns Packet {{ return {} }}
fn read_packet(Packet value) returns Int {{ sp_tick()
return value.f000+value.{last} }}
fn read_view(view Packet value) returns Int {{ sp_tick()
return value.f000+value.{last} }}
fn descend(Packet value,Int depth) returns Int {{
    sp_tick()
    if depth==0 {{ return value.{last} }}
    new Int rest=descend(value,depth-1)
    return rest+value.f000
}}
fn echo(Packet value) returns Packet {{ sp_tick()
return value }}
fn two(Packet a,Packet b) returns Int {{ sp_tick()
return a.f000+b.{last} }}
new Packet original=make_packet()
iterate [1,4,16] as depth {{
    sp_start()
    new Int result=descend(original,depth)
    output("stack,",depth,",",result,",",sp_peak())
}}
"#,
        declarations(managed, width),
        literal(managed, width)
    );
    for op in ["read", "view", "echo", "two", "fresh"] {
        s.push_str(
            "if true {\nnew Int total=0\nnew Int i=0\nnew Time begin=now()\nwhile i<2000 {\n",
        );
        match op {
            "read" => s.push_str("total=total+read_packet(original)\n"),
            "view" => s.push_str("total=total+read_view(view original)\n"),
            "echo" => writeln!(
                s,
                "new Packet saved=echo(original)\ntotal=total+saved.f000+saved.{last}"
            )
            .unwrap(),
            "two" => s.push_str("total=total+two(original,original)\n"),
            "fresh" => s.push_str("total=total+read_packet(make_packet())\n"),
            _ => unreachable!(),
        }
        writeln!(s,"i++ }}\nnew Duration spent=elapsed(begin)\nif total!=4000 {{ return 1 }}\noutput(\"time,{op},\",as_nanoseconds(spent))\n}}").unwrap();
    }
    s
}
const STACK: &str = r#"
static uintptr_t sp_base,sp_high;
static bool sp_active;
__attribute__((noinline)) void sp_start(void) {
    volatile unsigned char marker=0; sp_base=(uintptr_t)&marker; sp_high=0; sp_active=true;
}
__attribute__((noinline)) void sp_tick(void) {
    volatile unsigned char marker=0;
    if(sp_active) { uintptr_t at=(uintptr_t)&marker; uintptr_t distance=sp_base>at?sp_base-at:at-sp_base; if(distance>sp_high) sp_high=distance; }
}
int64_t sp_peak(void) { sp_active=false; return (int64_t)sp_high; }
"#;
const STUBS: &str =
    "\nvoid sp_start(void) {}\nvoid sp_tick(void) {}\nint64_t sp_peak(void) { return 0; }\n";

#[test]
fn report_record_stack_and_programs() {
    let Some(root) = std::env::var_os("SKADI_ABI_REPORT_DIR").map(std::path::PathBuf::from) else {
        return;
    };
    assert!(support::audit_sanitizer_mode().is_none());
    let cc = support::compiler().expect("record ABI report requires compiler");
    let replay = std::env::var_os("SKADI_ABI_REPLAY").is_some();
    let helper_samples = std::env::var_os("SKADI_ABI_SAMPLE_HELPERS").is_some();
    std::fs::create_dir_all(&root).unwrap();
    let mut stack_csv = "shape,width,optimization,depth,result,sampled_stack_distance\n".to_owned();
    let mut frames_csv = "shape,width,optimization,function,frame_bytes,qualifier\n".to_owned();
    let mut time_csv = "shape,width,optimization,operation,internal_ns,process_ns\n".to_owned();
    let mut helper_csv = "shape,width,optimization,operation,sampled_stack_distance\n".to_owned();
    let mut unprobed_csv = "shape,width,optimization,function,frame_bytes,qualifier\n".to_owned();
    for managed in [false, true] {
        let shape = if managed { "managed" } else { "pod" };
        for width in [8, 64, 256] {
            let mut source = fixture(managed, width);
            if helper_samples {
                source = format!("external fn carrier_report()\n{source}\ncarrier_report()\n");
            }
            let stem = format!("{shape}_{width}");
            let (stack, plain) = if replay {
                assert_eq!(
                    std::fs::read_to_string(root.join(format!("{stem}.skd"))).unwrap(),
                    source,
                    "replay fixture changed"
                );
                (
                    std::fs::read_to_string(root.join(format!("{stem}_stack.c"))).unwrap(),
                    std::fs::read_to_string(root.join(format!("{stem}_time.c"))).unwrap(),
                )
            } else {
                let generated = generate(&source);
                std::fs::write(root.join(format!("{stem}.skd")), source).unwrap();
                let extra = if helper_samples {
                    carriers::workloads(&generated, managed)
                } else {
                    String::new()
                };
                let stack_source = if helper_samples {
                    carriers::sample_helpers(&generated)
                } else {
                    generated.clone()
                };
                let stack = format!("{stack_source}\n{STACK}\n{extra}");
                // Keep stack sampling out of the timed production-code build.
                let plain = format!("{}{STUBS}\n{extra}", generated.replace("sp_tick();", ""));
                std::fs::write(root.join(format!("{stem}_stack.c")), &stack).unwrap();
                std::fs::write(root.join(format!("{stem}_time.c")), &plain).unwrap();
                (stack, plain)
            };
            for opt in ["-O0", "-O2"] {
                let ws = support::Workspace::new();
                let flags = [
                    opt,
                    "-fstack-usage",
                    "-fno-inline",
                    "-fno-optimize-sibling-calls",
                ];
                let exe = support::build(&cc, &stack, &ws.0, &flags).unwrap();
                let out = support::execute(&exe, &ws.0, &[], "");
                assert!(
                    out.status.success(),
                    "{}",
                    String::from_utf8_lossy(&out.stderr)
                );
                let stdout = String::from_utf8(out.stdout).unwrap();
                for line in stdout.lines().filter(|l| l.starts_with("stack,")) {
                    let p: Vec<_> = line.split(',').collect();
                    let depth: i64 = p[1].parse().unwrap();
                    assert_eq!(p[2].parse::<i64>().unwrap(), depth + 1);
                    writeln!(
                        stack_csv,
                        "{shape},{width},{opt},{},{},{}",
                        p[1], p[2], p[3]
                    )
                    .unwrap();
                }
                for line in stdout.lines().filter(|l| l.starts_with("helper_stack,")) {
                    let p: Vec<_> = line.split(',').collect();
                    writeln!(helper_csv, "{shape},{width},{opt},{},{}", p[1], p[2]).unwrap();
                }
                let mut found = false;
                for file in std::fs::read_dir(&ws.0).unwrap() {
                    let path = file.unwrap().path();
                    if path.extension().is_some_and(|e| e == "su") {
                        let report = std::fs::read_to_string(path).unwrap();
                        std::fs::write(root.join(format!("{stem}_{opt}.su")), &report).unwrap();
                        for line in report.lines() {
                            let p: Vec<_> = line.split('\t').collect();
                            if p.len() == 3 {
                                let name = p[0].rsplit(':').next().unwrap();
                                if name.starts_with("__sku_")
                                    || name == "main"
                                    || name.starts_with("sk_unicode_record_")
                                    || name.starts_with("carrier_")
                                {
                                    writeln!(
                                        frames_csv,
                                        "{shape},{width},{opt},{name},{},\"{}\"",
                                        p[1], p[2]
                                    )
                                    .unwrap();
                                    found = true;
                                }
                            }
                        }
                    }
                }
                assert!(found, "compiler stack report missing");
                let out = std::process::Command::new(&cc)
                    .arg(ws.0.join("case.c"))
                    .args(flags)
                    .arg("-S")
                    .arg("-o")
                    .arg(root.join(format!("{stem}_{opt}.s")))
                    .output()
                    .unwrap();
                assert!(
                    out.status.success(),
                    "{}",
                    String::from_utf8_lossy(&out.stderr)
                );
                if helper_samples {
                    // Keep sampler effects separate from compiler-reported helper frames.
                    support::build(&cc, &plain, &ws.0, &flags).unwrap();
                    for file in std::fs::read_dir(&ws.0).unwrap() {
                        let path = file.unwrap().path();
                        if path.extension().is_some_and(|e| e == "su") {
                            let report = std::fs::read_to_string(path).unwrap();
                            std::fs::write(root.join(format!("{stem}_unprobed_{opt}.su")), &report)
                                .unwrap();
                            for line in report.lines() {
                                let p: Vec<_> = line.split('\t').collect();
                                if p.len() == 3 {
                                    let name = p[0].rsplit(':').next().unwrap();
                                    if name.starts_with("sk_unicode_record_")
                                        || name.starts_with("carrier_")
                                    {
                                        writeln!(
                                            unprobed_csv,
                                            "{shape},{width},{opt},{name},{},\"{}\"",
                                            p[1], p[2]
                                        )
                                        .unwrap();
                                    }
                                }
                            }
                        }
                    }
                }
                let exe = support::build(&cc, &plain, &ws.0, &[opt]).unwrap();
                let count = if helper_samples { 9 } else { 5 };
                let mut rows = vec![Vec::new(); count];
                for run in 0..4 {
                    let begin = std::time::Instant::now();
                    let out = support::execute(&exe, &ws.0, &[], "");
                    let process = begin.elapsed().as_nanos();
                    assert!(
                        out.status.success(),
                        "{}",
                        String::from_utf8_lossy(&out.stderr)
                    );
                    let stdout = String::from_utf8(out.stdout).unwrap();
                    let times: Vec<_> = stdout.lines().filter(|l| l.starts_with("time,")).collect();
                    assert_eq!(times.len(), count);
                    for (i, line) in times.iter().enumerate() {
                        let p: Vec<_> = line.split(',').collect();
                        if run > 0 {
                            rows[i].push((p[2].parse::<u128>().unwrap(), process, p[1].to_owned()));
                        }
                    }
                }
                for mut row in rows {
                    row.sort_by_key(|r| r.0);
                    let (ns, process, name) = &row[1];
                    writeln!(time_csv, "{shape},{width},{opt},{name},{ns},{process}").unwrap();
                }
            }
        }
    }
    std::fs::write(root.join("stack.csv"), stack_csv).unwrap();
    std::fs::write(root.join("frames.csv"), frames_csv).unwrap();
    std::fs::write(root.join("timings.csv"), time_csv).unwrap();
    if helper_samples {
        std::fs::write(root.join("helper-stack.csv"), helper_csv).unwrap();
        std::fs::write(root.join("unprobed-frames.csv"), unprobed_csv).unwrap();
    }
    let version = std::process::Command::new(cc)
        .arg("--version")
        .output()
        .unwrap();
    std::fs::write(root.join("environment.txt"),format!("os={} arch={} replay={} helper_samples={}\n{}\nstack: O0/O2, fno-inline, fno-optimize-sibling-calls; timings: natural O0/O2, warmup=1 median=3\n2000 operations per interval (take: 2000 round trips); process includes all intervals and 3 recursive samples\n",std::env::consts::OS,std::env::consts::ARCH,replay,helper_samples,String::from_utf8_lossy(&version.stdout))).unwrap();
}

fn run_c(c: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    let c = support::check_heap_allocations_at_exit(c);
    for opt in ["-O0", "-O2"] {
        let ws = support::Workspace::new();
        let exe = support::build(
            &cc,
            &c,
            &ws.0,
            &[
                opt,
                "-Werror=incompatible-pointer-types",
                "-Werror=discarded-qualifiers",
            ],
        )
        .unwrap();
        support::assert_lines(&support::execute(&exe, &ws.0, &[], ""), expected);
    }
}

#[test]
fn private_slots_preserve_value_snapshots_and_view_budgets_at_multiple_sizes() {
    for managed in [false, true] {
        for width in [8, 64, 256] {
            let last = format!("f{:03}", width - 1);
            let source = format!(
                r#"{}
{}
fn inspect(Packet value) returns Int {{ return value.f000+value.{last} }}
fn inspect_view(view Packet value) returns Int {{ return value.f000+value.{last} }}
fn changed(Packet value) returns Packet {{ value.f000=7
return value }}
fn later(edit Packet value) returns Int {{ value.f000=99
return 0 }}
fn capture(Packet value,Int ignored) returns Int {{ return value.f000 }}
new Packet original={}
rp_begin()
new Int result=inspect(original)
rp_end()
output(result,"|",rp_read(0),"|",rp_read(2))
rp_begin()
result=inspect_view(view original)
rp_end()
output(result,"|",rp_read(0),"|",rp_read(2))
new Packet altered=changed(original)
output(original.f000,"|",altered.f000)
output(capture(original,later(edit original)),"|",original.f000)
"#,
                probe::DECLARATIONS,
                declarations(managed, width),
                literal(managed, width)
            );
            let c = generate(&source);
            let user = &c[c.find("bool __sku_0(").unwrap()..];
            assert!(
                !user.contains("sk_unicode_record_0_empty("),
                "hot initialization must not return a full carrier"
            );
            for line in c.lines().filter(|line| line.starts_with("bool __sku_")) {
                let params = line.split_once('(').unwrap().1.split(')').next().unwrap();
                for param in params.split(',').map(str::trim) {
                    if let Some(tail) = param.strip_prefix("SkUnicodeRecord_0 ") {
                        assert!(
                            tail.starts_with('*'),
                            "private ABI must not pass a record carrier by value: {line}"
                        );
                    }
                }
            }
            let expected = if managed {
                format!("2|1|{}", 7 + width * 4)
            } else {
                "2|0|0".into()
            };
            run_c(&probe::instrument(&c), &[&expected, "2|0|0", "1|7", "1|99"]);
        }
    }
}

#[test]
fn caller_keeps_partial_arguments_until_handoff_and_callee_unwinds_them_on_failure() {
    let mut source = format!(
        r#"{}
external fn fail_after(i32 count)
external fn entered() returns i32
external fn enter_body()
label ErrorCode {{ Ok=0 Refused=7 }}
struct Row {{ Text title Int List values }}
danger fn refuse(Row first,Row second) returns Int {{ enter_body()
return error Refused }}
new Row first={{title=concat("Я","🙂"),values=[1,2]}}
new Row second=first
new Int result=99
new Int caught=0
"#,
        probe::DECLARATIONS
    );
    for budget in 0..4 {
        writeln!(source,"fail_after({budget})\nresult=refuse(first,second) on error {{ caught++ }}\nif entered()!=0 or result!=99 {{ return 1 }}").unwrap();
    }
    source.push_str("result=refuse(first,second) on error { caught++ }\noutput(caught,\"|\",entered(),\"|\",result,\"|\",first.values[0],\"|\",second.values[1])\n");
    let c = format!(
        "{}\nstatic int visits;\nvoid fail_after(int32_t count) {{ rp_budget=(size_t)count; }}\nvoid enter_body(void) {{ ++visits; }}\nint32_t entered(void) {{ return visits; }}\n",
        probe::instrument(&generate(&source))
    );
    run_c(&c, &["5|1|99|1|2"]);
}

#[test]
fn results_prepare_in_empty_slots_without_changing_borrow_or_region_lifetimes() {
    run_c(
        &generate(
            r#"
struct Bundle { Text title Int List values }
fn snapshot(view Bundle item) returns Bundle { return item }
fn identity(Bundle item) returns Bundle { return item }
fn regional(Memory arena) returns Bundle {
    place in arena { return {title=concat("Я\0","🙂"),values=[7,8]} }
}
new Bundle original={title="old",values=[1,2]}
new Bundle saved=snapshot(view original)
original.values[0]=99
output(saved.values[0],"|",original.values[0])
original=identity(original)
Memory arena=memory(64b,allow grow)
original=regional(arena)
arena.reset()
output(len(original.title),"|",original.values[1],"|",saved.values[1])
"#,
        ),
        &["1|99", "3|8|2"],
    );
}
