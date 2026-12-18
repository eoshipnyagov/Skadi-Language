//! Current Unicode Memory costs. Timings are opt-in, never CI thresholds.
#[path = "support/memory_probe.rs"]
mod probe;
mod support;
use std::fmt::Write;

fn generate(source: &str) -> String {
    let ast = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap();
    v01::codegen::transpile_unicode_program_to_c_with_options(&ast, Default::default())
        .unwrap_or_else(|e| panic!("{e}\n{source}"))
        .c_code
}
fn report_root() -> Option<std::path::PathBuf> {
    std::env::var_os("SKADI_MEMORY_REPORT_DIR").map(Into::into)
}
fn record(source: &mut String, name: &str, n: usize, before: &str, body: &str, result: &str) {
    let parameters = if matches!(name, "fixed" | "static_fixed" | "grow") {
        "Memory arena"
    } else {
        ""
    };
    writeln!(
        source,
        "fn {name}_{n}({parameters}) returns Int {{\n{before}\n{body}"
    )
    .unwrap();
    write!(source, "output(\"{name},{n},\",{result}").unwrap();
    for i in 0..probe::METRICS.len() {
        write!(source, ",\",\",mp_read({i})").unwrap();
    }
    source.push_str(")\nreturn 0\n}\n");
}
fn operation_source() -> String {
    let mut source = probe::DECLARATIONS.to_owned();
    let mut calls = String::new();
    for n in [32, 128, 512] {
        for name in ["fixed", "static_fixed", "grow"] {
            let init = match name {
                "fixed" => "memory(1mb)",
                "static_fixed" => "memory.static(1mb)",
                _ => "memory(64b,allow grow)",
            };
            // Static Memory is top-level-only. All three regions are created before measuring.
            writeln!(source, "Memory arena_{name}_{n} = {init}").unwrap();
            record(
                &mut source,
                name,
                n,
                "new Int total = 0",
                &format!(
                    "mp_begin()\nplace in arena {{\nnew Int i = 0\nwhile i < {n} {{ new Text value = concat(\"Я\",\"🙂\")\ntotal = total + len(value)\ni = i + 1 }}\n}} on error {{ return 1 }}\narena.reset()\nmp_end()"
                ),
                "total",
            );
            writeln!(calls, "{name}_{n}(arena_{name}_{n})").unwrap();
        }
        record(
            &mut source,
            "region_list",
            n,
            "Memory arena = memory(1mb)\nnew Int total = 0",
            &format!(
                "mp_begin()\nplace in arena {{\nnew Text value = concat(\"Я\",\"🙂\")\nnew Text List values = []\nnew Int i = 0\nwhile i < {n} {{ values.push(value)\ni = i + 1 }}\nnew Text List copy = values\ntotal = len(copy)\n}} on error {{ return 1 }}\narena.reset()\nmp_end()"
            ),
            "total",
        );
        writeln!(calls, "region_list_{n}()").unwrap();
        for name in ["heap_to_region", "region_to_heap", "region_to_region"] {
            let text = "Я".repeat(n);
            let (setup,body) = match name {
                "heap_to_region"=>(format!("Memory arena = memory(1mb)\nnew Text value = concat(\"{text}\",\"🙂\")\nnew Int total = 0"),
                    "mp_begin()\nplace in arena { new Text copy = value\ntotal = len(copy) } on error { return 1 }\nmp_end()".to_owned()),
                "region_to_heap"=>("Memory arena = memory(1mb)\nnew Text copy = \"\"".to_owned(),
                    format!("place in arena {{ new Text value = concat(\"{text}\",\"🙂\")\nmp_begin()\ncopy = value\nmp_end()\n}} on error {{ return 1 }}\narena.reset()\nnew Int total = len(copy)")),
                _=>("Memory arena = memory(1mb)\nMemory other = memory(1mb)\nnew Int total = 0".to_owned(),
                    format!("place in arena {{ new Text value = concat(\"{text}\",\"🙂\")\nmp_begin()\nplace in other {{ new Text copy = value\ntotal = len(copy) }} on error {{ return 1 }}\nmp_end()\n}} on error {{ return 1 }}")),
            };
            record(&mut source, name, n, &setup, &body, "total");
            writeln!(calls, "{name}_{n}()").unwrap();
        }
    }
    for n in [4096, 65536, 1048576] {
        record(
            &mut source,
            "read_reset",
            n,
            &format!(
                "Memory arena = memory(64b,allow grow)\nnew File file = fs.open(\"input_{n}\",FileMode.Read) on error {{ return 1 }}\nnew Int total = 0\nnew Int i = 0"
            ),
            "mp_begin()\nwhile i < 3 {\nplace in arena { new Text value = file.read_all() on error { return 1 }\ntotal = total + len(value) } on error { return 1 }\narena.reset()\ni = i + 1 }\nmp_end()",
            "total",
        );
        writeln!(calls, "read_reset_{n}()").unwrap();
    }
    source.push_str(&calls);
    source
}

