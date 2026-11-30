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
