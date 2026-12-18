mod support;

fn parse(source: &str) -> v01::ast_nodes::Program {
    v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap()
}
fn generate(source: &str) -> String {
    v01::codegen::transpile_unicode_carrier_slice(&parse(source), Default::default())
        .unwrap_or_else(|error| panic!("{error}\n{source}"))
}
fn checked(c: &str) -> String {
    assert!(c.contains("if (!file) sk_unicode_io_error(error,open_error);"));
    // Count actual opened/closed streams, not just managed heap allocations.
    let c = c.replace(
        "static FILE *sk_unicode_open_path_mode(",
        "static int __sku_open_files;\nstatic int __sku_test_close(FILE *file) { --__sku_open_files; return fclose(file); }\n#define fclose __sku_test_close\nstatic FILE *sk_unicode_open_path_mode(",
    ).replace(
        "if (!file) sk_unicode_io_error(error,open_error);",
        "if (file) ++__sku_open_files;\nif (!file) sk_unicode_io_error(error,open_error);",
    );
    let c = support::check_heap_allocations_at_exit(&c).replace("if (sk_test_allocations)","if (sk_test_allocations || sk_temp_current || sk_text_readers || sk_mem_current() || __sku_unclean())");
    format!(
        "static int __sku_unclean(void);\n{c}\nstatic int __sku_unclean(void) {{ return __sku_open_files || sk_unicode_failure.kind != SK_UNICODE_FAILURE_NONE; }}\n"
    )
}
fn run_c(c: &str, fixtures: &[(&str, &[u8])], lines: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        for (name, bytes) in fixtures {
            std::fs::write(workspace.0.join(name), bytes).unwrap();
        }
        let exe = support::build(&cc, c, &workspace.0, &[opt]).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), lines);
    }
}
fn run(source: &str, fixtures: &[(&str, &[u8])], lines: &[&str]) {
    run_c(&checked(&generate(source)), fixtures, lines);
}

#[test]
fn four_modes_preserve_utf8_nul_cursor_and_append_contracts() {
    run(
        r#"
new File writer = fs.open("данные.bin", FileMode.Write) on error { return 1 }
writer.write("Я\0中") on error { return 2 }
writer.close() on error { return 3 }
new File append = fs.open("данные.bin", FileMode.Append) on error { return 4 }
append.write("🙂") on error { return 5 }
append.close() on error { return 6 }
new File reader = fs.open("данные.bin", FileMode.Read) on error { return 7 }
new Text first = reader.read_all() on error { return 8 }
new Text second = reader.read_all() on error { return 9 }
reader.close() on error { return 10 }
output(first == second, "|", len(first), "|", first)
new File update = fs.open("update.bin", FileMode.ReadWrite) on error { return 11 }
update.write("XY") on error { return 12 }
new Text changed = update.read_all() on error { return 13 }
output(changed)
update.write("!") on error { return 14 }
changed = update.read_all() on error { return 15 }
output(changed)
"#,
        &[("update.bin", b"abc")],
        &["true|4|Я\0中🙂", "XYc", "XYc!"],
    );
}

#[test]
fn empty_file_and_invalid_utf8_preserve_assignment_target() {
    run(
        r#"
new File empty = fs.open("empty", FileMode.Read) on error { return 1 }
new Text value = empty.read_all() on error { return 2 }
output(len(value))
new File invalid = fs.open("invalid", FileMode.Read) on error { return 3 }
value = "previous"
value = invalid.read_all() on error { output("invalid UTF-8") }
output(value)
value = invalid.read_all() on error { output("retry") }
output(value)
"#,
        &[("empty", b""), ("invalid", &[0xf0, 0x80, 0x80, 0x80])],
        &["0", "invalid UTF-8", "previous", "retry", "previous"],
    );
}

