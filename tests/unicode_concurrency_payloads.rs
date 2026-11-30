mod support;

fn generate(source: &str) -> Result<String, String> {
    let tokens = v01::lexer::lex(source).unwrap();
    let program = v01::parser::parse_program(&tokens).unwrap();
    v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
        .map(|output| output.c_code)
}
fn checked(c: &str) -> String {
    support::check_heap_allocations_at_exit(c)
        .replace(
            "static size_t sk_test_allocations = 0;",
            "#include <stdatomic.h>\nstatic _Atomic size_t sk_test_allocations = 0;",
        )
        .replace(
            "if (sk_test_allocations)",
            "if (sk_test_allocations || sk_temp_current || sk_text_readers || sk_mem_current())",
        )
}
fn run(source: &str, expected: &[&str]) {
    run_c(
        &checked(&generate(source).unwrap_or_else(|error| panic!("{error}\n{source}"))),
        expected,
    );
}
fn run_c(c: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for optimization in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(
            &cc,
            c,
            &workspace.0,
            &[
                optimization,
                "-Werror=implicit-function-declaration",
                "-Werror=incompatible-pointer-types",
            ],
        )
        .unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
    }
}

#[test]
fn managed_channel_adapters_compile_with_idf_indentation_checks() {
    let source = r#"
struct Sample { Int sequence }
Channel(Int List) lists = channel(1)
new Int List values = [1,2]
lists.send(values)
output(lists.try_send(values))
new Int List received = lists.receive()
lists.close()
Channel(Sample) samples = channel(1)
new Sample sample = {sequence = 7}
samples.send(sample)
output(samples.try_send(sample))
new Sample received_sample = samples.receive()
samples.close()
output(received[1], "|", received_sample.sequence)
"#;
    let Some(cc) = support::compiler() else {
        return;
    };
    let workspace = support::Workspace::new();
    let c = checked(&generate(source).unwrap());
    let exe = support::build(&cc, &c, &workspace.0, &["-Werror=misleading-indentation"])
        .expect("managed message adapters must pass the ESP-IDF warning gate");
    support::assert_lines(
        &support::execute(&exe, &workspace.0, &[], ""),
        &["false", "false", "2|7"],
    );
}

#[test]
fn fresh_task_list_arguments_transfer_without_a_redundant_backing_copy() {
    let c = generate("fn count(Int List values) returns Int { return len(values) }\nTask(Int) work = run count([1,2])\nnew Int result = wait work\noutput(result)").unwrap();
    let seam = "static bool sk_unicode_pod_list_int_copy(SkUnicodePodList_int *target, const SkUnicodePodList_int *source, SkUnicodeTextError *error) {";
    assert!(c.contains(seam));
    run_c(
        &checked(&c.replace(seam, &format!("{seam}\nabort();"))),
        &["2"],
    );
}

#[test]
fn partial_list_task_capture_failure_releases_prior_owned_captures() {
    let c = generate("fn sum(Int List first, Int List second) returns Int { return len(first)+len(second) }\nnew Int List first = [1]\nnew Int List second = [2]\nTask(Int) work = run sum(first,second)\nnew Int result = wait work").unwrap();
    let seam = "static void* sk_alloc_bytes_in(SkMemoryRegion *region, size_t size) {";
    assert!(c.contains(seam));
    let Some(cc) = support::compiler() else {
        return;
    };
    for failed in [2, 3] {
        let c = checked(&c.replace(
            seam,
            &format!("{seam}\nstatic int calls; if (!region && calls++ == {failed}) return NULL;"),
        ));
        for optimization in ["-O0", "-O2"] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &[optimization]).unwrap();
            let result = support::execute(&exe, &workspace.0, &[], "");
            assert_eq!(result.status.code(), Some(1), "{result:?}");
            assert!(
                !String::from_utf8_lossy(&result.stderr).contains("unreleased Skadi allocations")
            );
        }
    }
}