#[test]
fn memory_operation_budgets() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let source = operation_source();
    let c = probe::instrument(&generate(&source));
    let mut csv = format!(
        "scenario,n,result,{},optimization\n",
        probe::METRICS.join(",")
    );
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        for n in [4096, 65536, 1048576] {
            std::fs::write(workspace.0.join(format!("input_{n}")), vec![b'x'; n]).unwrap();
        }
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        let output = support::execute(&exe, &workspace.0, &[], "");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert_eq!(stdout.lines().count(), 24, "{stdout}");
        for line in stdout.lines() {
            let p: Vec<_> = line.split(',').collect();
            assert_eq!(p.len(), 12, "{line}");
            let n: u64 = p[1].parse().unwrap();
            let result: u64 = p[2].parse().unwrap();
            let m: Vec<u64> = p[3..].iter().map(|v| v.parse().unwrap()).collect();
            let expected = match p[0] {
                "fixed" | "static_fixed" | "grow" => 2 * n,
                "region_list" => n,
                "read_reset" => 3 * n,
                _ => n + 1,
            };
            assert_eq!(result, expected, "{line}");
            match p[0] {
                "fixed" | "static_fixed" => {
                    assert_eq!(m[0], 0, "no host fallback: {line}");
                    assert_eq!(m[3], n, "{line}");
                    assert_eq!(m[6], 6 * n, "one Text result per concat: {line}");
                }
                "grow" => {
                    assert!(
                        m[0] <= 2 * (n.ilog2() as u64 + 8),
                        "geometric host growth: {line}"
                    );
                    assert_eq!(m[3], n, "{line}");
                    assert_eq!(m[0], m[7], "one host allocation per chunk: {line}");
                    assert_eq!(m[8], 0, "constant-time growth calculation: {line}");
                }
                "region_list" => {
                    assert_eq!(m[0], 0, "{line}");
                    assert_eq!(
                        m[3],
                        n.ilog2() as u64 + 1,
                        "one payload plus geometric backing and copy: {line}"
                    );
                    assert_eq!(
                        m[6],
                        6 + (n - 4) * std::mem::size_of::<usize>() as u64,
                        "same-region List copy retains immutable payload: {line}"
                    );
                }
                "heap_to_region" | "region_to_region" => {
                    assert_eq!(m[0], 0, "{line}");
                    assert_eq!(m[3], 1, "one owning clone: {line}");
                    assert_eq!(
                        m[6],
                        2 * n + 5 + (n / 64) * std::mem::size_of::<usize>() as u64,
                        "one metadata/payload copy: {line}"
                    );
                }
                "region_to_heap" => {
                    assert_eq!(m[0], 1, "one independent heap clone: {line}");
                    assert_eq!(m[3], 0, "{line}");
                    assert_eq!(
                        m[6],
                        2 * n + 5 + (n / 64) * std::mem::size_of::<usize>() as u64,
                        "one metadata/payload copy: {line}"
                    );
                }
                "read_reset" => {
                    assert!(m[0] <= 6 * (n.ilog2() as u64 + 8), "{line}");
                    assert!(
                        m[2] <= 5 * n,
                        "bounded live growth storage across reset cycles: {line}"
                    );
                    assert_eq!(m[0], m[7], "one host allocation per chunk: {line}");
                    assert_eq!(m[8], 0, "constant-time growth calculation: {line}");
                }
                _ => panic!("{line}"),
            }
            writeln!(csv, "{line},{opt}").unwrap();
            eprintln!("MEMORY_COST {line},{opt}");
        }
    }
    if let Some(root) = report_root() {
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("operations.csv"), csv).unwrap();
        std::fs::write(root.join("operations.skd"), source).unwrap();
        std::fs::write(root.join("operations.c"), c).unwrap();
    }
}

