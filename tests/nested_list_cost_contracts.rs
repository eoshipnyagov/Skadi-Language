//! Current Unicode nested containers: independent snapshots versus extra copies.
#[path = "support/nested_list_probe.rs"]
mod probe;
mod support;
use std::fmt::Write;

const CASES: [(usize, usize, usize); 5] = [
    (4, 4, 16),
    (16, 4, 16),
    (64, 4, 16),
    (4, 64, 16),
    (4, 256, 256),
];
const OPS: [&str; 12] = [
    "copy",
    "value",
    "view",
    "index",
    "push_named",
    "push_index",
    "push_fresh",
    "set_named",
    "set_index",
    "set_fresh",
    "pop",
    "iterate",
];

fn generate(source: &str) -> String {
    eprintln!("nested list fixture: lex {} bytes", source.len());
    let tokens = v01::lexer::lex(source).unwrap();
    eprintln!("nested list fixture: parse {} tokens", tokens.len());
    let ast = v01::parser::parse_program(&tokens).unwrap();
    eprintln!("nested list fixture: lower");
    v01::codegen::transpile_unicode_program_to_c_with_options(&ast, Default::default())
        .unwrap_or_else(|e| panic!("{e}\n{source}"))
        .c_code
}
fn root() -> Option<std::path::PathBuf> {
    std::env::var_os("SKADI_NESTED_LIST_REPORT_DIR").map(Into::into)
}
fn prelude() -> String {
    r#"
struct Row { Text title Int List numbers }
fn make_numbers(Int width) returns Int List {
    new Int List values=[]
    new Int i=0
    while i<width { values.push(1)
    i++ }
    return values
}
fn make_words(Int width,Text word) returns Text List {
    new Text List values=[]
    new Int i=0
    while i<width { values.push(word)
    i++ }
    return values
}
fn make_record(Int width,Text word) returns Row {
    return {title=concat(word,"!"),numbers=make_numbers(width)}
}
"#
    .to_owned()
}
fn item(shape: &str) -> &str {
    match shape {
        "matrix" => "Int List",
        "words" => "Text List",
        "records" => "Row",
        _ => unreachable!(),
    }
}
fn make(shape: &str, width: usize, payload: usize) -> String {
    match shape {
        "matrix" => format!("make_numbers({width})"),
        "words" => format!("make_words({width},\"{}\")", "x".repeat(payload)),
        "records" => format!("make_record({width},\"{}\")", "x".repeat(payload)),
        _ => unreachable!(),
    }
}
fn helpers(source: &mut String, shape: &str) {
    let t = item(shape);
    writeln!(source,"fn read_{shape}({t} List values) returns Int {{ return len(values) }}\nfn view_{shape}(view {t} List values) returns Int {{ return len(values) }}").unwrap();
}
fn setup(source: &mut String, shape: &str, n: usize, width: usize, payload: usize, spare: bool) {
    let t = item(shape);
    writeln!(source,"new {t} List values=[]\nnew Int j=0\nwhile j<{n} {{ values.push({})\nj++ }}\nnew {t} named={}",make(shape,width,payload),make(shape,width,payload)).unwrap();
    if spare {
        source.push_str("named=values.pop() on error { return 1 }\n");
    }
}
fn operation(source: &mut String, shape: &str, op: &str, width: usize, payload: usize) {
    let t = item(shape);
    match op {
        "copy" => writeln!(source, "new {t} List saved=values\nresult=len(saved)").unwrap(),
        "value" => writeln!(source, "result=read_{shape}(values)").unwrap(),
        "view" => writeln!(source, "result=view_{shape}(view values)").unwrap(),
        "index" => writeln!(
            source,
            "new {t} saved=values[0]\nresult={}",
            if shape == "records" {
                "len(saved.numbers)"
            } else {
                "len(saved)"
            }
        )
        .unwrap(),
        "push_named" => source.push_str("values.push(named)\nresult=len(values)\n"),
        "push_index" => source.push_str("values.push(values[0])\nresult=len(values)\n"),
        "push_fresh" => writeln!(
            source,
            "values.push({})\nresult=len(values)",
            make(shape, width, payload)
        )
        .unwrap(),
        "set_named" => source.push_str("values[0]=named\nresult=len(values)\n"),
        "set_index" => source.push_str("values[0]=values[1]\nresult=len(values)\n"),
        "set_fresh" => writeln!(
            source,
            "values[0]={}\nresult=len(values)",
            make(shape, width, payload)
        )
        .unwrap(),
        "pop" => source.push_str("named=values.pop() on error { return 1 }\nresult=len(values)\n"),
        "iterate" => writeln!(
            source,
            "iterate values as row {{ result=result+{} }}",
            if shape == "records" {
                "len(row.numbers)"
            } else {
                "len(row)"
            }
        )
        .unwrap(),
        _ => unreachable!(),
    }
}
fn operations(shape: &str, n: usize, width: usize, payload: usize) -> String {
    let mut source = format!("{}{}", probe::DECLARATIONS, prelude());
    let mut calls = String::new();
    helpers(&mut source, shape);
    for op in OPS {
        let name = format!("case_{shape}_{n}_{width}_{payload}_{op}");
        writeln!(source, "fn {name}() returns Int {{").unwrap();
        setup(
            &mut source,
            shape,
            n,
            width,
            payload,
            op.starts_with("push"),
        );
        source.push_str("new Int result=0\nlp_begin()\n");
        // Keep local teardown inside the measured interval.
        source.push_str("if true {\n");
        operation(&mut source, shape, op, width, payload);
        source.push_str("}\nlp_end()\n");
        write!(
            source,
            "output(\"{shape},{n},{width},{payload},{op},\",result"
        )
        .unwrap();
        for i in 0..probe::METRICS.len() {
            write!(source, ",\",\",lp_read({i})").unwrap();
        }
        source.push_str(")\nreturn 0\n}\n");
        writeln!(calls, "{name}()").unwrap();
    }
    source.push_str(&calls);
    source
}

