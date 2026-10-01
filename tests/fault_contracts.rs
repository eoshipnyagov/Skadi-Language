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