#[test]
fn scalar_queue_operations_and_list_task_reading_have_bounded_allocation_cost() {
    let c = generate(
        r#"
Channel(u64) queue = channel(1)
new u64 value = 18446744073709551615
new Int i = 0
while i < 1000 {
    queue.send(value)
    new u64 result = queue.receive()
    if result != value { return 1 }
    i++
}
output(i)
"#,
    )
    .unwrap();
    run_c(
        &checked(&c.replace(
            "void *allocation = sk_alloc_bytes_in(region, bytes);",
            "abort(); void *allocation = NULL;",
        )),
        &["1000"],
    );
    for size in [0, 1, 64, 1024] {
        let source = format!(
            "fn count(Int List values) returns Int {{ return len(values) }}\nnew Int List values = []\nnew Int i = 0\nwhile i < {size} {{ values.push(i)\ni++ }}\nTask(Int) work = run count(values)\nnew Int result = wait work\noutput(result)"
        );
        let c = generate(&source).unwrap();
        let seam = "static bool sk_unicode_pod_list_int_copy(SkUnicodePodList_int *target, const SkUnicodePodList_int *source, SkUnicodeTextError *error) {";
        assert!(c.contains(seam));
        let c = c.replace(
            seam,
            &format!(
                "{seam}\nstatic _Atomic int copies; if (atomic_fetch_add(&copies,1)) abort();"
            ),
        );
        run_c(&checked(&c), &[&size.to_string()]);
    }
}

#[test]
fn structured_tasks_and_geometry_and_path_messages_keep_ownership_and_nominal_types() {
    run(
        r#"
struct Batch { Text title Int List values }
fn adjust(Batch batch) returns Batch {
    batch.title = "worker"
    new Int List values = batch.values
    values[0] = 9
    batch.values = values
    return batch
}
new Batch batch = {title = "caller", values = [1,2]}
Task(Batch) work = run adjust(batch)
batch.values = [7]
new Batch result = wait work
output(batch.title, "|", batch.values[0], "|", result.title, "|", result.values[0])
Channel(Color) colors = channel(1)
colors.send(Color.red)
new Color color = colors.receive()
output(color == Color.red)
Channel(Rect) rectangles = channel(1)
rectangles.send(rect(1.0,2.0,3.0,4.0))
new Rect rectangle = rectangles.receive()
Canvas frame = canvas(8,8)
Canvas reference = canvas(8,8)
frame.fill_rect(rectangle,color)
reference.fill_rect(rect(1.0,2.0,3.0,4.0),Color.red)
output(frame.checksum() == reference.checksum())
Channel(Path) paths = channel(1)
new Path path = "raw/name"
paths.send(path)
path = "changed"
path = paths.receive() on error { return 1 }
output(path)
"#,
        &["caller|7|worker|9", "true", "true", "raw/name"],
    );
}

#[test]
fn managed_channel_copy_failure_does_not_publish_and_task_result_survives_region_clear() {
    let c = generate(
        r#"
Channel(Int List) queue = channel(1)
new Int List source = [1,2]
queue.send(source) on error { output("copy failed") }
new Int List result = [7]
result = queue.receive_for(0ns) on error { output(timed_out) }
output(result[0], "|", source[0])
"#,
    )
    .unwrap();
    let seam = "static bool sk_unicode_pod_list_int_copy(SkUnicodePodList_int *target, const SkUnicodePodList_int *source, SkUnicodeTextError *error) {";
    assert!(c.contains(seam));
    run_c(
        &checked(&c.replace(seam, &format!("{seam}\nreturn false;"))),
        &["copy failed", "true", "7|1"],
    );
    run(
        r#"
fn echo(Int List values) returns Int List { return values }
new Int List values = [1,2]
Task(Int List) work = run echo(values)
Memory arena = memory(4kb)
new Int List saved = []
place in arena {
    new Int List regional = wait work
    saved = regional
}
arena.reset()
output(saved[0], "|", len(saved))
"#,
        &["1|2"],
    );
}

#[test]
fn five_workers_and_caller_mutate_independent_text_list_arrays() {
    let mut source = String::from(
        r#"
fn worker(Text List words) returns Text List {
    new Int i = 0
    while i < 30 { words[0] = concat(words[0], "!")
        i++
    }
    return words
}
new Text List source = ["Я\0中🙂", "stable"]
"#,
    );
    for i in 0..5 {
        source.push_str(&format!("Task(Text List) work{i} = run worker(source)\n"));
    }
    source.push_str("new Int i = 0\nwhile i < 30 { source[0] = concat(source[0], \"#\")\ni++ }\n");
    for i in 0..5 {
        source.push_str(&format!("new Text List result{i} = wait work{i}\noutput(len(result{i}[0]) == 34 and result{i}[1] == \"stable\")\n"));
    }
    source.push_str("output(len(source[0]) == 34)\n");
    run(&source, &["true"; 6]);
}

