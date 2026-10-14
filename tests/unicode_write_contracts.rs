mod support;

fn generate(source: &str) -> String {
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap();
    v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
        .unwrap()
        .c_code
}

fn run_c(c: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(
            &cc,
            &support::check_heap_allocations_at_exit(c),
            &workspace.0,
            &[opt],
        )
        .unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
    }
}

fn run(source: &str, expected: &[&str]) {
    for source in [
        source.to_string(),
        v01::formatter::format_source(source).unwrap(),
    ] {
        run_c(&generate(&source), expected);
    }
}

#[test]
fn checked_statement_parser_formatter_and_codegen_keep_recovery_visible() {
    let source = "write(\"saved.txt\", \"payload\") on error { pass }";
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap();
    assert!(
        matches!(&program.statements[0], v01::ast_nodes::Statement::DangerCallOnError { call_name, .. } if call_name == "write")
    );
    let c = generate(source);
    assert!(c.contains("if (!(sk_unicode_write_path("));
    assert!(!c.contains("? 0 : 1"));
    run(source, &[]);
}

#[test]
fn checked_write_arguments_evaluate_once_and_keep_original_path_alive() {
    run(
        r#"
fn payload(edit Text path, edit Int count) returns Text {
    path = "wrong.txt"
    count++
    return "payload"
}
new Text path = concat("original", ".txt")
new Int count = 0
write(path, payload(edit path, edit count)) on error { return 1 }
new Text copied = read("original.txt") on error { return 2 }
output(copied, "|", path, "|", count)
"#,
        &["payload|wrong.txt|1"],
    );
}

#[test]
fn nested_handlers_can_propagate_user_errors_and_continue_after_write_failure() {
    run(
        r#"
label ErrorCode { Ok = 0 SaveFailed = 7 }
danger fn save() {
    write("missing-parent/data", "payload") on error { return error SaveFailed }
    return
}
save() on error { output("save failed") }
write("missing-parent/data", "payload") on error { pass }
write("saved.txt", "ok") on error { return 1 }
output("continued")
"#,
        &["save failed", "continued"],
    );
}

fn observe_files(c: &str, fail_close: bool) -> String {
    let call = "fclose(file)";
    assert!(c.contains(call));
    let c = c.replace(call, "sk_test_close(file)");
    let open = "if (!file) sk_unicode_text_error(error,SK_UNICODE_TEXT_IO_ERROR,0);";
    assert!(c.contains(open));
    let c = c.replace(open, &format!("if (file) ++sk_test_files;\n{open}"));
    let prefix = "static FILE *sk_unicode_open_path_mode(";
    assert!(c.contains(prefix));
    let c = c.replace(
        prefix,
        &format!(
            r#"
static size_t sk_test_files;
static unsigned sk_test_closes;
static int sk_test_close(FILE *file) {{
    --sk_test_files;
    int status = fclose(file);
    return sk_test_closes++ == 0 && {} ? EOF : status;
}}
{prefix}"#,
            if fail_close { "true" } else { "false" }
        ),
    );
    // Assert before normal scope cleanup: the handler must see an already closed file.
    let output = "static bool sk_unicode_write(FILE *file, SkUnicodeTextArgument text, SkUnicodeTextError *error) {";
    assert!(c.contains(output));
    c.replace(
        output,
        &format!("{output}\nif (file == stdout && sk_test_files) abort();"),
    )
    // The counter is referenced by the earlier Text helper too.
    .replace("static size_t sk_test_files;", "")
    .replacen(
        "#include <stdio.h>",
        "#include <stdio.h>\nstatic size_t sk_test_files;",
        1,
    )
}

#[test]
fn close_failure_reaches_handler_after_the_descriptor_is_closed() {
    let source = "write(\"saved.txt\", \"abc\") on error { output(\"close failed\") }\nnew Text value = read(\"saved.txt\") on error { return 1 }\noutput(value)";
    run_c(
        &observe_files(&generate(source), true),
        &["close failed", "abc"],
    );
}

#[test]
fn short_write_reaches_handler_without_rollback_and_closes_the_file() {
    let source = "write(\"saved.txt\", \"abc\") on error { output(\"short write\") }\nnew Text value = read(\"saved.txt\") on error { return 1 }\noutput(value)";
    let c = observe_files(&generate(source), false);
    let write = "fwrite(text.view.data, 1, text.view.info.bytes, file)";
    assert!(c.contains(write));
    let c = c.replace(write, "fwrite(text.view.data, 1, file != stdout && text.view.info.bytes ? text.view.info.bytes - 1 : text.view.info.bytes, file)");
    run_c(&c, &["short write", "ab"]);
}

#[test]
fn allocation_failure_in_write_payload_is_recovered_without_touching_the_file() {
    run(
        r#"
write("saved.txt", "old") on error { return 1 }
Memory arena = memory(64b)
place in arena {
    write("saved.txt", concat("payload", " too large for the region")) on error { output("no memory") }
}
new Text value = read("saved.txt") on error { return 2 }
output(value)
"#,
        &["no memory", "old"],
    );
}
