mod support;
fn generate(source: &str, unicode: bool) -> Result<String, String> {
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap())?;
    if unicode {
        v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
            .map(|output| output.c_code)
    } else {
        v01::semantic_analysis::semantic_analyze(&program)?;
        Ok(v01::codegen::transpile_program_to_c(&program))
    }
}
fn run(source: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for unicode in [true, false] {
        for source in [
            source.to_string(),
            v01::formatter::format_source(source).unwrap(),
        ] {
            let c = generate(&source, unicode).unwrap_or_else(|error| panic!("{error}\n{source}"));
            let workspace = support::Workspace::new();
            let exe = support::build(
                &cc,
                &support::check_heap_allocations_at_exit(&c),
                &workspace.0,
                &["-O2"],
            )
            .unwrap();
            support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
        }
    }
}
#[test]
fn parser_keeps_clear_an_ordinary_call_and_reset_a_region_intrinsic() {
    let program =
        v01::parser::parse_program(&v01::lexer::lex("value.clear()\nregion.reset()").unwrap())
            .unwrap();
    assert!(
        matches!(&program.statements[0], v01::ast_nodes::Statement::ExpressionStatement { expr, .. } if matches!(expr.as_ref(), v01::ast_nodes::Expression::Call { name, args } if name == "value.clear" && args.is_empty()))
    );
    assert!(
        matches!(&program.statements[1], v01::ast_nodes::Statement::MemoryClear { memory_name, .. } if memory_name == "region")
    );
    let formatted = v01::formatter::format_source("value.clear()\nregion.reset()").unwrap();
    assert!(formatted.contains("value.clear()") && formatted.contains("region.reset()"));
    assert!(
        v01::parser::parse_program(&v01::lexer::lex("region.reset() unexpected").unwrap()).is_err()
    );
}
#[test]
fn ordinary_clear_methods_and_canvas_clear_keep_their_own_semantics() {
    run(
        r#"
struct Counter {
    Int value
    fn clear() { my.value = 0 }
}
new Counter counter = {value = 9}
counter.clear()
output(counter.value)
Canvas actual = canvas(2, 2)
Canvas expected = canvas(2, 2)
actual.clear(Color.red)
expected.clear(Color.red)
output(actual.checksum() == expected.checksum())
"#,
        &["0", "true"],
    );
}
#[test]
fn reset_reuses_storage_keeps_independent_copies_and_works_through_functions() {
    run(
        r#"
fn clean(Memory region) { region.reset() }
Memory region = memory(2kb)
new Text saved = "old"
place in region { saved = concat("kept", " value") }
clean(region)
place in region { output(concat("re", "used")) }
region.reset()
output(saved)
"#,
        &["reused", "kept value"],
    );
}
#[test]
fn clear_on_memory_has_a_migration_hint_and_reset_requires_memory() {
    for unicode in [true, false] {
        let error = generate("Memory region = memory(1kb)\nregion.clear()", unicode).unwrap_err();
        assert!(
            error.contains("SC-SEM-040") && error.contains("Memory.reset()"),
            "{error}"
        );
        for source in [
            "new Int number = 1\nnumber.reset()",
            "new Int List values = []\nvalues.clear()",
            "Canvas frame = canvas(1,1)\nframe.clear()",
            "Memory region = memory(1kb)\noutput(region.reset())",
            "Memory region = memory(1kb)\nregion.reset(1)",
        ] {
            let error = generate(source, unicode).unwrap_err();
            assert!(
                error.contains("Semantic error") && error.contains("SC-SEM-"),
                "{error}"
            );
        }
    }
}
#[test]
fn reset_keeps_transitive_active_child_and_stale_value_rejections() {
    for source in [
        "Memory parent = memory(4kb)\nplace in parent { Memory child = memory.child(1kb)\nplace in child { parent.reset() } }",
        "fn clean(Memory region) { region.reset() }\nMemory region = memory(1kb)\nplace in region { clean(region) }",
        "fn clean(Memory region) { region.reset() }\nfn make(Memory region) returns Text { place in region { return concat(\"a\",\"b\") } }\nMemory region = memory(1kb)\nnew Text saved = make(region)\nclean(region)\noutput(saved)",
    ] {
        for unicode in [true, false] {
            let error = generate(source, unicode).unwrap_err();
            assert!(
                error.contains("Semantic error")
                    && (error.contains("SC-SEM-061") || error.contains("SC-SEM-060")),
                "{error}"
            );
        }
    }
}