#[test]
fn cancellation_and_timeout_return_owned_lists_without_consuming_a_live_task_twice() {
    run(
        r#"
fn receive(Channel(Int List) queue) returns Int List {
    new Int List result = [7]
    result = queue.receive() on error { return result }
    return result
}
Channel(Int List) queue = channel(1)
Task(Int List) work = run receive(queue)
new Int List result = [9]
result = wait work for 0ns on error {
    output(timed_out)
    stop work
    result = wait work
}
output(result[0])
"#,
        &["true", "7"],
    );
}

#[test]
fn path_list_tasks_symbol_tasks_and_vector_channels_keep_typed_layouts() {
    run(
        r#"
fn paths(Path List values) returns Path List { return values }
fn symbol(Symbol value) returns Symbol { return value }
new Path path = "raw/name"
new Path List input = [path]
Task(Path List) work = run paths(input)
input = []
new Path List result = wait work
output(len(result), "|", result[0])
Task(Symbol) item = run symbol("🙂")
new Symbol value = wait item
output(value)
Channel(Vec3) points = channel(1)
new Vec3 point = {x = 1, y = 2, z = 3}
points.send(point)
point = {x = 0.0, y = 0.0, z = 0.0}
point = points.receive() on error { return 1 }
output(point.x, "|", point.z)
"#,
        &["1|raw/name", "🙂", "1.000000|3.000000"],
    );
}

#[test]
fn receive_into_small_region_consumes_message_but_preserves_destination() {
    run(
        r#"
Channel(Int List) queue = channel(1)
new Int List source = [1,2,3,4]
queue.send(source)
Memory tiny = memory(1b)
new Int List saved = [7]
place in tiny {
    new Int List target = []
    target = queue.receive() on error { output("allocation failed") }
    output(len(target))
} on error { return 1 }
saved = queue.receive_for(0ns) on error { output(timed_out) }
output(saved[0])
"#,
        &["allocation failed", "0", "true", "7"],
    );
}

#[test]
fn legacy_alias_restrictions_remain_while_unicode_safe_list_transfer_is_enabled() {
    let source = "fn copy(Int List values) returns Int List { return values }\nnew Int List values = [1]\nTask(Int List) work = run copy(values)\nnew Int List result = wait work";
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap();
    assert!(v01::semantic_analysis::semantic_analyze(&program).is_err());
    assert!(generate(source).is_ok());
    for source in [
        "fn read(view Int List values) returns Int { return len(values) }\nnew Int List values = [1]\nTask(Int) work = run read(view values)\nnew Int result = wait work",
        "Channel(Memory) queue = channel(1)",
        "Channel(Task(Int)) queue = channel(1)",
        "fn receive(Channel(Int) queue) returns Int { return 0 }\nTask(Int) work = run receive(channel(1))\nnew Int result = wait work",
    ] {
        assert!(generate(source).is_err(), "{source}");
    }
}

#[test]
fn scalar_channel_inventory_preserves_values_full_empty_timeout_and_close() {
    let mut source = String::new();
    let cases = [
        ("Int", "7"),
        ("Bool", "true"),
        ("Float", "1.5"),
        ("f64", "1.0000000000000002"),
        ("i8", "-128"),
        ("i16", "-32768"),
        ("i32", "-2147483648"),
        ("i64", "-9223372036854775808"),
        ("u8", "255"),
        ("u16", "65535"),
        ("u32", "4294967295"),
        ("u64", "18446744073709551615"),
        ("Time", "now()"),
        ("Duration", "1ns"),
        ("ByteSize", "1tb"),
        ("Angle", "90deg"),
        ("Symbol", "\"🙂\""),
        ("FileMode", "FileMode.Read"),
    ];
    for (i, (ty, value)) in cases.iter().enumerate() {
        source.push_str(&format!(
            r#"
fn case{i}() returns Int {{
    new {ty} value = {value}
    Channel({ty}) messages = channel(1)
    messages.send(value) on error {{ return 1 }}
    output(messages.try_send(value) == false)
    new {ty} received = value
    received = messages.receive() on error {{ return 2 }}
    output(received == value)
    messages.send_for(value,0ns) on error {{ return 3 }}
    messages.close()
    received = messages.receive_for(0ns) on error {{ return 4 }}
    output(received == value)
    received = messages.receive_for(0ns) on error {{ output(timed_out == false) }}
    return 0
}}
case{i}()
"#
        ));
    }
    run(&source, &vec!["true"; cases.len() * 4]);
}

