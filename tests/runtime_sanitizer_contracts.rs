mod support;

#[test]
fn e2e_sanitized_text_list_scope_and_swap_contract() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let flags = [
        "-fsanitize=address,undefined",
        "-fno-omit-frame-pointer",
        "-g",
    ];
    let probe = support::Workspace::new();
    if let Err(error) = support::build(&cc, "int main(void) { return 0; }", &probe.0, &flags) {
        assert!(
            std::env::var("SKADI_REQUIRE_ASAN").as_deref() != Ok("1"),
            "required ASan/UBSan compiler probe failed: {error}"
        );
        eprintln!("ASan/UBSan contract NOT EXECUTED: compiler does not support flags: {error}");
        return;
    }
    let source = r#"
new Text List words = []
new Int count = 0
while count < 4 {
    new Text word = input("")
    words.push(word)
    count = count + 1
}
new Text saved = words[0]
words[0] = words[2]
words[2] = saved
iterate words as word { output(word) }
"#;
    let workspace = support::Workspace::new();
    let exe = support::build(&cc, &support::generate(source), &workspace.0, &flags)
        .unwrap_or_else(|error| panic!("{error}"));
    support::assert_lines(
        &support::execute(&exe, &workspace.0, &[], "cat\ndog\na\nox\n"),
        &["a", "dog", "cat", "ox"],
    );
}
