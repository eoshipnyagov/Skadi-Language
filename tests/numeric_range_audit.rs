mod support;

#[test]
#[ignore = "KR-049: finite vector normalization loses direction at large/tiny scales"]
fn finite_nonzero_vector_normalization_preserves_direction_across_scales() {
    let cc = support::compiler().expect("native compiler required");
    let source = include_str!("../docs/repros/vector-norm-range.skd");
    for flags in [vec![], vec!["-O2"]] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &support::generate(source), &workspace.0, &flags).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["true"; 6]);
    }
}