#[test]
fn wrong_modes_missing_files_and_nul_paths_are_recoverable() {
    run(
        r#"
new File missing = fs.open("missing", FileMode.Read) on error { output("missing")
    return 0 }
"#,
        &[],
        &["missing"],
    );
    run(
        r#"
new File invalid = fs.open("ok\0ignored", FileMode.Read) on error { output("NUL path")
    return 0 }
"#,
        &[("ok", b"data")],
        &["NUL path"],
    );
    run(
        r#"
new File reader = fs.open("ok", FileMode.Read) on error { return 1 }
reader.write("wrong") on error { output("read only") }
new File writer = fs.open("out", FileMode.Write) on error { return 2 }
new Text value = writer.read_all() on error { output("write only")
    return 0 }
"#,
        &[("ok", b"data")],
        &["read only", "write only"],
    );
}

#[test]
fn moves_borrows_and_results_close_exactly_once() {
    run(
        r#"
label ErrorCode { Ok = 0 Failed = 1 }
fn relay(move File file) returns File { return move file }
fn inspect(edit File file) returns Text {
    new Text data = file.read_all() on error { return "failed" }
    return data
}
danger fn make() returns File {
    new File file = fs.open("data", FileMode.Read) on error { return error ErrorCode.Failed }
    return move file
}
new File original = fs.open("data", FileMode.Read) on error { return 1 }
new File owner = move original
new File returned = relay(move owner)
output(inspect(edit returned))
new File another = make() on error { return 2 }
output(inspect(edit another))
new File relayed = relay(move returned)
new File relayed_again = relay(move another)
new File third = make() on error { return 3 }
"#,
        &[("data", "Я中".as_bytes())],
        &["Я中", "Я中"],
    );
}

#[test]
fn moved_argument_is_released_when_later_argument_fails_before_call() {
    run(
        r#"
label ErrorCode { Ok = 0 Failed = 1 }
fn failure() returns Text { return concat("cannot fit", " in one byte") }
danger fn consume(move File file, Text value) { output("must not run")
    return }
new File file = fs.open("data", FileMode.Read) on error { return 1 }
Memory arena = memory(1b)
place in arena {
    consume(move file, failure()) on error { output("caught") }
} on error { output("wrong handler") }
"#,
        &[("data", b"data")],
        &["caught"],
    );
}

#[test]
fn callee_error_return_break_and_continue_release_owned_files() {
    run(
        r#"
label ErrorCode { Ok = 0 Failed = 1 }
danger fn fail(move File file) {
    file.write("wrong mode") on error { return error ErrorCode.Failed }
    return
}
fn early() returns Int {
    new File file = fs.open("data", FileMode.Read) on error { return 1 }
    return 0
}
new File file = fs.open("data", FileMode.Read) on error { return 1 }
fail(move file) on error { output("callee failed") }
output(early())
new Int i = 0
while i < 20 {
    new File item = fs.open("data", FileMode.Read) on error { return 2 }
    i++
    if i < 20 { continue }
    break
}
output(i)
"#,
        &[("data", b"data")],
        &["callee failed", "0", "20"],
    );
}

#[test]
fn close_failure_still_detaches_handle_before_handler_exit() {
    let c = generate(r#"
new File file = fs.open("data", FileMode.Read) on error { return 1 }
file.close() on error { output("close failed") }
output("finished")
"#).replace(
        "if (fclose(handle) != 0) return sk_unicode_io_error(error,errno);",
        "if (handle) fclose(handle);\nreturn sk_unicode_text_error(error,SK_UNICODE_TEXT_IO_ERROR,0);",
    );
    assert!(c.contains("if (handle) fclose(handle);\nreturn sk_unicode_text_error(error,SK_UNICODE_TEXT_IO_ERROR,0);"));
    run_c(
        &checked(&c),
        &[("data", b"data")],
        &["close failed", "finished"],
    );
}