#[test]
fn depth_width_and_payload_operation_budgets() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let mut csv = format!(
        "shape,rows,width,payload,operation,result,{},optimization\n",
        probe::METRICS.join(",")
    );
    for shape in ["matrix", "words", "records"] {
        for (n, width, payload) in CASES {
            let source = operations(shape, n, width, payload);
            let c = probe::instrument(&generate(&source));
            if let Some(root) = root() {
                std::fs::create_dir_all(&root).unwrap();
                let name = format!("operations_{shape}_{n}_{width}_{payload}");
                std::fs::write(root.join(format!("{name}.skd")), source).unwrap();
                std::fs::write(root.join(format!("{name}.c")), &c).unwrap();
            }
            for opt in ["-O0", "-O2"] {
                let ws = support::Workspace::new();
                let exe =
                    support::build(&cc, &c, &ws.0, &[opt, "-Werror=incompatible-pointer-types"])
                        .unwrap();
                let out = support::execute(&exe, &ws.0, &[], "");
                assert!(
                    out.status.success(),
                    "{}",
                    String::from_utf8_lossy(&out.stderr)
                );
                let stdout = String::from_utf8(out.stdout).unwrap();
                assert_eq!(stdout.lines().count(), OPS.len());
                for line in stdout.lines() {
                    let p: Vec<_> = line.split(',').collect();
                    assert_eq!(p.len(), 23, "{line}");
                    let n: u64 = p[1].parse().unwrap();
                    let width: u64 = p[2].parse().unwrap();
                    let result: u64 = p[5].parse().unwrap();
                    let m: Vec<u64> = p[6..].iter().map(|s| s.parse().unwrap()).collect();
                    assert_eq!(
                        result,
                        match p[4] {
                            "index" => width,
                            "pop" => n - 1,
                            "iterate" => n * width,
                            _ => n,
                        },
                        "{line}"
                    );
                    assert_eq!(m[9], 0, "no Unicode revalidation: {line}");
                    if p[4] == "view" {
                        assert_eq!(m.iter().sum::<u64>(), 0, "{line}");
                    }
                    if p[4] == "pop" {
                        assert_eq!(m[0] + m[6], 0, "same-allocator pop transfers: {line}");
                    }
                    let unit = if p[0] == "records" { 2 } else { 1 };
                    let mut growth = 1;
                    let mut capacity = 4;
                    while capacity < width {
                        capacity *= 2;
                        growth += 1;
                    }
                    let allocations = match p[4] {
                        "view" | "pop" => 0,
                        "copy" | "value" => 1 + n * unit,
                        "iterate" => n * unit,
                        "index" | "push_named" | "push_index" | "set_named" | "set_index" => unit,
                        "push_fresh" | "set_fresh" => {
                            growth
                                + match p[0] {
                                    "words" => width,
                                    "records" => 1,
                                    _ => 0,
                                }
                        }
                        _ => unreachable!(),
                    };
                    assert_eq!(
                        m[0], allocations,
                        "only one required snapshot or fresh construction: {line}"
                    );
                    if matches!(p[4], "push_index" | "push_fresh") {
                        assert_eq!(m[13], 0, "owning temporaries use take: {line}");
                        assert_eq!(m[14], 1, "{line}");
                    }
                    if matches!(p[4], "set_index" | "set_fresh") {
                        assert_eq!(m[15], 0, "owning temporaries use take: {line}");
                        assert_eq!(m[16], 1, "{line}");
                    }
                    writeln!(csv, "{line},{opt}").unwrap();
                    eprintln!("NESTED_LIST_COST {line},{opt}");
                }
            }
        }
    }
    if let Some(root) = root() {
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("operations.csv"), csv).unwrap();
    }
}

