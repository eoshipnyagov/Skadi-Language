mod support;

fn generate(source: &str) -> Result<String, String> {
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap())?;
    v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
        .map(|output| output.c_code)
}
fn run(source: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for source in [
        source.to_string(),
        v01::formatter::format_source(source).unwrap(),
    ] {
        let c = support::check_heap_allocations_at_exit(&generate(&source).unwrap());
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
fn static_and_child_regions_keep_unicode_and_independent_heap_snapshots() {
    let source = r#"
Memory parent = memory.static(8kb, allow drop)
new Text saved = "old"
new Text List words = []
new Int List List rows = []
place in parent {
    Memory child = memory.child(4kb, allow drop)
    place in child {
        new Text value = concat("Я", "\0🙂")
        saved = value
        words = [value, "中"]
        rows = [[1,2], [3]]
        output(len(value), "|", byte_len(value))
    }
    child.clear()
}
parent.clear()
output(saved, "|", words[1], "|", rows[0][1])
"#;
    let c = generate(source).unwrap();
    assert!(c.contains("static union { SkMemoryAlignment alignment; unsigned char data[8192]; }"));
    assert!(c.contains("sk_mem_region_init_external(") && c.contains("sk_mem_region_init_child("));
    run(source, &["3|7", "Я\0🙂|中|2"]);
}

#[test]
fn nested_children_use_active_parent_and_restore_enclosing_allocator() {
    run(
        r#"
Memory outer = memory(16kb)
new Text saved = "old"
place in outer {
    Memory child = memory.child(8kb)
    place in child {
        Memory inner = memory.child(4kb)
        place in inner { saved = concat("inner", "🙂") }
        new Text value = concat("child", "🙂")
        output(value)
    }
    new Text value = concat("outer", "🙂")
    output(value)
}
outer.clear()
output(saved)
"#,
        &["child🙂", "outer🙂", "inner🙂"],
    );
}

#[test]
fn region_creation_and_placement_failures_are_caught_without_implicit_drop() {
    run(
        r#"
Memory parent = memory.static(512b)
place in parent {
    Memory impossible = memory.child(1kb) on error { output("reservation failed") }
    Memory child = memory.child(256b)
    place in child { new Text large = concat("0123456789012345678901234567890123456789", "0123456789012345678901234567890123456789")
        new Text other = concat(large, large)
    } on error { output("child full") }
    child.clear()
    place in child { output(concat("reused", "🙂")) }
} on error { output("unexpected parent error") }
parent.clear()
place in parent { output(concat("parent", "🙂")) }
"#,
        &["reservation failed", "child full", "reused🙂", "parent🙂"],
    );
}

#[test]
fn static_and_child_text_and_container_operations_do_not_use_the_heap() {
    let source = r#"
Memory parent = memory.static(8kb)
place in parent {
    Memory child = memory.child(4kb)
    place in child {
        new Text text = concat("Я", "🙂")
        new Text List parts = split(text, "🙂") on error { return 1 }
        new Int List List rows = [[1,2], [3]]
        new Text copy = join(parts, "中")
        output(copy, "|", rows[0][1])
    }
}
"#;
    let c = generate(source).unwrap()
        .replace("unsigned char *buffer = (unsigned char*)malloc(capacity);", "abort(); unsigned char *buffer = (unsigned char*)malloc(capacity);")
        .replace("static SkMemoryChunk* sk_mem_grow(SkMemoryRegion *region, size_t minimum) {", "static SkMemoryChunk* sk_mem_grow(SkMemoryRegion *region, size_t minimum) {\nabort();")
        .replace("static void* sk_alloc_bytes_in(SkMemoryRegion *region, size_t size) {", "static void* sk_alloc_bytes_in(SkMemoryRegion *region, size_t size) {\nif (!region) abort();");
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["Я中|2"]);
    }
}

#[test]
fn child_capacity_is_evaluated_once_and_reserved_storage_is_reused_explicitly() {
    run(
        r#"
fn capacity(edit Int calls) returns ByteSize { calls++
return 1kb }
Memory parent = memory.static(4kb)
new Int calls = 0
place in parent {
    Memory child = memory.child(capacity(edit calls))
    place in child { output(concat("first", "🙂")) }
    child.clear()
    place in child { output(concat("second", "🙂")) }
}
output(calls)
parent.clear()
place in parent { Memory child = memory.child(1kb)
    place in child { output(concat("third", "🙂")) }
}
"#,
        &["first🙂", "second🙂", "1", "third🙂"],
    );
}

