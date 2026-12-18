mod support;

fn parse(source: &str) -> v01::ast_nodes::Program {
    v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap()
}
fn generate(source: &str) -> String {
    v01::codegen::transpile_unicode_carrier_slice(&parse(source), Default::default())
        .unwrap_or_else(|error| panic!("{error}\n{source}"))
}
fn checked(c: &str) -> String {
    let c = support::check_heap_allocations_at_exit(c).replace("if (sk_test_allocations)","if (sk_test_allocations || sk_temp_current || sk_text_readers || sk_mem_current() || __sku_failure_pending())");
    format!(
        "static int __sku_failure_pending(void);\n{c}\nstatic int __sku_failure_pending(void) {{ return sk_unicode_failure.kind != SK_UNICODE_FAILURE_NONE; }}\n"
    )
}
fn run(source: &str, args: &[&str], setup: impl Fn(&std::path::Path), lines: &[&str]) {
    let c = checked(&generate(source));
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        setup(&workspace.0);
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, args, ""), lines);
    }
}

#[test]
fn args_preserve_order_empty_unicode_spaces_quotes_and_backslashes_without_executable() {
    run(
        r#"
new Text List values = args() on error { return 1 }
output(len(values))
iterate values as value { output("[", value, "]") }
"#,
        &["", "Я中🙂", "two words", "quoted\"value", "trailing\\"],
        |_| {},
        &[
            "5",
            "[]",
            "[Я中🙂]",
            "[two words]",
            "[quoted\"value]",
            "[trailing\\]",
        ],
    );
}

#[test]
fn args_empty_and_repeated_snapshots_are_independent() {
    run(
        r#"
new Text List first = args() on error { return 1 }
new Text List second = args() on error { return 1 }
first.push("extra")
output(len(first), "|", len(second))
"#,
        &[],
        |_| {},
        &["1|0"],
    );
    run(
        r#"
new Text List first = args() on error { return 1 }
new Text List second = args() on error { return 1 }
first[0] = "changed"
output(first[0], "|", second[0])
"#,
        &["original"],
        |_| {},
        &["changed|original"],
    );
}

#[test]
fn args_snapshot_copied_out_of_a_region_survives_reset() {
    run(
        r#"
fn collect(Memory arena) returns Text List {
    place in arena {
        new Text List values = args() on error { return [] }
        return values
    }
}
Memory arena = memory(8kb)
new Text List regional = collect(arena)
new Text List saved = regional
arena.reset()
output(len(saved), "|", len(saved[0]), "|", saved[0][64], "|", len(saved[1]))
"#,
        &[&format!("{}🙂", "Я".repeat(64)), ""],
        |_| {},
        &["2|65|🙂|0"],
    );
}

#[test]
fn directory_names_are_path_entries_and_joined_paths_open_the_right_files() {
    run(
        r#"
new Path directory = "данные"
new Path List names = fs.list(directory) on error { return 1 }
new Bool file_seen = false
new Bool dir_seen = false
iterate names as name {
    if name == "中.txt" {
        new Path file = fs.join(directory, name)
        new Text contents = read(file) on error { return 1 }
        output(contents)
        file_seen = true
    }
    if name == "folder" { dir_seen = fs.is_dir(fs.join(directory, name)) }
}
output(len(names), "|", file_seen, "|", dir_seen)
output(fs.is_dir(fs.join(directory, "中.txt")), "|", fs.is_dir("missing"))
"#,
        &[],
        |root| {
            std::fs::create_dir(root.join("данные")).unwrap();
            std::fs::create_dir(root.join("данные/folder")).unwrap();
            std::fs::write(root.join("данные/中.txt"), "Я🙂").unwrap();
        },
        &["Я🙂", "2|true|true", "false|false"],
    );
}

#[test]
fn directory_errors_preserve_old_list_and_empty_directory_is_successful() {
    run(
        r#"
new Path List names = ["old"]
names = fs.list("missing") on error { output("missing") }
names = fs.list("not_a_directory") on error { output("not directory") }
names = fs.list("empty\0ignored") on error { output("nul path") }
output(names[0])
names = fs.list("empty") on error { return 1 }
output(len(names))
"#,
        &[],
        |root| {
            std::fs::write(root.join("not_a_directory"), b"file").unwrap();
            std::fs::create_dir(root.join("empty")).unwrap();
        },
        &["missing", "not directory", "nul path", "old", "0"],
    );
}

