//! Current Unicode records: depth/width/payload costs, not the byte reference backend.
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
fn root() -> Option<std::path::PathBuf> {
    std::env::var_os("SKADI_RECORD_REPORT_DIR").map(Into::into)
}
fn declarations() -> String {
    let mut source = String::new();
    for prefix in ["M", "P"] {
        for d in 1..=16 {
            let text = if prefix == "M" { "Text text" } else { "" };
            let child = if d == 1 {
                String::new()
            } else {
                format!("{prefix}{} child", d - 1)
            };
            writeln!(
                source,
                "struct {prefix}{d} {{ {text}\nInt number\n{child} }}"
            )
            .unwrap();
        }
    }
    for w in [4, 16, 64] {
        writeln!(source, "struct W{w} {{").unwrap();
        for i in 0..w {
            writeln!(source, "M1 s{i:02}").unwrap();
        }
        source.push_str("}\n");
    }
    source
}
fn literal(prefix: &str, n: usize, payload: usize) -> String {
    if prefix == "W" {
        return format!(
            "{{{}}}",
            (0..n)
                .map(|i| format!("s{i:02} = {}", literal("M", 1, payload)))
                .collect::<Vec<_>>()
                .join(",")
        );
    }
    let text = if prefix == "M" {
        format!("text = \"{}\",", "x".repeat(payload))
    } else {
        String::new()
    };
    let child = if n == 1 {
        String::new()
    } else {
        format!(",child = {}", literal(prefix, n - 1, payload))
    };
    format!("{{{text}number = 7{child}}}")
}
fn leaf(prefix: &str, n: usize) -> String {
    if prefix == "W" {
        return "s00.text".into();
    }
    format!(
        "{}{}",
        "child.".repeat(n - 1),
        if prefix == "M" { "text" } else { "number" }
    )
}
fn observation(prefix: &str, n: usize, value: &str) -> String {
    let path = format!("{value}.{}", leaf(prefix, n));
    if prefix == "P" {
        path
    } else {
        format!("len({path})")
    }
}
fn helpers(source: &mut String, prefix: &str, n: usize) {
    let t = format!("{prefix}{n}");
    let read = observation(prefix, n, "item");
    writeln!(source,"fn read_{t}({t} item) returns Int {{ return {read} }}\nfn view_{t}(view {t} item) returns Int {{ return {read} }}\nfn echo_{t}({t} item) returns {t} {{ return item }}").unwrap();
    if prefix != "P" {
        writeln!(
            source,
            "fn edit_{t}(edit {t} item,Text replacement) {{ item.{} = replacement }}",
            leaf(prefix, n)
        )
        .unwrap();
    }
}
fn operations() -> String {
    let mut source = format!("{}{}", probe::DECLARATIONS, declarations());
    let mut calls = String::new();
    for prefix in ["M", "P", "W"] {
        let sizes = if prefix == "W" {
            vec![4, 16, 64]
        } else {
            vec![1, 4, 16]
        };
        for n in sizes {
            helpers(&mut source, prefix, n);
            let payloads = match prefix {
                "M" => vec![16, 256, 4096],
                "P" => vec![0],
                _ => vec![256],
            };
            for payload in payloads {
                let t = format!("{prefix}{n}");
                let make = format!("make_{t}_{payload}");
                writeln!(
                    source,
                    "fn {make}() returns {t} {{ return {} }}",
                    literal(prefix, n, payload)
                )
                .unwrap();
                let mut ops = vec!["copy", "value", "view", "echo", "factory", "fresh_arg"];
                if prefix != "P" {
                    ops.extend(["edit_leaf", "region_copy"]);
                }
                for op in ops {
                    let case = format!("case_{t}_{payload}_{op}");
                    writeln!(
                        source,
                        "fn {case}() returns Int {{\nnew {t} source = {make}()"
                    )
                    .unwrap();
                    if op == "region_copy" {
                        source.push_str("Memory arena=memory(1mb)\n");
                    }
                    source.push_str("new Int result=0\nrp_begin()\n");
                    match op {
                        "copy"=>writeln!(source,"new {t} saved=source\nresult={}",observation(prefix,n,"saved")).unwrap(),
                        "value"=>writeln!(source,"result=read_{t}(source)").unwrap(),
                        "view"=>writeln!(source,"result=view_{t}(view source)").unwrap(),
                        "echo"=>writeln!(source,"new {t} saved=echo_{t}(source)\nresult={}",observation(prefix,n,"saved")).unwrap(),
                        "factory"=>writeln!(source,"new {t} saved={make}()\nresult={}",observation(prefix,n,"saved")).unwrap(),
                        "fresh_arg"=>writeln!(source,"result=read_{t}({make}())").unwrap(),
                        "edit_leaf"=>writeln!(source,"edit_{t}(edit source,\"updated\")\nresult={}",observation(prefix,n,"source")).unwrap(),
                        "region_copy"=>writeln!(source,"place in arena {{ new {t} saved=source\nresult={} }} on error {{ return 1 }}",observation(prefix,n,"saved")).unwrap(),
                        _=>unreachable!(),
                    }
                    source.push_str("rp_end()\n");
                    write!(source, "output(\"{prefix},{n},{payload},{op},\",result").unwrap();
                    for i in 0..probe::METRICS.len() {
                        write!(source, ",\",\",rp_read({i})").unwrap();
                    }
                    source.push_str(")\nreturn 0\n}\n");
                    writeln!(calls, "{case}()").unwrap();
                }
            }
        }
    }
    source.push_str(&calls);
    source
}