#[test]
fn return_and_loop_exit_destroy_child_metadata_and_restore_the_previous_allocator() {
    run(
        r#"
fn compute(Memory parent, Int mode) returns Int {
    place in parent {
        Memory child = memory.child(2kb)
        place in child {
            new Text text = concat("Я", "🙂")
            if mode == 1 { return len(text) }
        }
    }
    return 0
}
Memory parent = memory.static(8kb)
output(compute(parent, 1))
parent.clear()
output(compute(parent, 0))
parent.clear()
new Int count = 0
place in parent {
    Memory child = memory.child(2kb)
    place in child {
        while count < 3 { count++
            new Text text = concat("a", "b")
            when count { is 1 { continue } is 2 { break } else { return 1 } }
        }
    }
}
parent.clear()
new Text heap = concat("heap", "🙂")
output(count, "|", heap)
"#,
        &["2", "0", "2|heap🙂"],
    );
}

#[test]
fn regional_payloads_use_explicit_heap_snapshots_before_task_or_channel_boundaries() {
    run(
        r#"
fn worker(Text List values) returns Text { return join(values, "中") }
Memory parent = memory.static(8kb)
Channel(Text List) messages = channel(1)
new Text List snapshot = []
place in parent {
    Memory child = memory.child(4kb)
    place in child {
        new Text List values = [concat("Я", "🙂"), "A"]
        snapshot = values
    }
    child.clear()
}
parent.clear()
messages.send(snapshot)
Task(Text) task = run worker(snapshot)
new Text answer = wait task
new Text List received = messages.receive()
messages.close()
output(answer, "|", received[0], "|", received[1])
"#,
        &["Я🙂中A|Я🙂|A"],
    );
}

#[test]
fn growing_parent_keeps_child_buffers_stable_and_clear_reuses_reservations() {
    run(
        r#"
Memory parent = memory(256b, allow grow)
new Text saved = "old"
place in parent {
    Memory child = memory.child(2kb)
    new Text parent_value = concat("parent", "🙂")
    place in child { saved = concat("child", "🙂") }
    output(parent_value)
    Memory sibling = memory.child(2kb)
    place in child { output(concat("still", "🙂")) }
    place in sibling { output(concat("sibling", "🙂")) }
}
parent.clear()
output(saved)
"#,
        &["parent🙂", "still🙂", "sibling🙂", "child🙂"],
    );
}

#[test]
fn failed_child_creation_does_not_destroy_or_shrink_live_sibling_data() {
    run(
        r#"
Memory parent = memory.static(4kb)
place in parent {
    Memory child = memory.child(2kb)
    place in child { new Text value = concat("saved", "🙂")
        Memory too_big = memory.child(4kb) on error { output("failed") }
        output(value)
    }
    place in child { output(concat("next", "🙂")) }
}
"#,
        &["failed", "saved🙂", "next🙂"],
    );
}

#[test]
fn invalid_child_static_sizes_growth_and_parent_clear_remain_coded() {
    for source in [
        "Memory parent = memory.static(4kb)\nChannel(Text) messages = channel(1)\nplace in parent { Memory child = memory.child(1kb)\nplace in child { new Text value = concat(\"a\",\"b\")\nmessages.send(value) } }",
        "fn worker(Text value) { output(value) }\nMemory parent = memory.static(4kb)\nplace in parent { Memory child = memory.child(1kb)\nplace in child { new Text value = concat(\"a\",\"b\")\nTask task = run worker(value)\nwait task } }",
        "Memory child = memory.child(1kb)",
        "Memory parent = memory(2kb)\nplace in parent { Memory child = memory.child(1kb, allow grow) }",
        "Memory value = memory.static(1kb, allow grow)",
        "new ByteSize size = 1kb\nMemory value = memory.static(size)",
        "Memory value = memory.static(0b)",
        "fn create() { Memory value = memory.static(1kb) }",
        "Memory parent = memory(4kb)\nplace in parent { Memory child = memory.child(1kb)\nplace in child { parent.clear() } }",
    ] {
        let error = generate(source).unwrap_err();
        assert!(error.contains("SC-SEM-"), "{error}");
    }
}