#[test]
fn path_list_copies_parameters_results_index_assignment_and_pop_keep_value_semantics() {
    run(
        r#"
fn keep(Path List snapshot, edit Path List original) returns Path List {
    original[0] = "changed"
    snapshot.push("extra")
    return snapshot
}
new Path List original = ["cat", "dog"]
new Path List saved = keep(original, edit original)
new Path first = saved[0]
saved[0] = saved[1]
saved.push(saved[0])
new Path removed = ""
removed = saved.pop() on error { return 1 }
output(original[0], "|", first, "|", saved[0], "|", removed, "|", len(saved))
saved = saved
iterate saved as name { name = "rebound"
    continue }
output(saved[0])
"#,
        &[],
        |_| {},
        &["changed|cat|dog|dog|3", "dog"],
    );
}

#[test]
fn path_list_index_argument_survives_later_whole_list_replacement() {
    run(
        r#"
fn change(edit Path List names) returns Path {
    names = ["replacement"]
    return "tail"
}
fn join_path(Path first, Path second) returns Path { return fs.join(first, second) }
new Path List names = ["old"]
output(join_path(names[0], change(edit names)), "|", names[0])
"#,
        &[],
        |_| {},
        &["old/tail|replacement"],
    );
}

#[test]
fn path_list_fields_and_cross_region_copies_survive_source_clear() {
    run(
        r#"
struct Row { Path List names Path file }
fn make(Memory arena) returns Path List {
    place in arena { return ["first", "second"] }
}
Memory arena = memory(8kb)
new Path List original = make(arena)
new Path List saved = original
new Row row = {names = saved, file = "file"}
new Row copied = row
arena.reset()
row.names = ["changed"]
output(copied.names[0], "|", copied.names[1], "|", saved[0])
"#,
        &[],
        |_| {},
        &["first|second|first"],
    );
}

#[test]
fn join_is_lexical_and_returns_path_without_filesystem_lookup() {
    run(
        r#"
new Path joined = fs.join("missing", "file")
output(joined, "|", fs.join("", "file"), "|", fs.join("root/", "file"))
output(fs.join("root", ""), "|", fs.join("root", "/absolute"))
"#,
        &[],
        |_| {},
        &["missing/file|file|root/file", "root/|root//absolute"],
    );
}

#[test]
fn staged_filesystem_types_are_strict_but_default_semantics_remain_legacy() {
    for source in [
        "new Text List names = fs.list(\".\") on error { return 1 }",
        "new Path List names = args() on error { return 1 }",
        "new Text path = fs.join(\"root\",\"file\")",
        "new Path List names = fs.list(3) on error { return 1 }",
        "new Path List names = fs.list(\".\")",
    ] {
        let error =
            v01::codegen::transpile_unicode_carrier_slice(&parse(source), Default::default())
                .unwrap_err();
        assert!(
            error.contains("Semantic error") && error.contains("SC-SEM-"),
            "{error}"
        );
    }
    support::frontend(
        "new Text List names = fs.list(\".\")\nnew Text path = fs.join(\"root\",\"file\")",
    )
    .unwrap();
}

#[cfg(unix)]
#[test]
#[cfg_attr(
    target_os = "macos",
    ignore = "macOS APFS rejects invalid UTF-8 path bytes used by this POSIX test"
)]
fn posix_non_utf8_directory_names_remain_usable_paths_not_invalid_text() {
    use std::os::unix::ffi::OsStringExt;
    run(
        r#"
new Path directory = "raw"
new Path List names = fs.list(directory) on error { return 1 }
new Path full = fs.join(directory, names[0])
new Text data = read(full) on error { return 1 }
output(len(names), "|", data)
"#,
        &[],
        |root| {
            std::fs::create_dir(root.join("raw")).unwrap();
            let name = std::ffi::OsString::from_vec(vec![0x80, b'_', b'x']);
            std::fs::write(root.join("raw").join(name), "valid Я").unwrap();
        },
        &["1|valid Я"],
    );
}