#[test]
fn report_uninstrumented_nested_list_programs() {
    let Some(root) = root() else { return };
    assert!(support::audit_sanitizer_mode().is_none());
    let Some(cc) = support::compiler() else {
        return;
    };
    let mut source = prelude();
    let mut calls = String::new();
    let mut count = 0;
    for shape in ["matrix", "words", "records"] {
        helpers(&mut source, shape);
        for width in [4, 64, 256] {
            for op in ["push_index", "set_index", "push_fresh", "set_fresh"] {
                let name = format!("timed_{shape}_{width}_{op}");
                writeln!(source, "fn {name}() returns Int {{").unwrap();
                setup(&mut source, shape, 4, width, 16, true);
                source.push_str("new Int total=0\nnew Int i=0\nnew Time begin=now()\nwhile i<1000 {\nnew Int result=0\n");
                operation(&mut source, shape, op, width, 16);
                if op.starts_with("push") {
                    source.push_str("named=values.pop() on error { return 1 }\n");
                }
                source.push_str("total=total+result\ni++ }\nnew Duration spent=elapsed(begin)\n");
                let expected = if op.starts_with("push") { 4000 } else { 3000 };
                writeln!(source,"if total!={expected} {{ return 1 }}\noutput(\"{shape},{width},{op},\",as_nanoseconds(spent))\nreturn 0\n}}").unwrap();
                writeln!(calls, "{name}()").unwrap();
                count += 1;
            }
        }
    }
    source.push_str(&calls);
    let c = generate(&source);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("timings.skd"), source).unwrap();
    std::fs::write(root.join("timings.c"), &c).unwrap();
    let mut csv = "shape,width,operation,optimization,internal_ns,process_ns\n".to_owned();
    for opt in ["-O0", "-O2"] {
        let ws = support::Workspace::new();
        let exe = support::build(&cc, &c, &ws.0, &[opt]).unwrap();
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
            assert_eq!(stdout.lines().count(), count);
            for (i, line) in stdout.lines().enumerate() {
                let p: Vec<_> = line.split(',').collect();
                if run > 0 {
                    rows[i].push((p[3].parse::<u128>().unwrap(), process, p[..3].join(",")));
                }
            }
        }
        for mut row in rows {
            row.sort_by_key(|r| r.0);
            let (ns, process, name) = &row[1];
            writeln!(csv, "{name},{opt},{ns},{process}").unwrap();
        }
    }
    std::fs::write(root.join("timings.csv"), csv).unwrap();
    let version = std::process::Command::new(cc)
        .arg("--version")
        .output()
        .unwrap();
    std::fs::write(root.join("environment.txt"),format!("os={}\narch={}\ncompiler={}\nwarmup=1\nruns=3\n1000 operations per interval; process duration covers {count} scenarios\n",std::env::consts::OS,std::env::consts::ARCH,String::from_utf8_lossy(&version.stdout))).unwrap();
}

fn native(source: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    let c = support::check_heap_allocations_at_exit(&generate(source));
    for opt in ["-O0", "-O2"] {
        let ws = support::Workspace::new();
        let exe =
            support::build(&cc, &c, &ws.0, &[opt, "-Werror=incompatible-pointer-types"]).unwrap();
        support::assert_lines(&support::execute(&exe, &ws.0, &[], ""), expected);
    }
}