#[test]
fn growth_keeps_alignment_children_and_previous_chunks_on_failure() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let source = "external fn growth_checks() returns i32\nif growth_checks() != 0 { return 1 }\noutput(\"ok\")";
    let c = format!(
        r#"{}
#define MCHECK(e) do {{ if (!(e)) {{ fprintf(stderr,"growth check line %d: %s\n",__LINE__,#e); return 1; }} }} while (0)
int32_t growth_checks(void) {{
    mp_begin();
    SkMemoryRegion arena, child;
    MCHECK(sk_mem_region_init(&arena,128,true));
    MCHECK(sk_mem_region_init_child(&child,&arena,64));
    unsigned char *child_value = sk_alloc_bytes_in(&child,8);
    MCHECK(child_value); memset(child_value,0x59,8);
    unsigned char *values[20];
    for (size_t i=0;i<20;++i) {{
        size_t n=17+i*113;
        values[i] = sk_alloc_bytes_in(&arena,n);
        MCHECK(values[i] && (uintptr_t)values[i] % _Alignof(SkMemoryAlignment) == 0);
        memset(values[i],(int)i,n);
    }}
    for (size_t i=0;i<20;++i) {{
        for (size_t j=0;j<17+i*113;++j) MCHECK(values[i][j] == i);
    }}
    for (size_t i=0;i<8;++i) MCHECK(child_value[i] == 0x59);
    SkMemoryChunk *previous = arena.current;
    size_t old_offset=previous->offset, old_live=mp_live;
    mp_budget=0;
    MCHECK(!sk_alloc_bytes_in(&arena,previous->capacity));
    MCHECK(arena.failed && arena.current == previous && previous->offset == old_offset && !previous->next && mp_live == old_live);
    sk_mem_clear_failure(&arena);
    MCHECK(!sk_mem_grow(&arena,SIZE_MAX));
    MCHECK(arena.current == previous && mp_live == old_live);
    sk_mem_region_destroy(&child);
    sk_mem_region_clear(&arena);
    MCHECK(arena.current == &arena.first && !arena.first.offset && !arena.first.next && !arena.failed);
    MCHECK(mp_live == 128);
    MCHECK(sk_alloc_bytes_in(&arena,8));
    sk_mem_region_destroy(&arena);
    MCHECK(!mp_live);
    mp_end(); return 0;
}}
"#,
        probe::instrument(&generate(source))
    );
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["ok"]);
    }
}

#[test]
fn report_uninstrumented_fill_reset_timings() {
    let Some(root) = report_root() else { return };
    assert!(support::audit_sanitizer_mode().is_none());
    let Some(cc) = support::compiler() else {
        return;
    };
    let mut source = String::new();
    let mut calls = String::new();
    for n in [64, 512, 4096] {
        for name in ["fixed", "grow"] {
            let init = if name == "fixed" {
                "memory(1mb)"
            } else {
                "memory(64b,allow grow)"
            };
            writeln!(source,"fn {name}_{n}() returns Int {{\nMemory arena = {init}\nnew Int total = 0\nnew Int cycle = 0\nnew Time begin = now()\nwhile cycle < 128 {{\nplace in arena {{ new Text List values = []\nnew Int i = 0\nwhile i < {n} {{ new Text value = concat(\"Я\",\"🙂\")\nvalues.push(value)\ni = i + 1 }}\ntotal = total + len(values) }} on error {{ return 1 }}\narena.reset()\ncycle = cycle + 1 }}\nnew Duration spent = elapsed(begin)\nif total != {} {{ return 2 }}\noutput(\"{name},{n},\",as_nanoseconds(spent))\nreturn 0\n}}",128*n).unwrap();
            writeln!(calls, "{name}_{n}()").unwrap();
        }
    }
    source.push_str(&calls);
    let c = generate(&source);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("timings.skd"), source).unwrap();
    std::fs::write(root.join("timings.c"), &c).unwrap();
    let mut csv = String::from("scenario,n,optimization,internal_ns,process_ns\n");
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        let mut rows = vec![Vec::new(); 6];
        for run in 0..4 {
            let begin = std::time::Instant::now();
            let output = support::execute(&exe, &workspace.0, &[], "");
            let process = begin.elapsed().as_nanos();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            let stdout = String::from_utf8(output.stdout).unwrap();
            assert_eq!(stdout.lines().count(), 6, "{stdout}");
            for (i, line) in stdout.lines().enumerate() {
                let p: Vec<_> = line.split(',').collect();
                if run > 0 {
                    rows[i].push((
                        p[2].parse::<u128>().unwrap(),
                        process,
                        format!("{},{}", p[0], p[1]),
                    ));
                }
            }
        }
        for mut row in rows {
            row.sort_by_key(|r| r.0);
            let (ns, process, name) = &row[1];
            writeln!(csv, "{name},{opt},{ns},{process}").unwrap();
            eprintln!("MEMORY_TIMING {name},{opt},{ns},{process}");
        }
    }
    std::fs::write(root.join("timings.csv"), csv).unwrap();
    let version = std::process::Command::new(cc)
        .arg("--version")
        .output()
        .unwrap();
    std::fs::write(root.join("environment.txt"),format!("os={}\narch={}\ncompiler={}\nwarmup=1\nmeasured=3\nmedian internal duration, paired process duration covers all six scenarios\n",std::env::consts::OS,std::env::consts::ARCH,String::from_utf8_lossy(&version.stdout))).unwrap();
}
