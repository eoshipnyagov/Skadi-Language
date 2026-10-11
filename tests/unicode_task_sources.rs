mod support;

fn parse(source: &str) -> v01::ast_nodes::Program {
    v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap()
}
fn generate(source: &str) -> String {
    v01::codegen::transpile_unicode_program_to_c_with_options(&parse(source), Default::default())
        .unwrap_or_else(|error| panic!("{error}\n{source}"))
        .c_code
}
fn checked(c: &str, success: bool) -> String {
    let c = support::check_heap_allocations_at_exit(c)
        .replace("static size_t sk_test_allocations = 0;", "#include <stdatomic.h>\nstatic _Atomic size_t sk_test_allocations = 0;")
        .replace("if (sk_test_allocations)","if (sk_test_allocations || sk_temp_current || sk_text_readers || sk_mem_current() || __sku_pending())")
        .replace("static SkUnicodeTask *sk_unicode_task_empty(","static _Atomic size_t __sku_tasks;\nstatic SkUnicodeTask *sk_unicode_task_empty(")
        .replace("if (task) task->release = release;", "if (task) { task->release = release; ++__sku_tasks; }")
        .replace("task->release(task);", "task->release(task); --__sku_tasks;");
    format!(
        "static int __sku_pending(void);\n{c}\nstatic int __sku_pending(void) {{ return __sku_tasks || sk_unicode_timed_out{}; }}",
        if success {
            " || sk_unicode_failure.kind != SK_UNICODE_FAILURE_NONE"
        } else {
            ""
        }
    )
}
fn run_c(c: &str, lines: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(
            &cc,
            c,
            &workspace.0,
            &[
                opt,
                "-pthread",
                "-Werror=implicit-function-declaration",
                "-Werror=incompatible-pointer-types",
            ],
        )
        .unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), lines);
    }
}
fn run(source: &str, lines: &[&str]) {
    run_c(&checked(&generate(source), true), lines);
}

#[test]
fn task_captures_independent_text_and_returns_unicode_nul_after_rebinding() {
    run(
        r#"
fn echo(Text text) returns Text { return text }
new Text source = concat("Я", "\0中🙂")
Task(Text) worker = run echo(source)
source = "changed"
new Text result = wait worker
output(result, "|", len(result), "|", source)
"#,
        &["Я\0中🙂|10|changed"],
    );
}

#[test]
fn five_tasks_keep_owned_results_and_can_restart_after_wait() {
    run(
        r#"
fn value(Text text, Int n) returns Text { return concat(text, "!") }
Task(Text) a = run value("a", 1)
Task(Text) b = run value("b", 2)
Task(Text) c = run value("c", 3)
Task(Text) d = run value("d", 4)
Task(Text) e = run value("e", 5)
new Text ra = wait a
new Text rb = wait b
new Text rc = wait c
new Text rd = wait d
new Text re = wait e
output(ra, rb, rc, rd, re)
new Int i = 0
while i < 20 {
    Task(Text) job = run value("again", i)
    new Text result = wait job
    if result != "again!" { return 1 }
    i++
}
output(i)
"#,
        &["a!b!c!d!e!", "20"],
    );
}

#[test]
fn tasks_support_scalar_void_path_and_plain_record_captures_results() {
    run(
        r#"
struct Row { Text name Int count }
fn row_copy(Row row) returns Row { row.count = row.count + 1
    return row }
fn path_copy(Path path) returns Path { return fs.join(path, "child") }
fn number(Int x) returns Int { return x + 1 }
fn flag(Bool x) returns Bool { return not x }
fn nothing() { pass }
new Row original = {name = "Я\0中", count = 2}
Task(Row) row_task = run row_copy(original)
Task(Path) path_task = run path_copy("root")
Task(Int) int_task = run number(41)
Task(Bool) bool_task = run flag(false)
Task void_task = run nothing()
original.name = "changed"
new Row saved = wait row_task
new Path path = wait path_task
new Int number = wait int_task
new Bool ready = wait bool_task
wait void_task
output(saved.name, "|", saved.count, "|", len(path), "|", number, "|", ready)
"#,
        &["Я\0中|3|10|42|true"],
    );
}

