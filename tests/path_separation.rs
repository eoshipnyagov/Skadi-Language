mod support;

#[test]
fn path_values_retain_legacy_calls_and_independent_ownership() {
    let source = r#"
fn keep(Path value, edit Path original) returns Path {
    original = concat("new", ".txt")
    return value
}
fn first(Path List paths) returns Path { return paths[0] }
new Path original = concat("old", ".txt")
new Path saved = keep(original, edit original)
output(saved, "|", original)
new Path List paths = [saved, "other.txt"]
new Path selected = first(paths)
paths[0] = "changed.txt"
output(selected, "|", paths[0])
output(len(selected), "|", contains(selected, "old"))
"#;
    let c = support::generate(source);
    let Some(cc) = support::compiler() else {
        return;
    };
    let workspace = support::Workspace::new();
    let exe = support::build(&cc, &c, &workspace.0, &["-O2"]).unwrap();
    support::assert_lines(
        &support::execute(&exe, &workspace.0, &[], ""),
        &["old.txt|new.txt", "old.txt|changed.txt", "7|true"],
    );
}

#[test]
fn path_provenance_is_not_lost_through_a_factory() {
    let source = r#"
fn create(Memory arena) returns Path {
    place in arena {
        new Path result = concat("file", ".txt")
        return result
    }
    return "fallback"
}
Memory arena = memory(4kb)
new Path result = create(arena)
arena.reset()
output(result)
"#;
    let error = support::frontend(source).unwrap_err();
    assert!(
        error.contains("use-after-clear") && error.contains("SC-SEM-"),
        "{error}"
    );
}