#[test]
fn depth_width_and_payload_operation_budgets() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let source = operations();
    let c = support::check_heap_allocations_at_exit(&probe::instrument(&generate(&source)));
    let mut csv = format!(
        "shape,n,payload,operation,result,{},optimization\n",
        probe::METRICS.join(",")
    );
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        let output = support::execute(&exe, &workspace.0, &[], "");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert_eq!(stdout.lines().count(), 114, "{stdout}");
        for line in stdout.lines() {
            let p: Vec<_> = line.split(',').collect();
            assert_eq!(p.len(), 5 + probe::METRICS.len(), "{line}");
            let n: u64 = p[1].parse().unwrap();
            let payload: u64 = p[2].parse().unwrap();
            let result: u64 = p[4].parse().unwrap();
            let m: Vec<u64> = p[5..].iter().map(|v| v.parse().unwrap()).collect();
            assert_eq!(
                result,
                if p[0] == "P" || p[3] == "edit_leaf" {
                    7
                } else {
                    payload
                },
                "{line}"
            );
            let allocs = if p[0] == "P" || matches!(p[3], "view" | "factory" | "fresh_arg") {
                0
            } else if p[3] == "edit_leaf" {
                1
            } else {
                n
            };
            assert_eq!(m[0], allocs, "one necessary snapshot per field: {line}");
            assert_eq!(m[3], 0, "no UTF-8 revalidation: {line}");
            let nodes = if p[0] == "W" { n + 1 } else { n };
            assert!(m[4] <= 8, "no repeated empty subtrees: {line}");
            assert!(
                m[5] <= 512 * nodes,
                "linear nominal zero-record volume: {line}"
            );
            assert!(m[6] <= 8 * nodes, "linear drop traversal: {line}");
            assert!(m[9] <= 8 * nodes, "linear region initialization: {line}");
            if matches!(p[3], "copy" | "value" | "echo" | "region_copy") {
                assert_eq!(m[7] + m[12], 1, "one outer public/fresh copy: {line}");
                assert_eq!(
                    m[10],
                    if p[0] == "P" { 0 } else { nodes },
                    "one fill per managed node: {line}"
                );
                assert_eq!(
                    m[2],
                    if p[0] == "P" { 0 } else { n * (payload + 1) },
                    "only independent Text payload copies: {line}"
                );
            }
            if p[3] == "factory" {
                assert!(
                    m[8] + m[13] <= 2,
                    "nested literals need no intermediate takes: {line}"
                );
            }
            assert!(
                m[11] <= 8 * nodes,
                "linear in-place reset traversal: {line}"
            );
            if p[3] == "view" {
                assert_eq!(
                    m.iter().sum::<u64>(),
                    0,
                    "view passes no owning record: {line}"
                );
            }
            writeln!(csv, "{line},{opt}").unwrap();
            eprintln!("RECORD_COST {line},{opt}");
        }
    }
    if let Some(root) = root() {
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("operations.csv"), csv).unwrap();
        std::fs::write(root.join("operations.skd"), source).unwrap();
        std::fs::write(root.join("operations.c"), c).unwrap();
    }
}

fn native(c: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    let c = support::check_heap_allocations_at_exit(c);
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(
            &cc,
            &c,
            &workspace.0,
            &[opt, "-Werror=incompatible-pointer-types"],
        )
        .unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
    }
}