#[test]
fn cooperative_stop_returns_owned_text_without_detach() {
    run(
        r#"
fn worker(Text value) returns Text {
    while not stopping { pass }
    return concat(value, " stopped")
}
Task(Text) task = run worker("Я")
stop task
new Text result = wait task
output(result)
"#,
        &["Я stopped"],
    );
}

#[test]
fn timed_wait_keeps_task_live_and_handler_can_stop_then_wait() {
    run(
        r#"
fn worker() returns Text { while not stopping { pass }
    return "stopped" }
Task(Text) task = run worker()
new Text result = "old"
result = wait task for 0ns on error {
    output(timed_out)
    stop task
    result = wait task
    output(timed_out)
}
output(result)
"#,
        &["true", "true", "stopped"],
    );
}

#[test]
fn text_channel_task_pipeline_and_cancellation_use_the_same_runtime() {
    run(
        r#"
fn worker(Channel(Text) messages) returns Text {
    new Text result = "old"
    result = messages.receive() on error { if stopping { return "cancelled" }
        return "failed" }
    return concat(result, "!")
}
Channel(Text) messages = channel(1)
Task(Text) task = run worker(messages)
messages.send("Я\0中")
new Text result = wait task
output(result)
Task(Text) cancelled = run worker(messages)
stop cancelled
new Text stopped = wait cancelled
output(stopped)
"#,
        &["Я\0中!", "cancelled"],
    );
}

#[test]
fn task_semantic_lifecycle_restrictions_remain_enforced() {
    for source in [
        "fn echo() returns Text { return \"ok\" }\nTask(Text) task = run echo()",
        "fn echo() returns Text { return \"ok\" }\nTask(Text) task = run echo()\nnew Text first = wait task\nnew Text second = wait task",
        "fn echo() returns Text { return \"ok\" }\nTask(Text) task = run echo()\nTask(Text) copy = task\nnew Text first = wait task",
        "label ErrorCode { Ok = 0 Failed = 1 }\ndanger fn echo() returns Text { return \"ok\" }\nTask(Text) task = run echo()\nnew Text result = wait task",
    ] {
        let result = v01::codegen::transpile_unicode_program_to_c_with_options(
            &parse(source),
            Default::default(),
        );
        assert!(result.is_err(), "accepted invalid task source: {source}");
        let error = result.err().unwrap();
        assert!(
            error.contains("Semantic error") && error.contains("SC-SEM-"),
            "{error}"
        );
    }
}

#[test]
fn immediate_ready_timed_wait_and_ignored_result_release_owners() {
    run(
        r#"
fn echo(Text text) returns Text { return text }
Task(Text) first = run echo("ready")
sleep(30ms)
new Text result = "old"
result = wait first for 0ns on error { result = wait first }
output(result)
Task(Text) second = run echo("discarded")
wait second
"#,
        &["ready"],
    );
}

#[test]
fn wait_into_region_is_copied_and_heap_result_survives_region_clear() {
    run(
        r#"
fn echo() returns Text { return concat("Я", "\0中") }
Memory arena = memory(16kb)
new Text saved = "old"
place in arena {
    Task(Text) job = run echo()
    new Text result = concat("old", " region")
    result = wait job
    saved = result
} on error { return 1 }
arena.clear()
output(saved)
"#,
        &["Я\0中"],
    );
}

#[test]
fn task_argument_snapshots_precede_later_argument_mutation() {
    run(
        r#"
fn change(edit Text original) returns Text { original = "changed"
    return "tail" }
fn combine(Text first, Text second) returns Text { return concat(first,second) }
new Text source = concat("old", " value")
Task(Text) job = run combine(source,change(edit source))
new Text result = wait job
output(result, "|", source)
"#,
        &["old valuetail|changed"],
    );
}

