use crate::{builtin_cases, extended_cases, support};

pub fn run_case(case: &extended_cases::Case, formatted: bool) {
    let Some(cc) = support::compiler() else {
        return;
    };
    let source = if formatted {
        let once = v01::formatter::format_source(&case.source).expect("format supported source");
        assert_eq!(
            v01::formatter::format_source(&once).unwrap(),
            once,
            "formatter idempotence: {}",
            case.name
        );
        once
    } else {
        case.source.clone()
    };
    let mut c = support::generate(&source);
    c.push_str(case.c_tail);
    if case.poison {
        c = support::poison_freed_text(&c);
    }
    if case.leaks {
        c = support::check_heap_allocations_at_exit(&c);
    }
    for flags in [vec![], vec!["-O2"]] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &flags)
            .unwrap_or_else(|error| panic!("{}: {error}", case.name));
        let expected: Vec<_> = case.expected.iter().map(String::as_str).collect();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &expected);
    }
}

pub fn isolated_builtin(case: &builtin_cases::Case, wrapped: bool) {
    let Some(cc) = support::compiler() else {
        return;
    };
    let source = if wrapped {
        format!(
            "fn isolated() returns Int {{\n{}\nreturn 0\n}}\nisolated()\n",
            case.body
        )
    } else {
        case.body.clone()
    };
    let c = if matches!(
        case.name,
        "replace"
            | "text_bytes"
            | "text_from_utf8"
            | "split"
            | "join"
            | "symbol_text"
            | "symbol_code"
            | "symbol_from_text"
            | "symbol_from_code"
    ) {
        let program = v01::parser::parse_program(&v01::lexer::lex(&source).unwrap()).unwrap();
        v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
            .expect("Unicode-only builtin must use the default backend")
            .c_code
    } else {
        // Retain explicit reference fixtures for pre-migration builtin contracts.
        support::generate(&source)
    };
    for flags in [vec![], vec!["-O2"]] {
        let workspace = support::Workspace::new();
        std::fs::create_dir(workspace.0.join("fixture")).unwrap();
        std::fs::write(workspace.0.join("fixture/data.txt"), "fixture").unwrap();
        let exe = support::build(&cc, &c, &workspace.0, &flags)
            .unwrap_or_else(|error| panic!("{} wrapped={wrapped}: {error}", case.name));
        support::assert_lines(
            &support::execute(&exe, &workspace.0, &["alpha", ""], "hello\n\n"),
            &case.expected,
        );
    }
}

pub fn all_cases() -> Vec<extended_cases::Case> {
    extended_cases::ownership()
        .into_iter()
        .chain(extended_cases::numbers())
        .chain(extended_cases::data())
        .chain(extended_cases::abi())
        .chain(extended_cases::concurrency())
        .chain(extended_cases::generated_bits())
        .chain(extended_cases::canvas_properties())
        .collect()
}

pub fn run_defect(id: &str) {
    let cases: Vec<_> = all_cases()
        .into_iter()
        .filter(|case| {
            case.defect == Some(id)
                || match id {
                    "KR-007" => matches!(
                        case.name,
                        "returned_struct_text" | "task_allocated_text_result"
                    ),
                    "KR-011" => case.name == "struct_field_survives_assignment",
                    "KR-024" => case.name == "channel_struct_text_lifetime",
                    _ => false,
                }
        })
        .collect();
    assert!(!cases.is_empty(), "no reproducer for {id}");
    let mut failures = Vec::new();
    for mut case in cases {
        if id == "KR-023" {
            case.leaks = false;
        }
        if std::panic::catch_unwind(|| run_case(&case, false)).is_err() {
            failures.push(case.name);
        }
    }
    assert!(failures.is_empty(), "{id}: broken cases: {failures:?}");
}
