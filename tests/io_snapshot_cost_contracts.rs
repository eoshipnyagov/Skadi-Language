#[path = "support/cost_probe.rs"]
mod cost_probe;
mod support;

fn observe(n: usize, directory: bool, flags: &[&str]) -> [i64; 10] {
    let cc = support::compiler().expect("native compiler for I/O cost contracts");
    let workspace = support::Workspace::new();
    let names: Vec<_> = (0..n).map(|index| format!("entry_{index:04}")).collect();
    if directory {
        let path = workspace.0.join("entries");
        std::fs::create_dir(&path).unwrap();
        for name in &names {
            std::fs::write(path.join(name), "").unwrap();
        }
    }
    let call = if directory {
        "fs.list(\"entries\")"
    } else {
        "args()"
    };
    let mut source = format!(
        "{}new Int List dependency = []\ncost_reset()\nnew Text List names = {call}\ncost_end()\noutput(len(names))\n",
        cost_probe::DECLARATIONS
    );
    for index in 0..10 {
        source.push_str(&format!("output(cost_read({index}))\n"));
    }
    let c = cost_probe::instrument(&support::generate(&source));
    let exe = support::build(&cc, &c, &workspace.0, flags).unwrap();
    let args: Vec<_> = if directory {
        Vec::new()
    } else {
        names.iter().map(String::as_str).collect()
    };
    let output = support::execute(&exe, &workspace.0, &args, "");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<_> = stdout.lines().collect();
    assert_eq!(lines[0], n.to_string());
    assert_eq!(lines.len(), 11);
    std::array::from_fn(|index| lines[index + 1].parse().unwrap())
}

#[test]
fn directory_names_and_args_get_one_snapshot_each() {
    for flags in [vec![], vec!["-O2"]] {
        for n in [32, 128, 512] {
            for directory in [false, true] {
                let counts = observe(n, directory, &flags);
                assert_eq!(
                    counts[0],
                    (n + 1) as i64,
                    "one payload per name plus initial array"
                );
                assert_eq!(counts[3], n as i64, "one source length per name");
                assert_eq!(
                    counts[5],
                    (11 * n) as i64,
                    "one copy including NUL per name"
                );
            }
        }
    }
}

#[test]
fn argument_snapshots_are_independent_of_argv_storage() {
    let source = r#"
external fn overwrite()
new Text List saved = args()
overwrite()
output(saved[0])
"#;
    let mut c = support::generate(source);
    c.push_str("\nvoid overwrite(void) { sk_process_argv[1][0] = 'X'; }\n");
    let Some(cc) = support::compiler() else {
        return;
    };
    for flags in [vec![], vec!["-O2"]] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
        support::assert_lines(
            &support::execute(&exe, &workspace.0, &["entry"], ""),
            &["entry"],
        );
    }
}