#[test]
fn task_capture_partial_allocations_are_released_before_launch() {
    let c = generate(r#"
fn total(Text first, Text second) returns Int { return len(first) + len(second) }
Task(Int) task = run total("Я", "中")
new Int result = wait task
output(result)
"#).replace(
        "static void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
        "static size_t __sku_budget;\nstatic void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
    ).replace(
        "void *allocation = sk_alloc_bytes_in(region, bytes);",
        "if (!__sku_budget) { if (region) region->failed = true; return NULL; } --__sku_budget;\nvoid *allocation = sk_alloc_bytes_in(region, bytes);",
    ).replace("int main(void) {","int main(int argc, char **argv) {\n__sku_budget = argc > 1 ? strtoull(argv[1],NULL,10) : 0;");
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe =
            support::build(&cc, &checked(&c, false), &workspace.0, &[opt, "-pthread"]).unwrap();
        for budget in ["0", "1"] {
            let output = support::execute(&exe, &workspace.0, &[budget], "");
            assert_eq!(output.status.code(), Some(1), "{output:?}");
            assert!(
                String::from_utf8_lossy(&output.stderr)
                    .contains("Unicode carrier operation failed"),
                "{output:?}"
            );
        }
        support::assert_lines(&support::execute(&exe, &workspace.0, &["2"], ""), &["5"]);
    }
}

#[test]
fn envelope_allocation_and_native_start_failure_release_captures() {
    let source = r#"
fn echo(Text text) returns Text { return text }
Task(Text) task = run echo("Я中")
new Text result = wait task
output(result)
"#;
    for (seam, replace) in [
        (
            "SkUnicodeTask *task = calloc(1,bytes);",
            "SkUnicodeTask *task = NULL;",
        ),
        (
            "static bool sk_task_start(SkTask *task, SkTaskEntry entry, void *context) {",
            "static bool sk_task_start(SkTask *task, SkTaskEntry entry, void *context) { return false;",
        ),
    ] {
        let c = generate(source);
        assert!(c.contains(seam));
        let c = checked(&c.replace(seam, replace), false);
        let Some(cc) = support::compiler() else {
            return;
        };
        for opt in ["-O0", "-O2"] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &[opt, "-pthread"]).unwrap();
            let output = support::execute(&exe, &workspace.0, &[], "");
            assert_eq!(output.status.code(), Some(1), "{output:?}");
            assert!(
                String::from_utf8_lossy(&output.stderr).contains("SC-RT-301"),
                "{output:?}"
            );
        }
    }
}

#[test]
fn worker_failure_is_fatal_not_a_false_timeout_or_successful_empty_result() {
    let c = generate(
        r#"
fn fail() returns Text { return concat("cannot", " allocate") }
Task(Text) task = run fail()
new Text result = "old"
result = wait task for 1s on error {
    output("must not handle worker failure")
    stop task
    result = wait task
}
output(result)
"#,
    )
    .replace(
        "void *allocation = sk_alloc_bytes_in(region, bytes);",
        "return NULL;\nvoid *allocation = sk_alloc_bytes_in(region, bytes);",
    );
    let c = checked(&c, false);
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt, "-pthread"]).unwrap();
        let output = support::execute(&exe, &workspace.0, &[], "");
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        assert!(output.stdout.is_empty(), "{output:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("SC-RT-307"),
            "{output:?}"
        );
    }
}

#[test]
fn caller_failure_cancels_and_joins_already_running_task() {
    let c = generate(
        r#"
fn spin() returns Text { while not stopping { pass }
    return "done" }
fn echo(Text text) returns Text { return text }
Task(Text) active = run spin()
Task(Text) later = run echo(concat("cannot", " allocate"))
new Text second = wait later
stop active
new Text first = wait active
"#,
    )
    .replace(
        "void *allocation = sk_alloc_bytes_in(region, bytes);",
        "return NULL;\nvoid *allocation = sk_alloc_bytes_in(region, bytes);",
    );
    let c = checked(&c, false);
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt, "-pthread"]).unwrap();
        let output = support::execute(&exe, &workspace.0, &[], "");
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("Unicode carrier operation failed"),
            "{output:?}"
        );
    }
}