#[test]
fn region_reads_escape_by_copy_and_remain_valid_after_clear() {
    run(
        r#"
Memory arena = memory(32kb)
new Text saved = "old"
new File file = fs.open("data", FileMode.Read) on error { return 1 }
place in arena {
    new Text data = file.read_all() on error { return 2 }
    saved = data
} on error { return 3 }
arena.reset()
output(saved)
new Text next = file.read_all() on error { return 4 }
output(next)
"#,
        &[("data", "Я🙂".as_bytes())],
        &["Я🙂", "Я🙂"],
    );
}

#[test]
fn file_payload_validation_runs_once_per_read_not_per_metadata_access() {
    let c = generate(r#"
new File file = fs.open("data", FileMode.Read) on error { return 1 }
new Text value = file.read_all() on error { return 2 }
new Int total = 0
new Int i = 0
while i < 100 { total = total + len(value)
    i++ }
output(total)
"#).replace(
        "static bool sk_utf8_measure(const unsigned char *data, size_t length, size_t max_bytes,",
        "static size_t __sku_validations;\nstatic bool sk_utf8_measure(const unsigned char *data, size_t length, size_t max_bytes,",
    ).replace(
        "if (length > max_bytes) return sk_utf8_error(error, SK_UTF8_LENGTH_LIMIT, 0);",
        "if (++__sku_validations != 1) abort();\nif (length > max_bytes) return sk_utf8_error(error, SK_UTF8_LENGTH_LIMIT, 0);",
    );
    assert!(!c[c.find("int main(void)").unwrap()..].contains("strlen("));
    let data = format!("{}🙂{}", "a".repeat(4095), "Я".repeat(300));
    run_c(&checked(&c), &[("data", data.as_bytes())], &["439600"]);
}

#[test]
fn file_source_allocation_failures_preserve_target_and_release_handle() {
    let c = generate(r#"
new File file = fs.open("data", FileMode.Read) on error { output("open failed")
    return 0 }
new Text value = "old"
value = file.read_all() on error { output("read failed") }
output(value)
"#).replace(
        "static void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
        "static size_t __sku_budget;\nstatic void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
    ).replace(
        "void *allocation = sk_alloc_bytes_in(region, bytes);",
        "if (!__sku_budget) { if (region) region->failed = true; return NULL; }\n--__sku_budget;\nvoid *allocation = sk_alloc_bytes_in(region, bytes);",
    ).replace(
        "int main(void) {",
        "int main(int argc, char **argv) {\n__sku_budget = argc > 1 ? (size_t)strtoull(argv[1],NULL,10) : 0;",
    );
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        std::fs::write(workspace.0.join("data"), "payload").unwrap();
        let exe = support::build(&cc, &checked(&c), &workspace.0, &[opt]).unwrap();
        let mut failed = 0;
        let mut success = false;
        for budget in 0..12 {
            let budget = budget.to_string();
            let result = support::execute(&exe, &workspace.0, &[&budget], "");
            let lines = String::from_utf8_lossy(&result.stdout);
            if lines.trim() == "payload" {
                support::assert_lines(&result, &["payload"]);
                success = true;
                break;
            }
            failed += 1;
            if lines.trim() == "open failed" {
                support::assert_lines(&result, &["open failed"]);
            } else {
                support::assert_lines(&result, &["read failed", "old"]);
            }
        }
        assert!(
            success && failed == 1,
            "missing allocation-failure coverage"
        );
    }
}

#[test]
fn partial_stream_failure_does_not_commit_text_and_file_can_be_retried() {
    let c = generate(r#"
new File file = fs.open("data", FileMode.Read) on error { return 1 }
new Text value = "old"
value = file.read_all() on error { output("read failed") }
output(value)
value = file.read_all() on error { return 2 }
output(len(value))
"#).replace(
        "unsigned char chunk[4096]; bool success = false;",
        "unsigned char chunk[4096]; bool success = false;\nstatic unsigned __sku_reads;",
    ).replace(
        "if (ferror(file)) { sk_unicode_io_error(error, errno); break; }",
        "if (++__sku_reads == 2 || ferror(file)) { sk_unicode_text_error(error, SK_UNICODE_TEXT_IO_ERROR, 0); break; }",
    );
    assert!(c.contains("if (++__sku_reads == 2 || ferror(file))"));
    run_c(
        &checked(&c),
        &[("data", &vec![b'a'; 5000])],
        &["read failed", "old", "5000"],
    );
}

