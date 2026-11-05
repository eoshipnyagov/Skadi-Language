#[path = "support/log_analyzer_probe.rs"]
mod probe;
mod support;

#[test]
fn analyzer_uses_current_unicode_and_exports_separate_audit_builds() {
    let source = include_str!("../benchmarks/log-analyzer/analyzer.skd");
    let generate = |source: &str| {
        let ast = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap();
        v01::codegen::transpile_unicode_program_to_c_with_options(
            &ast,
            v01::codegen::CodegenOptions {
                int_width: v01::codegen::IntWidth::I32,
                ..Default::default()
            },
        )
        .unwrap_or_else(|e| panic!("{e}"))
        .c_code
    };
    let normal = generate(source);
    let staged = generate(&probe::source(source));
    let builds = [
        ("normal", normal),
        ("timing", probe::instrument(&staged, false)),
        ("probe", probe::instrument(&staged, true)),
    ];
    if let Some(root) = std::env::var_os("SKADI_LOG_AUDIT_DIR") {
        let root = std::path::PathBuf::from(root);
        std::fs::create_dir_all(&root).unwrap();
        for (name, c) in &builds {
            std::fs::write(root.join(format!("{name}.c")), c).unwrap();
        }
        std::fs::write(root.join("stages.txt"), probe::STAGES.join("\n")).unwrap();
        std::fs::write(root.join("metrics.txt"), probe::METRICS.join("\n")).unwrap();
    }
    let Some(cc) = support::compiler() else {
        return;
    };
    for (name, c) in &builds {
        for opt in ["-O0", "-O2"] {
            let ws = support::Workspace::new();
            std::fs::write(ws.0.join("input"), b"1|42|2|12\n2|42|3|20\n3|1|0|9\nbad").unwrap();
            let exe = support::build(
                &cc,
                &support::check_heap_allocations_at_exit(c),
                &ws.0,
                &[opt],
            )
            .unwrap();
            let out = support::execute(&exe, &ws.0, &["input", "1"], "");
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
            let text = String::from_utf8(out.stdout).unwrap().replace("\r\n", "\n");
            assert!(
                text.starts_with("accepted=3\nrejected=1\nselected=2\ntotal=32\n"),
                "{text}"
            );
            assert!(text.contains("top=42:2:32:20\n"), "{text}");
            if *name == "probe" {
                let costs: Vec<Vec<u64>> = text
                    .lines()
                    .filter_map(|line| line.strip_prefix("audit_cost="))
                    .map(|line| line.split(',').map(|n| n.parse().unwrap()).collect())
                    .collect();
                assert_eq!(costs.len(), 8);
                let parse = &costs[3][1..];
                assert_eq!(parse[4], 0, "parsing does not strlen");
                assert_eq!(parse[5], 0, "parsing does not revalidate UTF-8");
                assert_eq!(parse[6], 0, "ASCII indexing needs no decoder");
                assert_eq!(parse[10], 1, "only the single slice needs a frame");
                assert_eq!(parse[11], 1, "no guard per indexed scalar");
                assert_eq!(costs[5][1], 0, "sorting needs no allocations");
                assert_eq!(
                    *costs[7].iter().rev().nth(1).unwrap(),
                    0,
                    "cleanup leaves no live bytes"
                );
            }
        }
    }
}
