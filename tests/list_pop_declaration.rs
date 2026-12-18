mod support;

use v01::codegen::{
    ensure_codegen_supported, transpile_program_to_c, transpile_unicode_program_to_c_with_options,
};

fn codegen(source: &str) -> [(&'static str, String); 2] {
    let program = support::frontend(source).unwrap_or_else(|error| panic!("{error}\n{source}"));
    ensure_codegen_supported(&program).unwrap_or_else(|error| panic!("{error}\n{source}"));
    let legacy = transpile_program_to_c(&program);
    let unicode = transpile_unicode_program_to_c_with_options(&program, Default::default())
        .unwrap_or_else(|error| panic!("{error}\n{source}"))
        .c_code;
    [("legacy", legacy), ("unicode", unicode)]
}

fn run_backends(backends: &[(&str, String)], expected: &[&str], expected_status: i32) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for (backend, c) in backends {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, c, &workspace.0, &[])
            .unwrap_or_else(|error| panic!("{backend}: {error}"));
        let output = support::execute(&exe, &workspace.0, &[], "");
        let stdout = String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n");
        assert_eq!(
            stdout.lines().collect::<Vec<_>>(),
            expected,
            "{backend}: stdout mismatch\nstderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            output.status.code(),
            Some(expected_status),
            "{backend}: unexpected exit status\nstderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

fn run(source: &str, expected: &[&str], expected_status: i32) {
    run_backends(&codegen(source), expected, expected_status);
}

fn run_unicode(source: &str, expected: &[&str], expected_status: i32) {
    let program = support::frontend(source).unwrap_or_else(|error| panic!("{error}\n{source}"));
    let c = transpile_unicode_program_to_c_with_options(&program, Default::default())
        .unwrap_or_else(|error| panic!("{error}\n{source}"))
        .c_code;
    run_backends(&[("unicode", c)], expected, expected_status);
}

#[test]
fn declaration_form_pop_returns_element_and_leaves_remaining_list() {
    run(
        r#"struct Trail {
    Int left
    Int right
}

fn main() returns Int {
    new Trail List trails = [{left = 1, right = 2}, {left = 3, right = 4}]
    new Trail removed = trails.pop() on error {
        return 75
    }
    output(removed.left, " ", removed.right, " ", len(trails))
    new Trail List empty = []
    new Trail missing = empty.pop() on error {
        output("handler")
        return 76
    }
    output(missing.left)
    return 0
}
"#,
        &["3 4 1", "handler"],
        76,
    );
}

#[test]
fn declaration_form_pop_supports_owned_text_and_record_elements() {
    run(
        r#"struct Box {
    Text name
}

fn main() returns Int {
    new Text List names = ["alpha", "beta"]
    new Text last_name = names.pop() on error {
        return 75
    }
    output(last_name, " ", len(names))

    new Box List boxes = [{name = "gamma"}, {name = "delta"}]
    new Box last_box = boxes.pop() on error {
        return 76
    }
    output(last_box.name, " ", len(boxes))
    return 0
}
"#,
        &["beta 1", "delta 1"],
        0,
    );
}

#[test]
fn declaration_form_pop_requires_a_terminating_handler_and_mutable_list() {
    let error = support::frontend(
        r#"fn main() returns Int {
    new Int List values = [1]
    new Int value = values.pop() on error {
        pass
    }
    return value
}
"#,
    )
    .unwrap_err();
    assert!(error.contains("SC-SEM-040"), "{error}");
    assert!(
        error.contains("requires its 'on error' handler to terminate"),
        "{error}"
    );

    let error = support::frontend(
        r#"fn view_pop(view Int List values) returns Int {
    new Int value = values.pop() on error {
        return 0
    }
    return value
}
"#,
    )
    .unwrap_err();
    assert!(error.contains("cannot be modified"), "{error}");

    let error = support::frontend(
        r#"fn main() returns Int {
    new Int List values = [1]
    new Text value = values.pop() on error {
        return 0
    }
    return 0
}
"#,
    )
    .unwrap_err();
    assert!(error.contains("SC-SEM-020"), "{error}");
    assert!(error.contains("cannot assign"), "{error}");

    let error = support::frontend(
        r#"fn main() returns Int {
    new Int List values = [1]
    new Float value = values.pop() on error {
        return 0
    }
    return 0
}
"#,
    )
    .unwrap_err();
    assert!(error.contains("SC-SEM-020"), "{error}");
    assert!(error.contains("use the list element type"), "{error}");

    let error = support::frontend(
        r#"fn main() returns Int {
    new Int List values = [1]
    new Float value = 0.0
    value = values.pop() on error {
        return 0
    }
    return 0
}
"#,
    )
    .unwrap_err();
    assert!(error.contains("SC-SEM-020"), "{error}");
    assert!(error.contains("use the list element type"), "{error}");
}

#[test]
fn declaration_form_pop_allows_loop_control_handlers() {
    run(
        r#"fn main() returns Int {
    new Int List values = [1]
    new Int count = 0
    while count < 2 {
        new Int value = values.pop() on error {
            break
        }
        output("popped ", value)
        count = count + 1
    }
    output("done")
    return 0
}
"#,
        &["popped 1", "done"],
        0,
    );
}

#[test]
fn declaration_form_pop_supports_qualified_list_places() {
    run_unicode(
        r#"struct Bag {
    u8 List values
}

fn main() returns Int {
    new Bag bag = {values = [7]}
    new u8 last = bag.values.pop() on error {
        return 75
    }
    output(last, " ", len(bag.values))
    return 0
}
"#,
        &["7 0"],
        0,
    );
}

#[test]
fn declaration_form_pop_does_not_expose_binding_to_handler() {
    let error = support::frontend(
        r#"fn main() returns Int {
    new Int List values = [1]
    new Int value = values.pop() on error {
        output(value)
        return 0
    }
    return value
}
"#,
    )
    .unwrap_err();
    assert!(error.contains("SC-SEM-012"), "{error}");
    assert!(error.contains("use-before-definition"), "{error}");
}
