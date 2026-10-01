#[path = "support/builtin_cases.rs"]
#[allow(dead_code)]
mod builtin_cases;
#[path = "support/extended_cases.rs"]
mod extended_cases;
#[path = "support/extended_runner.rs"]
#[allow(dead_code)]
mod extended_runner;
mod support;

#[test]
fn extended_catalog_exclusions_are_documented_and_have_reproducers() {
    use std::collections::BTreeSet;
    let cases = extended_runner::all_cases();
    let names: BTreeSet<_> = cases.iter().map(|case| case.name).collect();
    assert_eq!(cases.len(), names.len(), "duplicate extended case name");
    let audit = include_str!("../docs/behavior-audit.md");
    let tests = concat!(
        include_str!("known_regressions.rs"),
        include_str!("configured_numeric_audit.rs"),
        include_str!("../tools/skadi-cli/tests/behavior_audit.rs")
    );
    for id in cases.iter().filter_map(|case| case.defect).chain(
        builtin_cases::cases().into_iter().flat_map(|case| {
            [false, true]
                .into_iter()
                .filter_map(move |wrapped| extended_runner::isolation_defect(case.name, wrapped))
        }),
    ) {
        assert!(
            audit.contains(&format!("| {id} |")),
            "undocumented exclusion {id}"
        );
        assert!(
            tests.contains(&format!("#[ignore = \"{id}:")),
            "exclusion without reproducer {id}"
        );
    }
}

fn contracts(cases: Vec<extended_cases::Case>) {
    let mut failures = Vec::new();
    for case in cases.into_iter().filter(|case| case.defect.is_none()) {
        for formatted in [false, true] {
            if std::panic::catch_unwind(|| extended_runner::run_case(&case, formatted)).is_err() {
                failures.push(format!("{} formatted={formatted}", case.name));
            }
        }
    }
    assert!(failures.is_empty(), "contract failures: {failures:?}");
}

#[test]
fn e2e_extended_ownership_and_lifetime_contracts() {
    contracts(extended_cases::ownership());
}

#[test]
fn e2e_extended_numeric_boundary_contracts() {
    contracts(extended_cases::numbers());
}

#[test]
fn e2e_extended_container_and_c_abi_contracts() {
    contracts(
        extended_cases::data()
            .into_iter()
            .chain(extended_cases::abi())
            .collect(),
    );
}

#[test]
fn e2e_concurrency_stress_schedules() {
    contracts(extended_cases::concurrency());
}

#[test]
fn e2e_generated_fixed_width_bits_match_independent_oracle() {
    contracts(extended_cases::generated_bits());
}

#[test]
fn e2e_canvas_rectangle_clipping_matches_independent_pixels() {
    contracts(extended_cases::canvas_properties());
}

#[test]
fn e2e_isolated_builtin_contracts() {
    let mut failures = Vec::new();
    for case in builtin_cases::cases() {
        for wrapped in [false, true] {
            if extended_runner::isolation_defect(case.name, wrapped).is_some() {
                continue;
            }
            if std::panic::catch_unwind(|| extended_runner::isolated_builtin(&case, wrapped))
                .is_err()
            {
                failures.push(format!("{} wrapped={wrapped}", case.name));
            }
        }
    }
    assert!(failures.is_empty(), "isolated failures: {failures:?}");
}
