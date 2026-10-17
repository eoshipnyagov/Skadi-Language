mod support;

use v01::ast_nodes::Statement;

fn parse(source: &str) -> v01::ast_nodes::Program {
    v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap()
}

fn generate(source: &str) -> String {
    let program = parse(source);
    v01::semantic_analysis::semantic_analyze(&program).unwrap();
    v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
        .unwrap()
        .c_code
}

fn run(source: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for source in [
        source.to_string(),
        v01::formatter::format_source(source).unwrap(),
    ] {
        let c = support::check_heap_allocations_at_exit(&generate(&source));
        for opt in ["-O0", "-O2"] {
            let workspace = support::Workspace::new();
            let exe = support::build(
                &cc,
                &c,
                &workspace.0,
                &[opt, "-Werror=incompatible-pointer-types"],
            )
            .unwrap();
            support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
        }
    }
}

#[test]
fn parser_and_formatter_preserve_nested_paths() {
    for source in ["matrix[offsets[0]][1] = 99", "world.matrix[0][1][2] = 99"] {
        let program = parse(source);
        let Statement::IndexAssignment {
            target,
            prefix_indices,
            ..
        } = &program.statements[0]
        else {
            panic!("indexed assignment")
        };
        assert_eq!(prefix_indices.len(), if target == "matrix" { 1 } else { 2 });
        let formatted = v01::formatter::format_source(source).unwrap();
        assert_eq!(formatted.trim(), source);
        assert!(matches!(
            parse(&formatted).statements[0],
            Statement::IndexAssignment { .. }
        ));
    }
    for source in [
        "matrix[][0] = 1",
        "matrix[0][1 = 2",
        "matrix[0][1] 2",
        "matrix[0][1] =",
        "matrix[0][1] += 1",
    ] {
        let error = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap_err();
        assert!(
            error.starts_with("Parse error") && error.contains("SC-PARSE-"),
            "{error}"
        );
    }
}

#[test]
fn semantic_checks_every_level_and_read_only_roots() {
    for source in [
        "new Int List List m = [[1]]\nm[false][0] = 2",
        "new Int List List m = [[1]]\nm[0][0.5] = 2",
        "new Int List m = [1]\nm[0][0] = 2",
        "new Text List m = [\"a\"]\nm[0][0] = 'b'",
        "new Int List List m = [[1]]\nm[0][0] = \"bad\"",
        "constant Int List List m = [[1]]\nm[0][0] = 2",
        "fn change(view Int List List m) { m[0][0] = 2 }",
    ] {
        let error = v01::semantic_analysis::semantic_analyze(&parse(source)).unwrap_err();
        assert!(
            error.starts_with("Semantic error") && error.contains("SC-SEM-"),
            "{error}"
        );
    }
}

#[test]
fn nested_writes_preserve_value_copies_and_support_qualified_roots() {
    run(
        r#"
new Int List List matrix = [[1,2],[3,4]]
new Int List List saved = matrix
new Int List row = matrix[0]
matrix[0][1] = 99
new Int List List List cube = [matrix]
cube[0][1][0] = 77
struct Grid { Int List List cells }
new Grid grid = {cells = matrix}
grid.cells[0][0] = 88
fn change(edit Int List List values) { values[1][1] = 55 }
change(edit matrix)
output(matrix[0][1], "|", saved[0][1], "|", row[1], "|", cube[0][1][0], "|", grid.cells[0][0], "|", matrix[1][1])
"#,
        &["99|2|2|77|88|55"],
    );
}

#[test]
fn text_and_record_leaves_are_owned_and_alias_safe() {
    run(
        r#"
new Text List List words = [["cat","dog"],["ox"]]
new Text List List saved = words
words[0][0] = words[0][1]
words[0][1] = concat(words[0][0], "!")
struct Item { Text name Int List values }
new Item List List rows = [[{name = "old", values = [1]}]]
new Item replacement = {name = "new", values = [9]}
rows[0][0] = replacement
replacement.name = "changed"
new Item result = rows[0][0]
output(words[0][0], "|", words[0][1], "|", saved[0][0], "|", result.name, "|", result.values[0])
"#,
        &["dog|dog!|cat|new|9"],
    );
}

#[test]
fn indices_are_frozen_once_before_rhs_mutates_them() {
    run(
        r#"
fn next(edit Int counter) returns Int { new Int old = counter
counter++
return old }
fn change(edit Int row, edit Int col, edit Int counter) returns Int { row = 1
col = 1
counter++
return 99 }
new Int List List matrix = [[1,2],[3,4]]
new Int row = 0
new Int col = 0
new Int counter = 0
matrix[row][col] = change(edit row, edit col, edit counter)
matrix[next(edit counter) - 1][next(edit counter) - 1] = next(edit counter)
output(matrix[0][0], "|", matrix[0][1], "|", matrix[1][1], "|", counter)
"#,
        &["99|3|4|4"],
    );
}

#[test]
fn rhs_can_replace_and_grow_live_containers_without_stale_pointers() {
    run(
        r#"
fn resize(edit Int List List matrix) returns Int {
matrix[0] = [10,20,30,40]
new Int i = 0
while i < 32 { matrix.push([i])
i++ }
return 99
}
fn replace_matrix(edit Int List List matrix) returns Int { matrix = [[7,8]]
return 42 }
new Int List List matrix = [[1,2]]
matrix[0][1] = resize(edit matrix)
output(matrix[0][0], "|", matrix[0][1], "|", len(matrix))
matrix[0][1] = replace_matrix(edit matrix)
output(matrix[0][0], "|", matrix[0][1])
"#,
        &["10|99|33", "7|42"],
    );
}

