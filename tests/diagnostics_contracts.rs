mod support;

#[test]
fn binary_operator_error_points_at_the_operator() {
    let error = support::frontend(
        "fn show() {\n    output(\"a\" + \"b\")\n}\nshow()\n",
    )
    .unwrap_err();
    assert!(error.contains("[SC-SEM-020]"), "{error}");
    assert!(error.contains("line 2"), "{error}");
    assert!(error.contains("col 16"), "{error}");
}

#[test]
fn mixed_integer_operator_error_also_has_a_position() {
    let error = support::frontend(
        "fn add(i32 left, i64 right) {\n    output(left + right)\n}\nadd(1, 2)\n",
    )
    .unwrap_err();
    assert!(error.contains("[SC-SEM-020]"), "{error}");
    assert!(error.contains("line 2"), "{error}");
}

#[test]
fn reserved_words_are_rejected_where_declared() {
    let error = support::frontend("new Int pass = 0\noutput(pass)\n").unwrap_err();
    assert!(error.contains("reserved word 'pass'"), "{error}");

    let error =
        support::frontend("fn f(Int label) {\n    output(label)\n}\nf(1)\n").unwrap_err();
    assert!(error.contains("reserved word 'label'"), "{error}");
}