#[test]
fn malformed_argument_rejects_the_whole_snapshot_without_partial_commit() {
    let source = r#"
new Text List values = ["old"]
values = args() on error { output("invalid argument") }
output(values[0], "|", len(values))
"#;
    let mut c = generate(source);
    if cfg!(windows) {
        c = c.replace("if (!argv) return sk_unicode_text_error(error,SK_UNICODE_TEXT_IO_ERROR,0);",
            "if (!argv) return sk_unicode_text_error(error,SK_UNICODE_TEXT_IO_ERROR,0);\nif (argc > 2) { argv[2][0] = 0xd800; argv[2][1] = 0; }");
    } else {
        c = c.replace("sk_unicode_process_argc = argc; sk_unicode_process_argv = argv;",
            "static char invalid[] = {(char)0x80,0}; static char *injected[] = {\"program\",\"valid\",invalid}; sk_unicode_process_argc = 3; sk_unicode_process_argv = injected;");
    }
    let c = checked(&c);
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        support::assert_lines(
            &support::execute(&exe, &workspace.0, &["valid", "bad"], ""),
            &["invalid argument", "old|1"],
        );
    }
}

#[test]
#[cfg(windows)]
fn args_scratch_boundary_uses_utf8_bytes_and_preserves_region_budget() {
    let source = r#"
Memory arena = memory(512b)
place in arena {
    new Text List values = args() on error { output("exhausted")
        return 0 }
    output(len(values), "|", len(values[0]), "|", values[0][len(values[0]) - 1])
} on error { output("exhausted") }
"#;
    let exact = format!("{}🙂", "Я".repeat(126));
    let over = format!("{exact}x");
    run(source, &[&exact], |_| {}, &["1|127|🙂"]);
    run(source, &[&over], |_| {}, &["exhausted"]);
}

#[test]
fn directory_and_arguments_unwind_every_partial_allocation_failure() {
    let args_source = "new Text List values = [\"old\"]\nvalues = args() on error { output(\"caught\") }\noutput(len(values), \"|\", values[len(values) - 1])";
    let long = "Я".repeat(129);
    let long_line = format!("2|{long}");
    for (source, operation, payload, success_line) in [
        (
            "new Path List values = [\"old\"]\nvalues = fs.list(\"data\") on error { output(\"caught\") }\noutput(len(values), \"|\", values[0])",
            "sk_unicode_fs_list",
            "payload",
            None,
        ),
        (
            args_source,
            "sk_unicode_arguments",
            "payload",
            Some("2|payload"),
        ),
        (
            args_source,
            "sk_unicode_arguments",
            long.as_str(),
            Some(long_line.as_str()),
        ),
    ] {
        let mut c = generate(source).replace(
            "static void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
            "static size_t __sku_budget = SIZE_MAX, __sku_requested;\nstatic void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
        ).replace(
            "void *allocation = sk_alloc_bytes_in(region, bytes);",
            "if (!__sku_budget) { if (region) region->failed = true; return NULL; }\nif (__sku_budget != SIZE_MAX) --__sku_budget;\nvoid *allocation = sk_alloc_bytes_in(region, bytes);",
        );
        if c.contains("int main(void) {") {
            c = c.replace("int main(void) {", "int main(int argc, char **argv) {");
        }
        c = c.replace("int main(int argc, char **argv) {", "int main(int argc, char **argv) { __sku_requested = argc > 1 ? (size_t)strtoull(argv[1],NULL,10) : 0;");
        c = c.replace(
            &format!("if (!({operation}("),
            &format!("__sku_budget = __sku_requested;\nif (!({operation}("),
        );
        let c = checked(&c);
        let Some(cc) = support::compiler() else {
            return;
        };
        for opt in ["-O0", "-O2"] {
            let workspace = support::Workspace::new();
            std::fs::create_dir(workspace.0.join("data")).unwrap();
            for name in ["first", "second", "third"] {
                std::fs::write(workspace.0.join("data").join(name), b"").unwrap();
            }
            let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
            let mut success = false;
            let mut failures = 0;
            for budget in 0..64 {
                let budget = budget.to_string();
                let output = support::execute(&exe, &workspace.0, &[&budget, payload], "");
                let stdout = String::from_utf8_lossy(&output.stdout);
                if stdout.lines().next().is_some_and(|line| {
                    line.starts_with(if success_line.is_some() { "2|" } else { "3|" })
                }) {
                    assert!(
                        output.status.success(),
                        "{}",
                        String::from_utf8_lossy(&output.stderr)
                    );
                    if let Some(expected) = success_line {
                        support::assert_lines(&output, &[expected]);
                    }
                    success = true;
                    break;
                }
                failures += 1;
                support::assert_lines(&output, &["caught", "1|old"]);
            }
            let expected_failures = if operation == "sk_unicode_arguments" {
                3 + usize::from(cfg!(windows) && payload.len() > 256)
            } else {
                4
            };
            assert!(success, "{operation} never committed");
            assert_eq!(
                failures, expected_failures,
                "every allocation in {operation}"
            );
        }
    }
}

