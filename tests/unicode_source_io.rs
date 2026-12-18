mod support;

fn parse(source: &str) -> v01::ast_nodes::Program {
    v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap()
}
fn generate(source: &str) -> String {
    v01::codegen::transpile_unicode_carrier_slice(&parse(source), Default::default())
        .unwrap_or_else(|error| panic!("{error}\n{source}"))
}
fn checked(c: &str) -> String {
    let c = support::check_heap_allocations_at_exit(c)
        .replace("if (sk_test_allocations)","if (sk_test_allocations || sk_temp_current || sk_text_readers || sk_mem_current() || __sku_failure_pending())");
    format!(
        "static int __sku_failure_pending(void);\n{c}\nstatic int __sku_failure_pending(void) {{ return sk_unicode_failure.kind != SK_UNICODE_FAILURE_NONE; }}\n"
    )
}
fn run_c(c: &str, stdin: &str, fixtures: &[(&str, &[u8])], lines: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        for (name, data) in fixtures {
            std::fs::write(workspace.0.join(name), data).unwrap();
        }
        let exe = support::build(&cc, c, &workspace.0, &[opt]).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], stdin), lines);
    }
}
fn run(source: &str, stdin: &str, fixtures: &[(&str, &[u8])], lines: &[&str]) {
    run_c(&checked(&generate(source)), stdin, fixtures, lines);
}

#[test]
fn unicode_filename_read_and_write_preserve_full_nul_payload() {
    let source = r#"
new Path file = "данные_中.txt"
new Text value = read(file) on error { return 1 }
output(len(value), "|", value)
write("copy.txt", value) on error { return 1 }
new Text copied = read("copy.txt") on error { return 1 }
output(copied == value, "|", len(copied))
"#;
    let data = "Я\0中🙂";
    let c = checked(&generate(source));
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        std::fs::write(workspace.0.join("данные_中.txt"), data).unwrap();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        support::assert_lines(
            &support::execute(&exe, &workspace.0, &[], ""),
            &["4|Я\0中🙂", "true|4"],
        );
        assert_eq!(
            std::fs::read(workspace.0.join("copy.txt")).unwrap(),
            data.as_bytes()
        );
    }
}

#[test]
fn input_handles_long_utf8_lines_without_the_legacy_size_limit() {
    let data = format!("{}🙂", "Я".repeat(5000));
    let stdin = format!("{data}\n");
    run(
        r#"
new Text value = input("") on error { return 1 }
output(len(value))
write("line.txt", value) on error { return 1 }
new Text copied = read("line.txt") on error { return 1 }
output(value == copied)
"#,
        &stdin,
        &[],
        &["5001", "true"],
    );
}

#[test]
fn input_distinguishes_empty_line_eof_and_preserves_lone_cr_nul_and_ctrl_z() {
    run(
        r#"
new Text first = input("") on error { return 1 }
new Text second = input("") on error { return 1 }
new Text third = input("") on error { return 1 }
output(len(first), "|", second, "|", len(second), "|", len(third))
third = input("") on error { output("eof") }
output(len(third))
"#,
        "\nA\0Я\u{1a}\r\ntail\r",
        &[],
        &["0|A\0Я\u{1a}|4|5", "eof", "5"],
    );
}

#[test]
fn invalid_utf8_file_is_recoverable_and_does_not_replace_target() {
    for data in [
        vec![0x80],
        vec![0xc0, 0x80],
        vec![0xed, 0xa0, 0x80],
        vec![b'a', 0xf0, 0x9f],
    ] {
        run(
            r#"
new Text saved = concat("old", " value")
saved = read("bad.bin") on error { output("invalid") }
output(saved)
"#,
            "",
            &[("bad.bin", &data)],
            &["invalid", "old value"],
        );
    }
}

#[test]
fn invalid_stdin_line_is_consumed_and_next_valid_line_can_be_read() {
    let c = generate(
        r#"
new Text saved = "old"
saved = input("") on error { output("invalid") }
output(saved)
saved = input("") on error { return 1 }
output(saved)
"#,
    )
    .replace(
        "int main(void) {",
        "int main(void) { if (!freopen(\"stdin.bin\",\"rb\",stdin)) return 9;",
    );
    run_c(
        &checked(&c),
        "",
        &[("stdin.bin", &[0x80, b'\n', 0xd0, 0xaf, b'\n'])],
        &["invalid", "old", "Я"],
    );
}

#[test]
fn missing_file_does_not_masquerade_as_an_empty_success() {
    run(
        r#"
new Text value = "old"
value = read("missing.txt") on error { output("missing") }
output(value)
new Text empty = read("empty.txt") on error { return 1 }
output(len(empty))
"#,
        "",
        &[("empty.txt", b"")],
        &["missing", "old", "0"],
    );
}