#[test]
fn every_partial_deep_copy_failure_preserves_both_values_and_region_cleanup() {
    let source = format!(
        "{}\nexternal fn record_fault_checks() returns i32\nif record_fault_checks()!=0 {{ return 1 }}\noutput(\"ok\")",
        declarations()
    );
    let mut checks = String::new();
    let mut setup = String::new();
    let mut regional = String::new();
    let mut copied = String::new();
    for i in 0..16 {
        let path = "child.".repeat(i);
        writeln!(setup,"RCHECK(sk_unicode_binding_assign_utf8(&source.{path}text,payload,sizeof(payload),SIZE_MAX,NULL));\nRCHECK(sk_unicode_binding_assign_utf8(&target.{path}text,(const unsigned char*)\"old\",3,SIZE_MAX,NULL));\nsource.{path}number=42; target.{path}number=17;").unwrap();
        writeln!(checks,"RCHECK(target.{path}number==17 && source.{path}number==42);\nRCHECK(sk_unicode_text_view(target.{path}text.value).info.bytes==3);\nRCHECK(!memcmp(sk_unicode_text_view(target.{path}text.value).data,\"old\",3));\nRCHECK(sk_unicode_text_view(source.{path}text.value).info.scalars==3);").unwrap();
        writeln!(regional,"RCHECK(regional.{path}__sku_region==&arena && regional.{path}text.region==&arena && !regional.{path}text.value.block);").unwrap();
        writeln!(copied,"RCHECK(out.{path}number==42);\nRCHECK(out.{path}text.value.block!=source.{path}text.value.block);\nRCHECK(sk_unicode_text_view(out.{path}text.value).info.bytes==sizeof(payload));\nRCHECK(!memcmp(sk_unicode_text_view(out.{path}text.value).data,payload,sizeof(payload)));").unwrap();
    }
    let c = format!(
        r#"{}
#define RCHECK(e) do {{ if (!(e)) {{ fprintf(stderr,"record check line %d: %s\n",__LINE__,#e); return 1; }} }} while (0)
int32_t record_fault_checks(void) {{
    const unsigned char payload[]={{0xd0,0xaf,0,0xf0,0x9f,0x99,0x82}};
    SkUnicodeRecord_15 source=sk_unicode_record_15_empty(NULL),target=sk_unicode_record_15_empty(NULL);
    {setup}
    size_t live=sk_test_allocations;
    for (size_t fail=0;fail<16;++fail) {{
        rp_budget=fail;
        RCHECK(!sk_unicode_record_15_copy(&target,&source));
        RCHECK(sk_test_allocations==live && rp_budget==SIZE_MAX);
        {checks}
    }}
    RCHECK(sk_unicode_record_15_copy(&target,&source));
    RCHECK(sk_unicode_record_15_copy(&target,&target));
    RCHECK(sk_test_allocations==live);
    sk_unicode_record_15_drop(&target);
    SkMemoryRegion arena;
    RCHECK(sk_mem_region_init(&arena,256,false));
    SkUnicodeRecord_15 regional=sk_unicode_record_15_empty(&arena);
    RCHECK(!sk_unicode_record_15_copy(&regional,&source) && arena.failed);
    {regional}
    sk_mem_region_clear(&arena); sk_unicode_record_15_drop(&regional); sk_mem_region_destroy(&arena);
    RCHECK(sk_mem_region_init(&arena,64,true));
    regional=sk_unicode_record_15_empty(&arena);
    RCHECK(sk_unicode_record_15_copy(&regional,&source));
    SkUnicodeRecord_15 out=sk_unicode_record_15_empty(NULL);
    RCHECK(sk_unicode_record_15_copy(&out,&regional));
    sk_mem_region_clear(&arena); sk_unicode_record_15_drop(&regional); sk_mem_region_destroy(&arena);
    {copied}
    sk_unicode_record_15_drop(&source); sk_unicode_record_15_drop(&out);
    RCHECK(!sk_test_allocations);
    return 0;
}}
"#,
        probe::instrument(&generate(&source))
    );
    // Leak counter declarations must precede the appended native assertions.
    native(&c, &["ok"]);
}

#[test]
fn value_arguments_snapshot_before_later_mutations_and_return_by_ownership() {
    let source = format!(
        r#"{}
fn change(edit M16 item) returns Int {{ item.{}="changed"
    return 0 }}
fn pass_value(M16 item,Int ignored) returns M16 {{ item.text="local"
    return item }}
new M16 original={}
new M16 result=pass_value(original,change(edit original))
output(result.text,"|",original.text,"|",result.{},"|",original.{})
"#,
        declarations(),
        leaf("M", 16),
        literal("M", 16, 16),
        leaf("M", 16),
        leaf("M", 16)
    );
    native(
        &generate(&source),
        &["local|xxxxxxxxxxxxxxxx|xxxxxxxxxxxxxxxx|changed"],
    );
}

