#[path = "support/fault_cases.rs"]
mod fault_cases;
mod support;

#[test]
fn fault_exclusions_have_documented_reproducers() {
    let mut names = std::collections::BTreeSet::new();
    for case in fault_cases::cases() {
        assert!(
            names.insert(case.name),
            "duplicate fault case {}",
            case.name
        );
        if let Some(id) = case.defect {
            assert!(include_str!("../docs/behavior-audit.md").contains(&format!("| {id} |")));
            assert!(include_str!("known_regressions.rs").contains(&format!("#[ignore = \"{id}:")));
        }
    }
}

#[test]
fn e2e_fault_boundaries_preserve_state_and_report_errors() {
    let mut failures = Vec::new();
    for case in fault_cases::cases()
        .into_iter()
        .filter(|case| case.defect.is_none())
    {
        if std::panic::catch_unwind(|| fault_cases::run(&case)).is_err() {
            failures.push(case.name);
        }
    }
    assert!(failures.is_empty(), "fault contracts: {failures:?}");
}

#[test]
fn observer_detects_file_leaks_for_the_platform_open_api() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let original = fault_cases::instrument(&support::generate(
        "output(write(\"written.txt\", \"hello\"))",
    ));
    let close = "int close_status = fclose(f);";
    assert!(original.contains(close));
    let leaked = original.replace(close, "int close_status = 0;");
    for flags in [vec![], vec!["-O2"]] {
        for (c, leak) in [(&original, false), (&leaked, true)] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, c, &workspace.0, &flags).unwrap();
            let output = support::execute(&exe, &workspace.0, &[], "");
            if leak {
                assert_eq!(output.status.code(), Some(3), "{output:?}");
                assert!(
                    String::from_utf8_lossy(&output.stderr).contains("files=1"),
                    "{output:?}"
                );
            } else {
                support::assert_lines(&output, &["0"]);
            }
        }
    }
}