#[test]
fn nul_os_paths_are_rejected_before_reading_or_truncating_the_prefix_file() {
    let source = r#"
new Text value = "saved"
value = read("safe.txt\0ignored") on error { output("invalid path") }
write("safe.txt\0ignored", "bad") on error { output("write rejected") }
output(value)
"#;
    let c = checked(&generate(source));
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        std::fs::write(workspace.0.join("safe.txt"), b"original").unwrap();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        support::assert_lines(
            &support::execute(&exe, &workspace.0, &[], ""),
            &["invalid path", "write rejected", "saved"],
        );
        assert_eq!(
            std::fs::read(workspace.0.join("safe.txt")).unwrap(),
            b"original"
        );
    }
    let error = v01::codegen::transpile_unicode_carrier_slice(
        &parse("new Path file = \"safe.txt\\0ignored\""),
        Default::default(),
    )
    .unwrap_err();
    assert!(
        error.contains("SC-CG-301") && error.contains("embedded NUL"),
        "{error}"
    );
}

#[test]
fn path_values_arguments_returns_and_fields_are_separate_from_text() {
    run(
        r#"
struct Row { Path file Text name }
fn keep(Path before, edit Path original) returns Path {
    original = "new.txt"
    return before
}
fn size(view Path file) returns Int { return len(file) }
new Path original = "old.txt"
new Path saved = keep(original, edit original)
new Row row = {file = saved, name = "row"}
new Row copied = row
row.file = original
output(saved, "|", original, "|", copied.file, "|", size(view saved))
output(saved == "old.txt")
"#,
        "",
        &[],
        &["old.txt|new.txt|old.txt|7", "true"],
    );
}

#[cfg(unix)]
#[test]
#[cfg_attr(
    target_os = "macos",
    ignore = "macOS APFS rejects invalid UTF-8 path bytes used by this POSIX test"
)]
fn posix_path_bytes_need_not_be_utf8_but_read_contents_must_be() {
    use std::os::unix::ffi::OsStringExt;
    let source = r#"
new Path file = "\x80_path.bin"
new Text data = read(file) on error { return 1 }
output(data)
"#;
    let c = checked(&generate(source));
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let name = std::ffi::OsString::from_vec([vec![0x80], b"_path.bin".to_vec()].concat());
        std::fs::write(workspace.0.join(name), "Я中").unwrap();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["Я中"]);
    }
}

#[test]
fn development_semantic_policy_does_not_leak_into_default_or_other_threads() {
    let unhandled = parse("new Text value = input(\"\")");
    let mixed = parse("new Path path = \"file\"\nnew Text text = path");
    for source in [&unhandled, &mixed] {
        v01::semantic_analysis::semantic_analyze(source).unwrap();
        let error =
            v01::codegen::transpile_unicode_carrier_slice(source, Default::default()).unwrap_err();
        assert!(
            error.contains("Semantic error") && error.contains("SC-SEM-"),
            "{error}"
        );
        v01::semantic_analysis::semantic_analyze(source).unwrap();
    }
    let threads = (0..4)
        .map(|_| {
            std::thread::spawn(|| {
                let program = parse("new Text value = input(\"\")");
                for _ in 0..20 {
                    assert!(
                        v01::codegen::transpile_unicode_carrier_slice(&program, Default::default())
                            .is_err()
                    );
                    v01::semantic_analysis::semantic_analyze(&program).unwrap();
                }
            })
        })
        .collect::<Vec<_>>();
    for thread in threads {
        thread.join().unwrap();
    }
    for source in [
        "new Text value = input(3) on error { return 1 }",
        "new Int value = 0\nvalue = read(\"file\") on error { pass }",
        "new Path file = \"a\"\nnew Text value = input(file) on error { return 1 }",
        "new Text text = \"a\"\nnew Path path = text",
        "new Path path = \"a\"\nwrite(\"target\", path) on error { return 1 }",
    ] {
        let error =
            v01::codegen::transpile_unicode_carrier_slice(&parse(source), Default::default())
                .unwrap_err();
        assert!(
            error.contains("Semantic error") && error.contains("SC-SEM-"),
            "{error}"
        );
    }
}

#[test]
fn profile_limit_accepts_exact_crlf_line_but_rejects_extra_content() {
    let source = r#"
new Text value = input("") on error { output("too long")
    return 0 }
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
    let c = checked(&c);
    run_c(&c, &format!("{}\r\n", "a".repeat(127)), &[], &["127"]);
    run_c(&c, &format!("{}\n", "a".repeat(128)), &[], &["too long"]);
}