#[test]
fn nested_literals_keep_evaluation_order_aliases_and_allocation_failure_atomicity() {
    let mut source=r#"
external fn record_fail(i32 count)
struct Leaf { Text a Text z }
struct Root { Leaf left Leaf right }
fn mark(edit Text trace,Int n) returns Text {
    trace=concat(trace,to_text(n))
    return concat("Я\0",to_text(n))
}
new Text trace=""
new Root ordered={right={z=mark(edit trace,4),a=mark(edit trace,3)},left={z=mark(edit trace,2),a=mark(edit trace,1)}}
output(trace,"|",len(ordered.left.a),"|",len(ordered.right.z))
new Root original={left={a="old1",z="old2"},right={a="old3",z="old4"}}
new Root saved=original
Memory arena=memory(1mb)
new Int caught=0
"#.to_owned();
    for budget in 0..8 {
        writeln!(source,"record_fail({budget})\nplace in arena {{ original={{right={{z=concat(\"new\",\"4\"),a=concat(\"new\",\"3\")}},left={{z=concat(\"new\",\"2\"),a=concat(\"new\",\"1\")}}}} }} on error {{ caught++ }}\narena.reset()\nif original.left.a!=\"old1\" or original.right.z!=\"old4\" {{ return 1 }}").unwrap();
    }
    source.push_str("output(caught)\noriginal={left={a=original.right.a,z=original.right.z},right={a=original.left.a,z=original.left.z}}\noutput(original.left.a,\"|\",original.right.z,\"|\",saved.left.a)\n");
    let c = format!(
        "{}\nvoid record_fail(int32_t count) {{ rp_budget=(size_t)count; }}\n",
        probe::instrument(&generate(&source))
    );
    native(&c, &["1234|3|3", "8", "old3|old2|old1"]);
}

#[test]
fn report_uninstrumented_nested_record_programs() {
    let Some(root) = root() else { return };
    assert!(support::audit_sanitizer_mode().is_none());
    let Some(cc) = support::compiler() else {
        return;
    };
    let mut source = declarations();
    let mut calls = String::new();
    for d in [1, 4, 16] {
        let t = format!("M{d}");
        helpers(&mut source, "M", d);
        writeln!(
            source,
            "fn make_{t}() returns {t} {{ return {} }}",
            literal("M", d, 256)
        )
        .unwrap();
        for op in ["copy", "value", "view", "echo", "factory"] {
            writeln!(source,"fn timed_{t}_{op}() returns Int {{\nnew {t} source=make_{t}()\nnew Int total=0\nnew Int i=0\nnew Time begin=now()\nwhile i<2000 {{").unwrap();
            match op {
                "copy" => writeln!(
                    source,
                    "new {t} saved=source\ntotal=total+{}",
                    observation("M", d, "saved")
                )
                .unwrap(),
                "value" => writeln!(source, "total=total+read_{t}(source)").unwrap(),
                "view" => writeln!(source, "total=total+view_{t}(view source)").unwrap(),
                "echo" => writeln!(
                    source,
                    "new {t} saved=echo_{t}(source)\ntotal=total+{}",
                    observation("M", d, "saved")
                )
                .unwrap(),
                "factory" => writeln!(
                    source,
                    "new {t} saved=make_{t}()\ntotal=total+{}",
                    observation("M", d, "saved")
                )
                .unwrap(),
                _ => unreachable!(),
            }
            writeln!(source,"i++ }}\nnew Duration spent=elapsed(begin)\nif total!=512000 {{ return 1 }}\noutput(\"{d},{op},\",as_nanoseconds(spent))\nreturn 0\n}}").unwrap();
            writeln!(calls, "timed_{t}_{op}()").unwrap();
        }
    }
    source.push_str(&calls);
    let c = generate(&source);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("timings.skd"), source).unwrap();
    std::fs::write(root.join("timings.c"), &c).unwrap();
    let mut csv = "depth,operation,optimization,internal_ns,process_ns\n".to_owned();
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        let mut rows = vec![Vec::new(); 15];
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
            assert_eq!(stdout.lines().count(), 15, "{stdout}");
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
            row.sort_by_key(|v| v.0);
            let (ns, process, name) = &row[1];
            writeln!(csv, "{name},{opt},{ns},{process}").unwrap();
            eprintln!("RECORD_TIMING {name},{opt},{ns},{process}");
        }
    }
    std::fs::write(root.join("timings.csv"), csv).unwrap();
    let version = std::process::Command::new(cc)
        .arg("--version")
        .output()
        .unwrap();
    std::fs::write(root.join("environment.txt"),format!("os={}\narch={}\ncompiler={}\nwarmup=1\nruns=3\n2000 operations per internal interval; paired process duration covers all 15 scenarios\n",std::env::consts::OS,std::env::consts::ARCH,String::from_utf8_lossy(&version.stdout))).unwrap();
}