#[test]
fn profile_bounds_reject_long_arguments_and_too_many_directory_entries() {
    let source = r#"
new Text List values = args() on error { output("argument limit")
    return 0 }
output("unreachable")
"#;
    let options = v01::codegen::CodegenOptions {
        int_width: v01::codegen::IntWidth::I8,
        ..Default::default()
    };
    let c =
        checked(&v01::codegen::transpile_unicode_carrier_slice(&parse(source), options).unwrap());
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        let argument = "a".repeat(128);
        support::assert_lines(
            &support::execute(&exe, &workspace.0, &[&argument], ""),
            &["argument limit"],
        );
    }
    let source = r#"
new Path List values = ["old"]
values = fs.list("data") on error { output("directory limit") }
output(values[0], "|", len(values))
"#;
    let c =
        checked(&v01::codegen::transpile_unicode_carrier_slice(&parse(source), options).unwrap());
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        std::fs::create_dir(workspace.0.join("data")).unwrap();
        for i in 0..128 {
            std::fs::write(workspace.0.join("data").join(format!("{i:03}")), b"").unwrap();
        }
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        support::assert_lines(
            &support::execute(&exe, &workspace.0, &[], ""),
            &["directory limit", "old|1"],
        );
    }
}

#[test]
fn path_list_view_reads_do_not_allocate_and_iterator_survives_replacement() {
    let source = r#"
fn sum(view Path List values) returns Int {
    new Int total = 0
    iterate values as value { total = total + len(value) }
    return total
}

new Path List values = ["first", "second"]
output(sum(view values))
iterate values as value {
    values = ["replacement"]
    output(value)
    break
}
"#;
    let mut c = generate(source).replace(
        "static void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
        "static bool __sku_read_phase;\nstatic void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
    ).replace("void *allocation = sk_alloc_bytes_in(region, bytes);", "if (__sku_read_phase) abort();\nvoid *allocation = sk_alloc_bytes_in(region, bytes);");
    let start = c.find("*__sku_out) {\n").unwrap() + "*__sku_out) {\n".len();
    c.insert_str(start, "__sku_read_phase = true;\n");
    let c = c.replace(
        "*__sku_out = __sku_",
        "__sku_read_phase = false; *__sku_out = __sku_",
    );
    let c = checked(&c);
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        support::assert_lines(
            &support::execute(&exe, &workspace.0, &[], ""),
            &["11", "first"],
        );
    }
}

#[test]
fn join_oom_is_recoverable_by_placement_and_nul_is_not_a_valid_component() {
    run(
        r#"
Memory tiny = memory(1b)
new Path path = "saved"
place in tiny { path = fs.join("directory", "file") } on error { output("oom") }
output(path)
"#,
        &[],
        |_| {},
        &["oom", "saved"],
    );
    let c = checked(&generate(
        "new Path path = fs.join(\"safe\\0prefix\",\"file\")\noutput(path)",
    ))
    .replace(" || __sku_failure_pending()", "");
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        let output = support::execute(&exe, &workspace.0, &[], "");
        assert_eq!(output.status.code(), Some(1));
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(
            error.contains("SC-RT-354") && !error.contains("unreleased"),
            "{error}"
        );
        assert!(output.stdout.is_empty());
    }
}

#[cfg(unix)]
#[test]
fn posix_backslash_is_a_filename_byte_not_a_directory_separator() {
    run(
        r#"
new Path directory = "folder\\"
new Path file = fs.join(directory, "data")
new Text value = read(file) on error { return 1 }
output(value)
"#,
        &[],
        |root| {
            std::fs::create_dir(root.join("folder\\")).unwrap();
            std::fs::write(root.join("folder\\").join("data"), b"ok").unwrap();
        },
        &["ok"],
    );
}