#[test]
fn task_readonly_capture_has_one_payload_copy_without_utf8_revalidation() {
    for count in [0usize, 1, 64, 1024] {
        let source = format!(
            "fn size(Text text) returns Int {{ new Int total = 0\nnew Int i = 0\nwhile i < 100 {{ total = total + len(text)\ni++ }}\nreturn total }}\nTask(Int) job = run size(\"{}\")\nnew Int result = wait job\noutput(result)",
            "Я".repeat(count)
        );
        let c = generate(&source).replace(
            "static void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
            "static size_t __sku_copies;\nstatic void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
        ).replace(
            "void *allocation = sk_alloc_bytes_in(region, bytes);",
            &format!("if (++__sku_copies > {}) abort();\nvoid *allocation = sk_alloc_bytes_in(region, bytes);",usize::from(count!=0)),
        ).replace(
            "if (length > max_bytes) return sk_utf8_error(error, SK_UTF8_LENGTH_LIMIT, 0);",
            "abort();\nif (length > max_bytes) return sk_utf8_error(error, SK_UTF8_LENGTH_LIMIT, 0);",
        );
        assert!(!c[c.find("bool __sku_").unwrap()..].contains("strlen("));
        run_c(&checked(&c, true), &[&(count * 200).to_string()]);
    }
}

#[test]
fn channel_owner_scope_exit_wakes_task_and_storage_is_held_until_join() {
    run(
        r#"
fn receive_text(Channel(Text) messages) returns Text {
    new Text value = "old"
    value = messages.receive() on error { return "closed" }
    return value
}
Channel(Text) messages = channel(1)
Task(Text) task = run receive_text(messages)
if true {
    Channel(Text) owner = move messages
}
new Text result = wait task
output(result)
"#,
        &["closed"],
    );
}

#[test]
fn retained_capability_survives_later_argument_consuming_owner() {
    run(
        r#"
fn consume(move Channel(Text) messages) returns Int { return 1 }
fn receive_text(Channel(Text) messages, Int ignored) returns Text {
    new Text value = "old"
    value = messages.receive() on error { return "closed" }
    return value
}
Channel(Text) messages = channel(1)
Task(Text) task = run receive_text(messages,consume(move messages))
new Text result = wait task
output(result)
"#,
        &["closed"],
    );
}

#[test]
fn float_duration_and_geometry_task_values_keep_fixed_pod_layout() {
    run(
        r#"
fn fraction(Float value) returns Float { return value + 0.5 }
fn duration(Duration value) returns Duration { return value }
fn point(Vec2 value) returns Vec2 { return {x = value.x + 1.0, y = value.y} }
fn area(Rect value) returns Rect { return value }
fn tint(Color value) returns Color { return value }
Task(Float) fraction_task = run fraction(1.0)
Task(Duration) duration_task = run duration(0ms)
new Vec2 initial = {x = 2.0, y = 3.0}
Task(Vec2) point_task = run point(initial)
Task(Rect) area_task = run area(rect(1.0, 2.0, 3.0, 4.0))
Task(Color) color_task = run tint(Color.red)
new Float value = wait fraction_task
new Duration delay = wait duration_task
new Vec2 position = wait point_task
new Rect region = wait area_task
new Color ink = wait color_task
sleep(delay)
Canvas frame = canvas(8, 8)
Canvas reference = canvas(8, 8)
frame.fill_rect(region, ink)
reference.fill_rect(rect(1.0, 2.0, 3.0, 4.0), Color.red)
output(value, "|", position.x, "|", position.y, "|", frame.checksum() == reference.checksum())
"#,
        &["1.500000|3.000000|3.000000|true"],
    );
}