#[test]
fn tasks_capture_lists_as_independent_backing_and_return_owned_results() {
    run(
        r#"
fn adjust(Int List values) returns Int List {
    values[0] = 9
    values.push(3)
    return values
}
fn words(Text List values) returns Text List {
    values[0] = concat(values[0], "!")
    return values
}
new Int List source = [1,2]
Task(Int List) work = run adjust(source)
source[0] = 7
new Int List result = wait work
output(source[0], "|", result[0], "|", len(result))
new Text List names = ["Я\0中🙂", "old"]
Task(Text List) text_task = run words(names)
names = ["changed"]
new Text List changed = wait text_task
output(len(names), "|", len(changed[0]), "|", byte_len(changed[0]), "|", changed[1])
"#,
        &["7|9|3", "1|5|11|old"],
    );
}

#[test]
fn owning_channel_lists_and_records_keep_snapshots_and_drain_unread_payloads() {
    run(
        r#"
struct Batch { Text title Int List samples }
Channel(Batch) batches = channel(2)
new Batch batch = {title = "Я中🙂", samples = [1,2]}
batches.send(batch) on error { return 1 }
batch.title = "changed"
batch.samples = [9]
new Batch received = {title = "", samples = []}
received = batches.receive() on error { return 2 }
output(received.title, "|", received.samples[0], "|", len(received.samples))
batches.send(batch) on error { return 3 }
Channel(Text List) words = channel(1)
new Text List source = ["a", "Я中🙂"]
words.send(source) on error { return 4 }
source[0] = "changed"
new Text List result = []
result = words.receive() on error { return 5 }
output(result[0], "|", result[1])
"#,
        &["Я中🙂|1|2", "a|Я中🙂"],
    );
}

#[test]
fn managed_send_snapshots_before_timeout_side_effects_and_preserves_receive_target_on_failure() {
    run(
        r#"
fn mutate(edit Int List values) returns Duration { values[0] = 9
    return 0ns
}
Channel(Int List) queue = channel(1)
new Int List values = [1,2]
queue.send_for(values,mutate(edit values)) on error { return 1 }
new Int List received = []
received = queue.receive() on error { return 2 }
output(received[0], "|", values[0])
queue.send(received)
queue.send_for(values,0ns) on error { output(timed_out) }
received = queue.receive() on error { return 3 }
received = queue.receive_for(0ns) on error { output(timed_out) }
output(received[0], "|", len(received))
"#,
        &["1|9", "true", "true", "1|2"],
    );
}

#[test]
fn refused_try_send_does_not_copy_backing_or_turn_allocation_failure_into_fatal_error() {
    let source = r#"
Channel(Int List) queue = channel(1)
new Int List source = [1,2]
queue.send(source)
output(queue.try_send(source))
new Int List result = []
result = queue.receive() on error { return 1 }
output(result[0])
"#;
    let c = generate(source).unwrap();
    let seam = "static bool sk_unicode_pod_list_int_copy(SkUnicodePodList_int *target, const SkUnicodePodList_int *source, SkUnicodeTextError *error) {";
    assert!(c.contains(seam));
    run_c(
        &checked(&c.replace(
            seam,
            &format!("{seam}\nstatic int copies; if (++copies > 1) abort();"),
        )),
        &["false", "1"],
    );
    let source = "Channel(Int List) queue = channel(1)\nnew Int List source = [1,2]\noutput(queue.try_send(source))\noutput(source[0])";
    let c = generate(source).unwrap();
    run_c(
        &checked(&c.replace(seam, &format!("{seam}\nreturn false;"))),
        &["false", "1"],
    );
}

#[test]
fn channel_capabilities_stay_live_in_tasks_after_owner_scope_exit() {
    run(
        r#"
fn drain(Channel(Int) messages) returns Int List {
    new Int List result = []
    new Int value = 0
    loop {
        value = messages.receive() on error { return result }
        result.push(value)
    }
}

Channel(Int) messages = channel(2)
messages.send(1)
messages.send(2)
Task(Int List) work = run drain(messages)
if true { Channel(Int) owner = move messages }
new Int List result = wait work
output(len(result), "|", result[0], "|", result[1])
"#,
        &["2|1|2"],
    );
}
