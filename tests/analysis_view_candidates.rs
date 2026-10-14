use v01::{
    analysis::{AnalysisFactKind, collect_analysis_facts},
    lexer::lex,
    parser::parse_program,
};

fn hints(source: &str) -> Vec<v01::analysis::AnalysisFact> {
    let program = parse_program(&lex(source).unwrap()).unwrap();
    v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
        .unwrap();
    collect_analysis_facts(&program)
        .into_iter()
        .filter(|fact| fact.kind == AnalysisFactKind::ReadOnlyListParameter)
        .collect()
}

#[test]
fn readonly_queries_iteration_and_local_accumulators_suggest_view() {
    for body in [
        "return len(values)",
        "new Int total = 0\niterate values as value { total = total + value }\nreturn total",
        "new Int index = 0\nnew Int total = 0\nwhile index < len(values) { total = total + values[index]\nindex++ }\nreturn total",
        "if len(values) > 0 { return values[0] } else { return 0 }",
    ] {
        let source = format!(
            "fn inspect(Int List values) returns Int {{\n{body}\n}}\nnew Int List data = [1, 2]\noutput(inspect(data))"
        );
        let facts = hints(&source);
        assert_eq!(facts.len(), 1, "{source}");
        assert_eq!(facts[0].code, "SC-AN-401");
        assert_eq!(facts[0].subject.as_deref(), Some("values"));
        assert_eq!(facts[0].context, "function 'inspect'");
        assert!(
            facts[0].action.contains("view Int List values")
                && facts[0].action.contains("snapshot is intentional")
        );
        let viewed = source
            .replace("inspect(Int List values)", "inspect(view Int List values)")
            .replace("inspect(data)", "inspect(view data)");
        assert!(
            hints(&viewed).is_empty(),
            "already-view parameters need no suggestion"
        );
    }
}

#[test]
fn mutations_unknown_effects_and_intentional_list_returns_do_not_suggest_view() {
    for body in [
        "values[0] = 7\nreturn len(values)",
        "values.push(7)\nreturn len(values)",
        "values = [7]\nreturn len(values)",
        "touch()\nreturn len(values)",
        "new Int List copy = values\ncopy.push(7)\nreturn len(copy)",
        "return 0",
    ] {
        let source = format!(
            "fn touch() returns Int {{ return 0 }}\nfn inspect(Int List values) returns Int {{\n{body}\n}}\nnew Int List data = [1]\noutput(inspect(data))"
        );
        assert!(hints(&source).is_empty(), "{source}");
    }
    assert!(hints("fn snapshot(Int List values) returns Int List { return values }").is_empty());
}

#[test]
fn task_entries_and_unknown_global_mutation_are_not_readonly_candidates() {
    let source = "fn inspect(Int List values) returns Int { return len(values) }\nnew Int List data = [1]\nTask(Int) task = run inspect(data)\nnew Int count = wait task\noutput(count)";
    assert!(hints(source).is_empty());
    let source = "new Int List data = [1]\nfn touch() returns Int { data.push(2)\nreturn 0 }\nfn inspect(Int List values) returns Int { touch()\nreturn len(values) }\noutput(inspect(data))";
    // AST-only guard for nonlocal effects, not a claim of global capture lowering.
    let program = parse_program(&lex(source).unwrap()).unwrap();
    assert!(
        !collect_analysis_facts(&program)
            .iter()
            .any(|fact| fact.kind == AnalysisFactKind::ReadOnlyListParameter)
    );
}