#[test]
fn file_read_obeys_int_profile_limit_without_partial_target_commit() {
    let source = r#"
new File file = fs.open("data", FileMode.Read) on error { return 1 }
new Text value = "old"
value = file.read_all() on error { output("too long") }
output(len(value))
"#;
    let c = v01::codegen::transpile_unicode_carrier_slice(
        &parse(source),
        v01::codegen::CodegenOptions {
            int_width: v01::codegen::IntWidth::I8,
            ..Default::default()
        },
    )
    .unwrap();
    run_c(&checked(&c), &[("data", &[b'a'; 127])], &["127"]);
    run_c(&checked(&c), &[("data", &[b'a'; 128])], &["too long", "3"]);
}

#[cfg(unix)]
#[test]
#[cfg_attr(
    target_os = "macos",
    ignore = "macOS APFS rejects invalid UTF-8 path bytes used by this POSIX test"
)]
fn file_open_preserves_posix_opaque_path_bytes() {
    use std::os::unix::ffi::OsStringExt;
    let c = checked(&generate(
        r#"
new Path name = "\x80_file"
new File file = fs.open(name, FileMode.Read) on error { return 1 }
new Text data = file.read_all() on error { return 2 }
output(data)
"#,
    ));
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let name = std::ffi::OsString::from_vec([vec![0x80], b"_file".to_vec()].concat());
        std::fs::write(workspace.0.join(name), "Я🙂").unwrap();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["Я🙂"]);
    }
}

#[test]
fn file_semantic_lifecycle_and_text_payload_contract_remain_explicit() {
    for source in [
        "new File file = fs.open(\"data\", FileMode.Read)",
        "fn inspect(view File file) { new Text data = file.read_all() on error { return } }",
        "fn close(edit File file) { file.close() on error { return } }",
        "new File file = fs.open(\"data\", FileMode.Read) on error { return 1 }\nnew File alias = file",
        "new File file = fs.open(\"data\", FileMode.Read) on error { return 1 }\nfile.close() on error { pass }\nnew Text data = file.read_all() on error { return 2 }",
        "new File file = fs.open(\"data\", FileMode.Read) on error { return 1 }\nnew File other = move file\nnew Text data = file.read_all() on error { return 2 }",
        "new File file = fs.open(\"data\", FileMode.Write) on error { return 1 }\nnew Path path = \"data\"\nfile.write(path) on error { return 2 }",
        "fn relay(move File file) returns File { return move file }\nnew File file = fs.open(\"data\", FileMode.Read) on error { return 1 }\nrelay(move file)",
        "new File file = fs.open(\"data\", FileMode.Read) on error { return 1 }\nnew File other = fs.open(\"data\", FileMode.Read) on error { return 2 }\nfile = move other",
    ] {
        let error =
            v01::codegen::transpile_unicode_carrier_slice(&parse(source), Default::default())
                .unwrap_err();
        assert!(
            error.contains("Semantic error") && error.contains("SC-SEM-"),
            "{error}"
        );
    }
    let legacy = parse(
        "new File file = fs.open(\"data\", FileMode.Write) on error { return 1 }\nnew Path path = \"data\"\nfile.write(path) on error { return 2 }",
    );
    v01::semantic_analysis::semantic_analyze(&legacy).unwrap();
    assert!(v01::codegen::transpile_unicode_carrier_slice(&legacy, Default::default()).is_err());
    v01::semantic_analysis::semantic_analyze(&legacy).unwrap();
}