#[test]
fn source_encoding_failure_is_not_misclassified_as_placement_oom() {
    run(
        r#"
Memory arena = memory(16kb)
new Text saved = "old"
place in arena {
    new Text good = read("ok.bin") on error { return 1 }
    output(good)
    saved = read("bad.bin") on error { output("encoding caught") }
} on error { output("wrong allocator handler") }
output(saved)
"#,
        "",
        &[("bad.bin", &[0x80]), ("ok.bin", b"valid")],
        &["valid", "encoding caught", "old"],
    );
    let error = v01::codegen::transpile_unicode_carrier_slice(
        &parse(
            r#"
Memory arena = memory(16kb)
place in arena {
    new Text value = read("ok.bin") on error { return 1 }
    arena.reset()
    output(value)
}
"#,
        ),
        Default::default(),
    )
    .unwrap_err();
    assert!(
        error.contains("Semantic error") && error.contains("SC-SEM-"),
        "{error}"
    );
}

#[test]
fn streaming_read_validates_once_and_metadata_reads_do_not_rescan() {
    let source = r#"
new Text value = read("long.bin") on error { return 1 }
new Int sum = 0
new Int i = 0
while i < 100 { sum = sum + len(value)
    i++ }
output(sum)
"#;
    let data = format!("{}🙂{}", "a".repeat(4095), "Я".repeat(300));
    let c = generate(source).replace(
        "static bool sk_utf8_measure(const unsigned char *data, size_t length, size_t max_bytes,",
        "static size_t __sku_validations;\nstatic bool sk_utf8_measure(const unsigned char *data, size_t length, size_t max_bytes,",
    ).replace(
        "if (length > max_bytes) return sk_utf8_error(error, SK_UTF8_LENGTH_LIMIT, 0);",
        "if (++__sku_validations != 1) abort();\nif (length > max_bytes) return sk_utf8_error(error, SK_UTF8_LENGTH_LIMIT, 0);",
    );
    assert!(!c[c.find("int main(void)").unwrap()..].contains("strlen("));
    run_c(
        &checked(&c),
        "",
        &[("long.bin", data.as_bytes())],
        &["439600"],
    );
}

#[test]
fn file_and_input_allocation_failures_are_caught_without_committing_targets() {
    let long_input = "x".repeat(257);
    let long_line = format!("{long_input}\n");
    for (source, stdin, fixtures, expected, allocations) in [
        (
            "new Text value = \"old\"\nvalue = read(\"source.bin\") on error { output(\"caught\") }\noutput(value)",
            "",
            vec![("source.bin", b"payload".as_slice())],
            "payload",
            1,
        ),
        (
            "new Text value = \"old\"\nvalue = input(\"\") on error { output(\"caught\") }\noutput(value)",
            "payload\n",
            vec![],
            "payload",
            1,
        ),
        (
            "new Text value = \"old\"\nvalue = input(\"\") on error { output(\"caught\") }\noutput(value)",
            long_line.as_str(),
            vec![],
            long_input.as_str(),
            2,
        ),
    ] {
        let c = generate(source).replace(
            "static void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
            "static size_t __sku_budget;\nstatic void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
        ).replace(
            "void *allocation = sk_alloc_bytes_in(region, bytes);",
            "if (!__sku_budget) { if (region) region->failed = true; return NULL; }\n--__sku_budget;\nvoid *allocation = sk_alloc_bytes_in(region, bytes);",
        ).replace(
            "int main(void) {",
            "int main(int argc, char **argv) {\n__sku_budget = argc > 1 ? (size_t)strtoull(argv[1],NULL,10) : 0;",
        );
        let c = checked(&c);
        let Some(cc) = support::compiler() else {
            return;
        };
        for opt in ["-O0", "-O2"] {
            let workspace = support::Workspace::new();
            for (name, data) in &fixtures {
                std::fs::write(workspace.0.join(name), data).unwrap();
            }
            let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
            let mut success = false;
            let mut failures = 0;
            for budget in 0..8 {
                let budget = budget.to_string();
                let output = support::execute(&exe, &workspace.0, &[&budget], stdin);
                if String::from_utf8_lossy(&output.stdout)
                    .lines()
                    .collect::<Vec<_>>()
                    == [expected]
                {
                    support::assert_lines(&output, &[expected]);
                    success = true;
                    break;
                }
                failures += 1;
                support::assert_lines(&output, &["caught", "old"]);
            }
            assert!(
                success && failures == allocations,
                "missing source allocation coverage"
            );
        }
    }
}
