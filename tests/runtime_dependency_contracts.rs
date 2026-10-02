mod support;

fn native(definitions: &str, body: &str, args: &[&str], expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    // Placement owns test temporaries; heap temporary/List leaks are separate KR-018/019.
    let source =
        format!("{definitions}\nMemory scratch = memory(16kb)\nplace in scratch {{\n{body}\n}}\n");
    for formatted in [false, true] {
        let source = if formatted {
            v01::formatter::format_source(&source).unwrap()
        } else {
            source.clone()
        };
        let c = support::generate(&source);
        for flags in [
            vec!["-Werror=implicit-function-declaration"],
            vec!["-O2", "-Werror=implicit-function-declaration"],
        ] {
            let workspace = support::Workspace::new();
            std::fs::create_dir(workspace.0.join("fixture")).unwrap();
            std::fs::write(workspace.0.join("fixture/data.txt"), "data").unwrap();
            let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
            support::assert_lines(&support::execute(&exe, &workspace.0, args, ""), expected);
        }
    }
}

#[test]
fn nested_fs_calls_include_dependencies_in_main_functions_and_methods() {
    let definitions = "fn directory() returns Bool { return fs.is_dir(\"fixture\") }\nstruct Probe { Int marker\nfn directory() returns Bool { return fs.is_dir(\"fixture\") } }\n";
    native(
        definitions,
        "output(fs.is_dir(\"fixture\"))\noutput(fs.join(\"\", \"file\"))\noutput(len(fs.list(\"fixture\")))\noutput(directory())\nnew Probe probe = {marker = 1}\noutput(probe.directory())\noutput(contains(concat(fs.join(\"\", \"folder\"), \"/file\"), \"folder\"))\n",
        &[],
        &["true", "file", "1", "true", "true", "true"],
    );
    for (source, helper) in [
        ("output(fs.is_dir(\"fixture\"))", "static bool sk_fs_is_dir"),
        ("output(fs.join(\"\", \"file\"))", "static char* sk_fs_join"),
    ] {
        assert!(support::generate(source).contains(helper));
    }
    let method_only = "struct Probe { Int marker\nfn directory() returns Bool { return fs.is_dir(\"fixture\") } }";
    assert!(support::generate(method_only).contains("static bool sk_fs_is_dir"));
    native(
        "label ErrorCode { Ok = 0\nFault = 1 }\ndanger fn fail() returns Int { return error Fault }",
        "new Int result = 0\nresult = fail() on error { output(fs.join(\"\", \"file\"))\noutput(find(\"abc\", \"b\"))\nnew Text List names = args()\noutput(len(names)) }",
        &["x"],
        &["file", "1", "1"],
    );
}

#[test]
fn isolated_text_calls_include_helpers_without_text_declarations() {
    for (expression, helper, expected) in [
        ("find(\"abc\", \"b\")", "static int64_t sk_text_find", "1"),
        ("slice(\"abc\", 1, 2)", "static char* sk_text_slice", "b"),
        ("concat(\"a\", \"b\")", "static char* sk_text_concat", "ab"),
        (
            "contains(\"abc\", \"b\")",
            "static char sk_text_char_at",
            "true",
        ),
    ] {
        let c = support::generate(&format!("output({expression})\n"));
        assert!(c.contains(helper));
        native("", &format!("output({expression})"), &[], &[expected]);
    }
    native(
        "fn search() returns Int { return find(\"abc\", \"b\") }",
        "output(search())\nwhen find(\"abc\", \"b\") { is 1 { output(concat(\"a\", \"b\")) } else { return 1 } }",
        &[],
        &["1", "ab"],
    );
}

#[test]
fn args_are_process_wide_in_functions_methods_and_workers() {
    let definitions = r#"
fn show_args() returns Int {
    new Text List values = args()
    output(len(values))
    if len(values) > 0 {
        output(values[0])
        output(values[1])
        output(values[2])
    }
    return len(values)
}
struct Probe {
    Int marker
    fn count() returns Int {
        new Text List values = args()
        return len(values)
    }
}
fn worker() returns Int {
    Memory arena = memory(8kb)
    place in arena {
        new Text List values = args()
        return len(values)
    }
    return 0
}
"#;
    let body = "output(show_args())\nnew Probe probe = {marker = 1}\noutput(probe.count())\nTask(Int) task = run worker()\noutput(wait task)\n";
    native(
        definitions,
        body,
        &["first value", "", "last"],
        &["3", "first value", "", "last", "3", "3", "3"],
    );
    native(definitions, body, &[], &["0", "0", "0", "0"]);
    let program = support::frontend(definitions).unwrap();
    let error = v01::codegen::ensure_codegen_supported_with_options(
        &program,
        v01::codegen::CodegenOptions {
            target: v01::codegen::CTarget::EspIdf,
            ..Default::default()
        },
    )
    .unwrap_err();
    assert!(error.contains("SC-CG-303"));
}