#[test]
fn reference_backend_explicitly_rejects_nested_writes() {
    let program = parse("new Int List List m = [[1]]\nm[0][0] = 2");
    let error = v01::codegen::ensure_codegen_supported(&program).unwrap_err();
    assert!(
        error.contains("SC-CG-301") && error.contains("Unicode"),
        "{error}"
    );
}

#[test]
fn bounds_are_checked_on_live_path_after_rhs() {
    let Some(cc) = support::compiler() else {
        return;
    };
    for source in [
        "new Int List List m = [[1]]\nm[-1][0] = 2",
        "new Int List List m = [[1]]\nm[0][1] = 2",
        "fn shrink(edit Int List List m) returns Int { m = []\nreturn 9 }\nnew Int List List m = [[1]]\nm[0][0] = shrink(edit m)",
        "fn shrink(edit Int List List m) returns Int { m[0] = []\nreturn 9 }\nnew Int List List m = [[1]]\nm[0][0] = shrink(edit m)",
    ] {
        for opt in ["-O0", "-O2"] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &generate(source), &workspace.0, &[opt]).unwrap();
            let output = support::execute(&exe, &workspace.0, &[], "");
            assert!(!output.status.success());
            let error = String::from_utf8_lossy(&output.stderr);
            assert!(error.contains("SC-RT-351"), "{error}");
            assert!(
                !error.contains("AddressSanitizer") && !error.contains("runtime error:"),
                "{error}"
            );
        }
    }
}

#[test]
fn numeric_nested_writes_do_not_allocate_or_copy_rows() {
    let Some(cc) = support::compiler() else {
        return;
    };
    for size in [1, 64, 1024] {
        let source = format!(
            "fn fill(edit Int List List m) returns Int {{ new Int i = 0\nwhile i < len(m[0]) {{ m[0][i] = i\ni++ }}\nreturn m[0][i-1] }}\nnew Int List row = []\nnew Int i = 0\nwhile i < {size} {{ row.push(0)\ni++ }}\nnew Int List List m = [row]\noutput(fill(edit m))"
        );
        let c = generate(&source);
        let body = c.find("*__sku_out) {\n").unwrap() + "*__sku_out) {\n".len();
        let mut c = c;
        c.insert_str(body, "sk_test_writing = true;\n");
        let c = c.replace("static void *sk_unicode_memory_allocate(void *context, size_t bytes) {", "static bool sk_test_writing;\nstatic void *sk_unicode_memory_allocate(void *context, size_t bytes) {\nif (sk_test_writing) abort();")
            .replace("*__sku_out = __sku_", "sk_test_writing = false; *__sku_out = __sku_");
        for opt in ["-O0", "-O2"] {
            let workspace = support::Workspace::new();
            let exe = support::build(
                &cc,
                &support::check_heap_allocations_at_exit(&c),
                &workspace.0,
                &[opt],
            )
            .unwrap();
            support::assert_lines(
                &support::execute(&exe, &workspace.0, &[], ""),
                &[&(size - 1).to_string()],
            );
        }
    }
}

#[test]
fn nested_writes_keep_destination_region_and_do_not_hide_prefix_effects() {
    run(
        r#"
Memory arena = memory(16kb)
new Text List List saved = []
place in arena {
    new Text List List words = [["old"]]
    words[0][0] = concat("new", " value")
    saved = words
}
arena.reset()
output(saved[0][0])
"#,
        &["new value"],
    );
    let source = "fn clear(Memory arena) returns Int { arena.reset()\nreturn 0 }\nMemory arena = memory(16kb)\nplace in arena { new Int List List m = [[1]]\nm[clear(arena)][0] = 2 }";
    let error = v01::semantic_analysis::semantic_analyze(&parse(source)).unwrap_err();
    assert!(
        error.contains("SC-SEM-") && error.contains("clear"),
        "{error}"
    );
}

#[test]
fn task_wait_in_prefix_is_lowered_and_consumed_once() {
    run(
        "fn zero() returns Int { return 0 }\nTask(Int) worker = run zero()\nnew Int List List m = [[1]]\nm[wait worker][0] = 9\noutput(m[0][0])",
        &["9"],
    );
    let source = "fn zero() returns Int { return 0 }\nTask(Int) worker = run zero()\nnew Int List List m = [[1]]\nm[wait worker][0] = 9\nnew Int result = wait worker";
    let error = v01::semantic_analysis::semantic_analyze(&parse(source)).unwrap_err();
    assert!(
        error.contains("SC-SEM-") && error.contains("worker"),
        "{error}"
    );
}

#[test]
fn nested_leaf_types_and_destination_oom_keep_the_value_contract() {
    run(
        r#"
new u16 value = as_u16(99) on error { return 1 }
new u16 List List numbers = [[value]]
numbers[0][0] = value
new Path old_path = "old"
new Path new_path = "new"
new Path List List paths = [[old_path]]
paths[0][0] = new_path
tag State { Ready Done }
new State List List states = [[State.Ready]]
states[0][0] = State.Done
output(numbers[0][0], "|", paths[0][0], "|", states[0][0] == State.Done)
"#,
        &["99|new|true"],
    );
    run(
        r#"
struct Row { Int List values }
danger fn update(edit Row List List rows, view Row replacement) {
    rows[0][0] = replacement
    return
}
new Int List many = []
new Int i = 0
while i < 1024 { many.push(i)
i++ }
new Row replacement = {values = many}
Memory arena = memory(2kb)
place in arena {
    new Row List List rows = [[{values = [7]}]]
    update(edit rows, view replacement) on error { output("caught") }
    new Row saved = rows[0][0]
    output(len(saved.values), "|", saved.values[0], "|", len(rows), "|", len(rows[0]))
}
output(len(replacement.values))
"#,
        &["caught", "1|7|1|1", "1024"],
    );
}