#[test]
fn fresh_and_indexed_mutations_preserve_aliases_evaluation_order_and_regions() {
    native(
        r#"
struct Row { Text title Int List numbers }
struct Box { Row List rows }
fn fresh(Int n) returns Int List { return [n,n+1] }
fn make_row() returns Row { return {title=concat("Я\0","🙂"),numbers=[4,5]} }
fn alter_matrix(edit Int List List matrix,edit Int trace) returns Int List {
    trace=trace*10+2
    matrix.push([6])
    matrix[0]=[7]
    return [8,9]
}
fn slot(edit Int trace) returns Int { trace=trace*10+1
return 0 }
new Int List List matrix=[[1,2],[3,4],[5],[6]]
matrix.push(matrix[0])
matrix[0]=matrix[1]
matrix[1][0]=99
output(matrix[0][0],"|",matrix[4][0])
new Int trace=0
matrix[slot(edit trace)]=alter_matrix(edit matrix,edit trace)
output(trace,"|",matrix[0][0],"|",len(matrix))
new Int List row=[12,13]
matrix[0]=row
row[0]=100
output(matrix[0][0],"|",row[0])
Memory arena=memory(64b,allow grow)
place in arena {
    matrix[0]=fresh(20)
    matrix.push(fresh(30))
}
arena.reset()
output(matrix[0][1],"|",matrix[6][1])
new Box box={rows=[make_row()]}
box.rows.push(make_row())
box.rows[0]=box.rows[1]
box.rows[1]={title="changed",numbers=[99]}
new Row saved=box.rows[0]
output(len(saved.title),"|",saved.numbers[1])
box.rows[0]={title=saved.title,numbers=saved.numbers}
saved.numbers[0]=100
new Row still=box.rows[0]
output(still.numbers[0])
"#,
        &["3|1", "12|8|6", "12|100", "21|31", "3|5", "4"],
    );
}

#[test]
fn recursive_record_lists_and_direct_nested_access_have_linear_budgets() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let mut source = format!(
        r#"{}
struct Node {{ Text title Node List children }}
struct Grid {{ Int List List rows }}
fn tree(Int depth) returns Node {{
    if depth==0 {{ return {{title=concat("Я","🙂"),children=[]}} }}
    return {{title=concat("Я","🙂"),children=[tree(depth-1)]}}
}}
fn count(Node node) returns Int {{ return len(node.children) }}
fn view_count(view Node node) returns Int {{ return len(node.children) }}
"#,
        probe::DECLARATIONS
    );
    let mut calls = String::new();
    for depth in [1, 4, 16] {
        for op in ["copy", "value", "view"] {
            writeln!(source,"fn check_{depth}_{op}() returns Int {{\nnew Node original=tree({depth})\nnew Int result=0\nlp_begin()\nif true {{").unwrap();
            match op {
                "copy" => source.push_str("new Node saved=original\nresult=len(saved.children)\n"),
                "value" => source.push_str("result=count(original)\n"),
                "view" => source.push_str("result=view_count(view original)\n"),
                _ => unreachable!(),
            }
            writeln!(source,"}}\nlp_end()\noutput(\"{depth},{op},\",result,\",\",lp_read(0),\",\",lp_read(6))\nreturn 0\n}}").unwrap();
            writeln!(calls, "check_{depth}_{op}()").unwrap();
        }
    }
    source.push_str(&calls);
    source.push_str("new Grid grid={rows=[[1,2],[3,4]]}\nlp_begin()\ngrid.rows[0][1]=9\nnew Int result=grid.rows[0][1]+grid.rows[1][0]\nlp_end()\noutput(\"grid,\",result,\",\",lp_read(0),\",\",lp_read(6))\n");
    let c = probe::instrument(&generate(&source));
    for opt in ["-O0", "-O2"] {
        let ws = support::Workspace::new();
        let exe = support::build(&cc, &c, &ws.0, &[opt]).unwrap();
        let out = support::execute(&exe, &ws.0, &[], "");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let stdout = String::from_utf8(out.stdout).unwrap();
        assert_eq!(stdout.lines().count(), 10);
        for line in stdout.lines().take(9) {
            let p: Vec<_> = line.split(',').collect();
            let depth: usize = p[0].parse().unwrap();
            let allocations: usize = p[3].parse().unwrap();
            assert_eq!(p[2], "1", "{line}");
            assert_eq!(
                allocations,
                if p[1] == "view" { 0 } else { 2 * depth + 1 },
                "{line}"
            );
            let copied: usize = p[4].parse().unwrap();
            assert_eq!(
                copied,
                if p[1] == "view" { 0 } else { 7 * (depth + 1) },
                "only Text payload bytes: {line}"
            );
        }
        assert_eq!(stdout.lines().last().unwrap(), "grid,12,0,0");
    }
}

