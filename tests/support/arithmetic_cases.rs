#![allow(dead_code)]

use crate::support;

pub struct Probe {
    pub name: String,
    pub operation: usize,
    pub left: i128,
    pub right: i128,
    pub expected: Option<i128>,
}

pub struct Group {
    pub ty: &'static str,
    pub probes: Vec<Probe>,
}

pub fn groups() -> Vec<Group> {
    let mut groups = Vec::new();
    for (ty, bits, signed) in [
        ("i8", 8, true),
        ("i16", 16, true),
        ("i32", 32, true),
        ("i64", 64, true),
        ("u8", 8, false),
        ("u16", 16, false),
        ("u32", 32, false),
        ("u64", 64, false),
    ] {
        let (low, high) = if signed {
            (-(1_i128 << (bits - 1)), (1_i128 << (bits - 1)) - 1)
        } else {
            (0, (1_i128 << bits) - 1)
        };
        let edges = if signed {
            vec![low, low + 1, -1, 0, 1, high - 1, high]
        } else {
            vec![0, 1, 2, high - 1, high]
        };
        let mut probes = Vec::new();
        for &left in &edges {
            for &right in &edges {
                for (operation, op) in ["+", "-", "*", "div", "mod"].into_iter().enumerate() {
                    let wide = match op {
                        "+" => left.checked_add(right),
                        "-" => left.checked_sub(right),
                        "*" => left.checked_mul(right),
                        "div" => left.checked_div(right),
                        "mod" => left.checked_rem(right),
                        _ => unreachable!(),
                    };
                    let expected = wide.filter(|value| *value >= low && *value <= high);
                    probes.push(Probe {
                        name: format!("{ty}:{left} {op} {right}"),
                        operation,
                        left,
                        right,
                        expected,
                    });
                }
            }
            for exponent in if signed {
                &[-1, 0, 1, 2, 3][..]
            } else {
                &[0, 1, 2, 3][..]
            } {
                let expected = u32::try_from(*exponent)
                    .ok()
                    .and_then(|n| left.checked_pow(n))
                    .filter(|value| *value >= low && *value <= high);
                probes.push(Probe {
                    name: format!("{ty}:{left} ^ {exponent}"),
                    operation: 5,
                    left,
                    right: *exponent,
                    expected,
                });
            }
            if signed {
                probes.push(Probe {
                    name: format!("{ty}:negate {left}"),
                    operation: 6,
                    left,
                    right: 0,
                    expected: left.checked_neg().filter(|value| *value <= high),
                });
            }
        }
        groups.push(Group { ty, probes });
    }
    groups
}

pub fn source(group: &Group) -> String {
    let ty = group.ty;
    let mut source = format!(
        "external fn audit_case() returns i32\nexternal fn audit_a() returns {ty}\nexternal fn audit_b() returns {ty}\nexternal fn audit_expected() returns {ty}\nnew Text List arguments = args()\nnew i32 selected = audit_case()\nnew {ty} a = audit_a()\nnew {ty} b = audit_b()\nnew {ty} answer = audit_expected()\n"
    );
    let mut operations = vec!["a + b", "a - b", "a * b", "a div b", "a mod b", "a ^ b"];
    if ty.starts_with('i') {
        operations.push("-a");
    }
    for index in 0..operations.len() {
        source.push_str(&format!("constant i32 case_{index} = {index}\n"));
    }
    source.push_str("when selected {\n");
    for (index, expression) in operations.iter().enumerate() {
        source.push_str(&format!(
            "is case_{index} {{ output(({expression}) == answer) }}\n"
        ));
    }
    source.push_str("else { return 2 }\n}\n");
    source
}

pub fn run(group: &Group) {
    let Some(cc) = support::compiler() else {
        return;
    };
    let source = source(group);
    let formatted = v01::formatter::format_source(&source).unwrap();
    assert_eq!(
        v01::formatter::format_source(&formatted).unwrap(),
        formatted
    );
    let mut failures = Vec::new();
    for (source, flags) in [(&source, vec![]), (&formatted, vec!["-O2"])] {
        let c = support::generate(source);
        let main = "int main(int argc, char **argv) {";
        assert_eq!(c.matches(main).count(), 1);
        let c = c.replace(
            main,
            &format!("static char **audit_argv;\n{main}\naudit_argv = argv;"),
        );
        let ty = group.ty;
        let c_type = format!(
            "{}int{}_t",
            if ty.starts_with('u') { "u" } else { "" },
            &ty[1..]
        );
        let parse = if ty.starts_with('u') {
            "strtoull"
        } else {
            "strtoll"
        };
        let c = format!(
            "{c}\nint32_t audit_case(void) {{ return atoi(audit_argv[1]); }}\n{c_type} audit_a(void) {{ return ({c_type}){parse}(audit_argv[2], NULL, 10); }}\n{c_type} audit_b(void) {{ return ({c_type}){parse}(audit_argv[3], NULL, 10); }}\n{c_type} audit_expected(void) {{ return ({c_type}){parse}(audit_argv[4], NULL, 10); }}\n"
        );
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
        for probe in &group.probes {
            let selector = probe.operation.to_string();
            let left = probe.left.to_string();
            let right = probe.right.to_string();
            let expected = probe.expected.unwrap_or(0).to_string();
            let result = support::execute(
                &exe,
                &workspace.0,
                &[&selector, &left, &right, &expected],
                "",
            );
            let stdout = String::from_utf8_lossy(&result.stdout).replace("\r\n", "\n");
            let stderr = String::from_utf8_lossy(&result.stderr);
            let correct = if probe.expected.is_some() {
                result.status.success() && stdout == "true\n"
            } else {
                result.status.code() == Some(1) && stderr.contains("SC-RT-350")
            };
            if !correct {
                failures.push(format!(
                    "{} flags={flags:?}: status={} stdout={stdout:?} stderr={stderr:?}",
                    probe.name, result.status
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "arithmetic failures:\n{}",
        failures.join("\n")
    );
}
