mod support;
fn generate(source: &str, unicode: bool) -> Result<String, String> {
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap())?;
    if unicode {
        v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
            .map(|out| out.c_code)
    } else {
        v01::semantic_analysis::semantic_analyze(&program)?;
        Ok(v01::codegen::transpile_program_to_c(&program))
    }
}
fn run(source: &str, expected: &[&str], status: i32) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for unicode in [true, false] {
        let c = generate(source, unicode).unwrap();
        let workspace = support::Workspace::new();
        let exe = support::build(
            &cc,
            &support::check_heap_allocations_at_exit(&c),
            &workspace.0,
            &["-O2"],
        )
        .unwrap();
        let output = support::execute(&exe, &workspace.0, &[], "");
        assert_eq!(output.status.code(), Some(status), "{output:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .collect::<Vec<_>>(),
            expected
        );
    }
}
#[test]
fn script_mode_and_single_automatic_main_keep_exit_status_and_order() {
    run(
        "output(\"first\")\noutput(\"second\")",
        &["first", "second"],
        0,
    );
    run("fn main() { output(\"once\") }", &["once"], 0);
    run(
        "fn helper() returns Int { return 7 }\nfn main() returns Int { output(\"once\")\nreturn helper() }",
        &["once"],
        7,
    );
    run(
        "struct Row { Int x }\nlabel State { Ready = 0 }\nfn main() { new Row row = {x = 9}\noutput(row.x) }",
        &["9"],
        0,
    );
}
#[test]
fn executable_statements_and_all_top_level_initializers_conflict_with_main() {
    for statement in [
        "output(1)",
        "new Int value = 1",
        "constant Int value = 1",
        "Memory arena = memory(1kb)",
        "loop { break }",
        "pass",
        "new Text text = concat(\"a\", \"b\")",
    ] {
        for source in [
            format!("{statement}\nfn main() {{ pass }}"),
            format!("fn main() {{ pass }}\n{statement}"),
        ] {
            for unicode in [true, false] {
                let error = generate(&source, unicode).unwrap_err();
                assert!(
                    error.contains("SC-SEM-040")
                        && error.contains("line")
                        && error.contains("cannot be mixed")
                        && error.contains("move this statement"),
                    "{error}"
                );
            }
        }
    }
}
#[test]
fn explicit_recursive_nested_and_task_calls_are_rejected() {
    for source in [
        "fn main() { main() }",
        "fn main() returns Int { return main() }",
        "fn helper() { main() }\nfn main() { helper() }",
        "fn main() { Task worker = run main()\nwait worker }",
        "fn main() { imported.main() }",
    ] {
        for unicode in [true, false] {
            let error = generate(source, unicode).unwrap_err();
            assert!(
                error.contains("SC-SEM-040") && error.contains("cannot be called explicitly"),
                "{error}"
            );
        }
    }
}
#[test]
fn a_struct_method_named_main_is_not_the_entrypoint() {
    run(
        "struct Counter { Int value\nfn main() returns Int { return my.value } }\nfn main() { new Counter counter = {value = 3}\noutput(counter.main()) }",
        &["3"],
        0,
    );
}
#[test]
fn invalid_entrypoint_signatures_are_frontend_errors() {
    for source in [
        "fn main(Int value) { pass }",
        "danger fn main() { return }",
        "fn main() returns Float { return 1.0 }",
    ] {
        let error = generate(source, true).unwrap_err();
        assert!(
            error.contains("SC-SEM-040") && error.contains("entrypoint 'main' must"),
            "{error}"
        );
    }
}
