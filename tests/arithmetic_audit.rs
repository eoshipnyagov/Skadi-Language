#[path = "support/arithmetic_cases.rs"]
mod arithmetic_cases;
mod support;

#[test]
fn arithmetic_boundary_matrix_has_unique_independent_expectations() {
    let mut names = std::collections::BTreeSet::new();
    let mut good = 0;
    let mut bad = 0;
    for group in arithmetic_cases::groups() {
        for probe in group.probes {
            assert!(names.insert(probe.name));
            if probe.expected.is_some() {
                good += 1;
            } else {
                bad += 1;
            }
        }
    }
    assert_eq!(names.len(), 1728);
    assert!(good > 500 && bad > 300, "good={good} bad={bad}");
}

#[test]
fn e2e_all_fixed_width_arithmetic_matches_rust_boundary_oracle() {
    let mut failures = Vec::new();
    for group in arithmetic_cases::groups() {
        if std::panic::catch_unwind(|| arithmetic_cases::run(&group)).is_err() {
            failures.push(group.ty);
        }
    }
    assert!(failures.is_empty(), "broken type groups: {failures:?}");
}
