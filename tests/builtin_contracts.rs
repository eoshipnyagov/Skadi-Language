#[path = "support/builtin_cases.rs"]
mod builtin_cases;
mod support;

// Read the actual registry without widening the compiler's public API for tests.
#[allow(dead_code)]
mod registry {
    include!("../src/builtins.rs");
    pub fn specs() -> &'static [BuiltinSpec] {
        BUILTIN_SPECS
    }
}

use builtin_cases::cases;

fn unicode_only(name: &str) -> bool {
    matches!(
        name,
        "replace"
            | "to_text"
            | "text_bytes"
            | "text_from_utf8"
            | "split"
            | "join"
            | "symbol_text"
            | "symbol_code"
            | "symbol_from_text"
            | "symbol_from_code"
            | "rotate"
            | "angle_delta"
            | "lerp_angle"
            | "as_degrees"
            | "duration_from_seconds"
    )
}

fn contract_codegen(name: &str, source: &str) -> Result<String, String> {
    if unicode_only(name) {
        // New checked Text operations belong to the Unicode backend, not the frozen reference ABI.
        let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap())?;
        v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
            .map(|output| output.c_code)
    } else {
        support::frontend(source).map(|program| v01::codegen::transpile_program_to_c(&program))
    }
}

#[test]
fn known_defect_inventory_matches_documented_audit_ids() {
    let source = concat!(
        include_str!("known_regressions.rs"),
        "\n",
        include_str!("../tools/skadi-cli/tests/behavior_audit.rs"),
        "\n",
        include_str!("configured_numeric_audit.rs"),
        "\n",
        include_str!("scalar_composition_audit.rs")
    );
    let tests: BTreeSet<_> = source
        .split("#[ignore = \"")
        .skip(1)
        .map(|reason| reason.split(':').next().unwrap())
        .collect();
    let audit = include_str!("../docs/behavior-audit.md");
    let documented: BTreeSet<_> = audit
        .lines()
        .filter(|line| line.starts_with("| KR-"))
        .map(|line| line.split('|').nth(1).unwrap().trim())
        .collect();
    assert_eq!(
        tests, documented,
        "known defects need both a reproducer and an audit entry"
    );
}
use std::collections::BTreeSet;

#[test]
fn every_enabled_builtin_has_an_explicit_behavior_contract() {
    let cases = cases();
    let names: BTreeSet<_> = cases.iter().map(|case| case.name).collect();
    assert_eq!(names.len(), cases.len(), "duplicate contract entries");
    let registered: BTreeSet<_> = registry::specs()
        .iter()
        .filter(|spec| spec.enabled)
        .map(|spec| spec.name)
        .collect();
    assert_eq!(
        names, registered,
        "new/removed builtins require a contract inventory update"
    );
    for case in cases {
        assert!(
            case.expected.len() >= 2,
            "{} needs ordinary and boundary observations",
            case.name
        );
        assert!(
            case.body.contains(&format!("{}(", case.name)),
            "{} contract must exercise the builtin",
            case.name
        );
    }
}

#[test]
fn builtin_contracts_pass_parser_semantic_and_codegen() {
    let mut failures = Vec::new();
    for case in cases() {
        let source = format!(
            "fn contract() returns Int {{\n{}\nreturn 0\n}}\ncontract()\n",
            case.body
        );
        match contract_codegen(case.name, &source) {
            Ok(_) => {}
            Err(error) => failures.push(format!("{}: {error}", case.name)),
        }
    }
    assert!(
        failures.is_empty(),
        "contract frontend failures:\n{}",
        failures.join("\n")
    );
}

#[test]
fn builtin_contracts_reject_invalid_types_and_arity_with_codes() {
    let mut failures = Vec::new();
    for case in cases() {
        let spec = registry::specs()
            .iter()
            .find(|spec| spec.name == case.name)
            .unwrap();
        let args = if spec.arity == 0 { "1" } else { "" };
        let arity = format!(
            "fn invalid() returns Int {{\n{}({args})\nreturn 0\n}}\n",
            case.name
        );
        let sources = std::iter::once(arity).chain(
            case.invalid
                .map(|body| format!("fn invalid() returns Int {{\n{body}\nreturn 0\n}}\n")),
        );
        for source in sources {
            match contract_codegen(case.name, &source) {
                Ok(_) => failures.push(format!("{} accepted invalid source:\n{source}", case.name)),
                Err(error) if error.contains("SC-SEM-") && error.contains("Semantic error") => {}
                Err(error) => failures.push(format!(
                    "{} unstructured/wrong-stage diagnostic: {error}",
                    case.name
                )),
            }
        }
    }
    assert!(
        failures.is_empty(),
        "negative contract failures:\n{}",
        failures.join("\n")
    );
}

#[test]
fn e2e_every_builtin_has_ordinary_and_boundary_observations() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let cases = cases();
    let mut source = String::new();
    let mut expected = Vec::new();
    for (index, case) in cases.iter().enumerate() {
        if case.name == "args" || unicode_only(case.name) {
            continue;
        } // KR-002 tracks use inside a user function.
        source.push_str(&format!(
            "fn contract_{index}() returns Int {{\n{}\nreturn 0\n}}\n",
            case.body
        ));
    }
    for (index, case) in cases.iter().enumerate() {
        if unicode_only(case.name) {
            continue;
        }
        source.push_str(&format!("output(\"{}\")\n", case.name));
        if case.name == "args" {
            source.push_str(&format!("{}\n", case.body));
        } else {
            source.push_str(&format!("contract_{index}()\n"));
        }
        expected.push(case.name);
        expected.extend(&case.expected);
    }
    let c = support::generate(&source).replace(
        "int main(int argc, char **argv) {",
        "int main(int argc, char **argv) {\nsetvbuf(stdout, NULL, _IONBF, 0);",
    );
    for flags in [vec![], vec!["-O2"]] {
        let workspace = support::Workspace::new();
        std::fs::create_dir(workspace.0.join("fixture")).unwrap();
        std::fs::write(workspace.0.join("fixture/data.txt"), "fixture").unwrap();
        let exe =
            support::build(&cc, &c, &workspace.0, &flags).unwrap_or_else(|error| panic!("{error}"));
        let run = support::execute(&exe, &workspace.0, &["alpha", ""], "hello\n\n");
        support::assert_lines(&run, &expected);
    }
    for case in cases.iter().filter(|case| unicode_only(case.name)) {
        let source = format!(
            "fn contract() returns Int {{\n{}\nreturn 0\n}}\ncontract()\n",
            case.body
        );
        let c = contract_codegen(case.name, &source).unwrap();
        for opt in ["-O0", "-O2"] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
            support::assert_lines(
                &support::execute(&exe, &workspace.0, &[], ""),
                &case.expected,
            );
        }
    }
}