#[test]
fn take_helpers_keep_targets_atomic_on_partial_copy_and_growth_failure() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let c = probe::instrument(&generate(
        "struct Row { Text title Int List numbers }\nfn read_rows(view Row List rows) returns Int { return len(rows) }",
    ));
    let prefix = &c[..c.find("int main(void)").unwrap()];
    let body = r#"
#define CHECK(x) do { if(!(x)) { fprintf(stderr,"failed: %s at %d\n",#x,__LINE__); return 1; } } while(0)
static bool prepare(SkUnicodeRecord_0 *row,SkMemoryRegion *region,const char *name) {
    *row=sk_unicode_record_0_empty(region);
    if(!sk_unicode_binding_assign_utf8(&row->title,(const unsigned char*)name,strlen(name),SIZE_MAX,NULL)) return false;
    SkInt n=7;
    return sk_unicode_pod_list_int_push(&row->numbers,&n,NULL);
}
int main(void) {
    lp_begin(); lp_end();
    SkUnicodeRecord_0 seed=sk_unicode_record_0_empty(NULL);
    CHECK(prepare(&seed,NULL,"old"));
    SkUnicodeAggregateList_0 list=sk_unicode_aggregate_list_0_empty(NULL);
    for(int i=0;i<4;++i) CHECK(sk_unicode_aggregate_list_0_push(&list,&seed,NULL));
    SkUnicodeRecord_0 *slots=list.data;
    const SkUnicodeTextBlock *old_title=list.data[0].title.value.block;
    SkInt *old_numbers=list.data[0].numbers.data;
    SkMemoryRegion region;
    CHECK(sk_mem_region_init(&region,4096,false));
    SkUnicodeRecord_0 source=sk_unicode_record_0_empty(&region);
    CHECK(prepare(&source,&region,"new"));
    const SkUnicodeTextBlock *source_title=source.title.value.block;
    SkInt *source_numbers=source.numbers.data;
    size_t baseline=mp_live;
    for(size_t budget=0;budget<2;++budget) {
        mp_budget=budget;
        CHECK(!sk_unicode_aggregate_list_0_set_take(&list,0,&source,NULL));
        CHECK(mp_budget==SIZE_MAX && mp_live==baseline);
        CHECK(list.data==slots && list.length==4);
        CHECK(list.data[0].title.value.block==old_title && list.data[0].numbers.data==old_numbers);
        CHECK(source.title.value.block==source_title && source.numbers.data==source_numbers);
        CHECK(source.numbers.data[0]==7);
    }
    CHECK(sk_unicode_aggregate_list_0_set_take(&list,0,&source,NULL));
    CHECK(!source.title.value.block && !source.numbers.data);
    sk_mem_region_clear(&region); sk_mem_region_destroy(&region);
    sk_unicode_record_0_drop(&source);
    CHECK(list.data[0].title.value.block->info.scalars==3 && list.data[0].numbers.data[0]==7);
    SkUnicodeRecord_0 fresh=sk_unicode_record_0_empty(NULL);
    CHECK(prepare(&fresh,NULL,"bounds"));
    source_title=fresh.title.value.block;
    SkUnicodeTextError error={0};
    CHECK(!sk_unicode_aggregate_list_0_set_take(&list,4,&fresh,&error));
    CHECK(error.kind==SK_UNICODE_TEXT_BOUNDS && fresh.title.value.block==source_title);
    sk_unicode_record_0_drop(&fresh);
    for(int i=0;i<3;++i) {
        baseline=mp_live;
        CHECK(prepare(&fresh,NULL,"append"));
        mp_budget=0;
        CHECK(!sk_unicode_aggregate_list_0_push_take(&list,&fresh,NULL));
        CHECK(mp_budget==SIZE_MAX && mp_live==baseline);
        CHECK(list.data==slots && list.length==4 && list.data[0].numbers.data[0]==7);
        CHECK(!fresh.title.value.block && !fresh.numbers.data);
        sk_unicode_record_0_drop(&fresh);
    }
    sk_unicode_aggregate_list_0_drop(&list); sk_unicode_record_0_drop(&seed);
    CHECK(mp_live==0);
    puts("ok"); return 0;
}
"#;
    let c = format!("{prefix}\n{body}");
    for opt in ["-O0", "-O2"] {
        let ws = support::Workspace::new();
        let exe = support::build(&cc, &c, &ws.0, &[opt]).unwrap();
        support::assert_lines(&support::execute(&exe, &ws.0, &[], ""), &["ok"]);
    }
}
