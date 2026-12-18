mod support;

fn parse(source: &str) -> v01::ast_nodes::Program {
    v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap()
}
fn generate(source: &str) -> String {
    v01::codegen::transpile_unicode_carrier_slice(&parse(source), Default::default())
        .unwrap_or_else(|error| panic!("{error}\n{source}"))
}
fn checked(c: &str, success: bool) -> String {
    let c = c
        .replace(
            "SkChannel *owned = *channel; *channel = NULL;",
            "SkChannel *owned = *channel; *channel = NULL; if (owned) --__sku_channels;",
        )
        .replace(
            "*code = 0; return channel;",
            "++__sku_channels; *code = 0; return channel;",
        );
    let c = support::check_heap_allocations_at_exit(&c).replace("if (sk_test_allocations)", "if (sk_test_allocations || sk_temp_current || sk_text_readers || sk_mem_current() || __sku_unclean())");
    format!(
        "static int __sku_channels;\nstatic int __sku_unclean(void);\n{c}\nstatic int __sku_unclean(void) {{ return __sku_channels || sk_unicode_timed_out{}; }}",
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
fn queue_snapshots_keep_unicode_nul_and_order_after_source_rebinding() {
    run(
        r#"
Channel(Text) messages = channel(3)
new Text source = concat("Я", "\0中🙂")
messages.send(source)
source = "changed"
messages.send("")
messages.send(source) on error { return 1 }
new Text first = messages.receive()
new Text empty = messages.receive()
new Text last = "old"
last = messages.receive() on error { return 2 }
output(first, "|", len(first), "|", len(empty), "|", last)
"#,
        &["Я\0中🙂|4|0|changed"],
    );
}

#[test]
fn closed_queue_drains_then_reports_closed_not_timeout_and_cleans_unread_values() {
    run(
        r#"
Channel(Text) messages = channel(3)
messages.send("one")
messages.send("two")
output(messages.close(), "|", messages.close())
new Text value = messages.receive()
output(value)
value = messages.receive_for(0ns) on error { return 1 }
output(value)
value = messages.receive_for(0ns) on error { output(timed_out) }
output(value)
messages.send("rejected") on error { output("closed") }
output(messages.try_send("rejected"))
Channel(Text) unread = channel(1)
unread.send("must be released")
unread.close()
"#,
        &[
            "true|false",
            "one",
            "two",
            "false",
            "two",
            "closed",
            "false",
        ],
    );
}

#[test]
fn timed_operations_and_nested_handlers_restore_timeout_state() {
    run(
        r#"
fn take_ready(Channel(Text) messages) returns Text { return messages.receive() }
Channel(Text) ready = channel(1)
ready.send("ready")
Channel(Text) messages = channel(1)
new Text value = "old"
value = messages.receive_for(0ns) on error {
    output(timed_out)
    output(take_ready(ready))
    output(timed_out)
    messages.close()
    messages.send("failed") on error { output(timed_out) }
    output(timed_out)
}
output(value)
Channel(Text) full = channel(1)
full.send("first")
full.send_for("second", 0ns) on error { output(timed_out) }
new Text first = full.receive()
output(first)
new Duration short = 0ns
value = full.receive_for(short) on error { output(timed_out) }
"#,
        &[
            "true", "ready", "true", "false", "true", "old", "true", "first", "true",
        ],
    );
}

#[test]
fn borrowed_channel_parameters_and_move_results_preserve_single_owner() {
    run(
        r#"
fn send(Channel(Text) messages, Text text) { messages.send(text) }
fn take_text(Channel(Text) messages) returns Text { return messages.receive() }
fn relay(move Channel(Text) messages) returns Channel(Text) { return move messages }
fn make() returns Channel(Text) { Channel(Text) messages = channel(1)
    return move messages }
Channel(Text) first = channel(2)
send(first, "Я中")
Channel(Text) moved = move first
Channel(Text) returned = relay(move moved)
output(take_text(returned))
Channel(Text) fresh = make()
send(fresh, "fresh")
output(take_text(fresh))
"#,
        &["Я中", "fresh"],
    );
}

#[test]
fn rejected_try_send_does_not_allocate_or_rescan_payload() {
    let c = generate(r#"
Channel(Text) messages = channel(1)
new Text value = "Я\0中"
output(messages.try_send(value))
new Int i = 0
while i < 1000 { if messages.try_send(value) { return 1 }
    i++ }
new Text received = messages.receive()
output(received)
messages.close()
output(messages.try_send(value))
"#).replace(
        "static void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
        "static size_t __sku_payload_allocations;\nstatic void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
    ).replace(
        "void *allocation = sk_alloc_bytes_in(region, bytes);",
        "if (++__sku_payload_allocations != 1) abort();\nvoid *allocation = sk_alloc_bytes_in(region, bytes);",
    );
    assert!(!c[c.find("int main(void)").unwrap()..].contains("strlen("));
    run_c(&checked(&c, true), &["true", "Я\0中", "false"]);
}

#[test]
fn receive_into_region_then_heap_copy_survives_clear() {
    run(
        r#"
Channel(Text) messages = channel(1)
messages.send("Я🙂")
Memory arena = memory(32kb)
new Text saved = "old"
place in arena {
    new Text value = messages.receive()
    saved = value
} on error { return 1 }
arena.reset()
output(saved)
"#,
        &["Я🙂"],
    );
}

#[test]
fn bounded_receive_failure_consumes_snapshot_but_preserves_old_destination() {
    run(
        r#"
Channel(Text) messages = channel(1)
messages.send("cannot fit")
Memory arena = memory(1b)
place in arena {
    new Text value = "old"
    value = messages.receive() on error { output("allocation failed") }
    output(value)
} on error { output("wrong handler") }
new Text saved = "unchanged"
saved = messages.receive_for(0ns) on error { output(timed_out) }
output(saved)
"#,
        &["allocation failed", "old", "true", "unchanged"],
    );
}

#[test]
fn channel_semantics_do_not_widen_payload_or_lifecycle_contracts() {
    for source in [
        "Channel(Text) messages = channel(1)\nnew Path path = \"data\"\nmessages.send(path)",
        "Channel(Text) messages = channel(1)\nChannel(Text) alias = messages",
        "Channel(Text) messages = channel(1)\nChannel(Text) moved = move messages\nmessages.send(\"bad\")",
        "Channel(Text) messages = channel(1)\nnew Text value = messages.receive_for(0ns)",
        "new Bool state = timed_out",
        "Memory arena = memory(4kb)\nChannel(Text) messages = channel(1)\nplace in arena { new Text value = \"regional\"\nmessages.send(value) }",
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
fn send_and_try_send_allocation_failures_do_not_publish_partial_values() {
    let source = r#"
Channel(Text) messages = channel(1)
messages.send("payload") on error { output("send failed") }
messages.close()
new Text value = "old"
value = messages.receive() on error { output("closed") }
output(value)
"#;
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
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe =
            support::build(&cc, &checked(&c, true), &workspace.0, &[opt, "-pthread"]).unwrap();
        support::assert_lines(
            &support::execute(&exe, &workspace.0, &["0"], ""),
            &["send failed", "closed", "old"],
        );
        support::assert_lines(
            &support::execute(&exe, &workspace.0, &["1"], ""),
            &["payload"],
        );
    }
    let c = generate(
        r#"
Channel(Text) messages = channel(1)
output(messages.try_send("payload"))
messages.close()
new Text value = "old"
value = messages.receive() on error { output("closed") }
output(value)
"#,
    )
    .replace(
        "void *allocation = sk_alloc_bytes_in(region, bytes);",
        "return NULL;\nvoid *allocation = sk_alloc_bytes_in(region, bytes);",
    );
    run_c(&checked(&c, true), &["false", "closed", "old"]);
}

#[test]
fn lost_publication_race_releases_copied_payload_and_preserves_winning_message() {
    let c = generate(r#"
Channel(Text) messages = channel(1)
output(messages.try_send("loser"))
new Text value = messages.receive()
output(value)
"#).replace(
        "bool sent = sk_channel_try_send_raw(channel, &copy);",
        "SkUnicodeTextBinding winner = sk_unicode_binding_empty(NULL);\nif (!sk_unicode_binding_assign_utf8(&winner,(const unsigned char*)\"winner\",6,SIZE_MAX,NULL)) abort();\nSkUnicodeText published = {0};\nif (!sk_unicode_payload_copy(winner.value,&published,NULL) || !sk_channel_try_send_raw(channel,&published)) abort();\nsk_unicode_binding_drop(&winner);\nbool sent = sk_channel_try_send_raw(channel, &copy);",
    );
    run_c(&checked(&c, true), &["false", "winner"]);
}

#[test]
fn fatal_constructor_partial_allocation_and_unhandled_close_unwind_existing_owners() {
    let c = generate(r#"
new Text saved = concat("old", " value")
Channel(Text) messages = channel(1)
output(saved)
"#).replace(
        "static SkChannel *sk_unicode_channel_empty(",
        "static size_t __sku_budget;\nstatic void *__sku_calloc(size_t count, size_t bytes) { if (!__sku_budget) return NULL; --__sku_budget; return calloc(count,bytes); }\nstatic SkChannel *sk_unicode_channel_empty(",
    ).replace(
        "SkChannel *channel = calloc(1,sizeof(*channel));", "SkChannel *channel = __sku_calloc(1,sizeof(*channel));",
    ).replace(
        "channel->buffer = calloc((size_t)capacity,element_size);", "channel->buffer = __sku_calloc((size_t)capacity,element_size);",
    ).replace(
        "int main(void) {", "int main(int argc, char **argv) {\n__sku_budget = argc > 1 ? (size_t)strtoull(argv[1],NULL,10) : 0;",
    );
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
                String::from_utf8_lossy(&output.stderr).contains("SC-RT-311"),
                "{output:?}"
            );
        }
        support::assert_lines(
            &support::execute(&exe, &workspace.0, &["2"], ""),
            &["old value"],
        );
    }
    let c = generate(
        r#"
Channel(Text) messages = channel(2)
messages.send("unread")
messages.send("rejected")
"#,
    ).replace("SkChannelStatus status = sk_channel_send_raw(channel, &copy, timeout_ns);", "static int __sku_sends;\nif (++__sku_sends == 2) sk_channel_close(channel);\nSkChannelStatus status = sk_channel_send_raw(channel, &copy, timeout_ns);");
    let c = checked(&c, false);
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt, "-pthread"]).unwrap();
        let output = support::execute(&exe, &workspace.0, &[], "");
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("SC-RT-314"),
            "{output:?}"
        );
    }
}

#[test]
fn channel_methods_and_timeout_handler_early_return_share_function_cleanup() {
    run(
        r#"
struct Prefix {
    Text text
    fn publish(Channel(Text) messages) { messages.send(my.text) }
}
fn empty(Channel(Text) messages) returns Bool {
    new Text value = "old"
    value = messages.receive_for(0ns) on error { return timed_out }
    return false
}
Channel(Text) messages = channel(1)
new Prefix prefix = {text = "Я\0中"}
prefix.publish(messages)
new Text value = messages.receive()
output(value, "|", empty(messages))
"#,
        &["Я\0中|true"],
    );
}

#[test]
fn explicit_borrows_and_formatted_channel_calls_keep_opaque_handle_types() {
    let source = r#"
fn observe(view Channel(Text) messages) returns Bool { return true }
fn publish(edit Channel(Text) messages) { messages.send("Я中") }
Channel(Text) messages = channel(1)
output(observe(view messages))
publish(edit messages)
new Text value = messages.receive()
output(value)
"#;
    run(source, &["true", "Я中"]);
    run(
        &v01::formatter::format_source(source).unwrap(),
        &["true", "Я中"],
    );
}

#[test]
fn restored_char_payloads_use_unicode_while_legacy_reference_stays_distinct() {
    run(
        "Channel(Char) messages = channel(1)\nmessages.send('A')\nnew Char value = messages.receive()\nmessages.close()\noutput(value)",
        &["A"],
    );
    run(
        "fn echo(Char value) returns Char { return value }\nTask(Char) task = run echo('a')\nnew Char value = wait task\noutput(value)",
        &["a"],
    );
    for source in [
        "Channel(Char) messages = channel(1)",
        "fn echo(Char text) returns Char { return text }\nTask(Char) task = run echo('a')\nnew Char text = wait task",
    ] {
        let c = v01::codegen::transpile_unicode_carrier_slice(&parse(source), Default::default())
            .unwrap();
        assert!(c.contains("uint8_t"));
    }
    let source = "Channel(Text) messages = channel(1)\nmessages.send(\"data\")\nnew Text value = messages.receive()";
    let program = parse(source);
    v01::semantic_analysis::semantic_analyze(&program).unwrap();
    let legacy = v01::codegen::transpile_program_to_c(&program);
    assert!(legacy.contains("sk_channel_create(1, sizeof(const char*))"));
    let unicode = generate(source);
    assert!(unicode.contains("SkChannel *channel = calloc(1,sizeof(*channel));"));
    assert!(
        !unicode[unicode.find("int main(void)").unwrap()..]
            .contains("sk_channel_send_or_panic_Text")
    );
}

#[test]
fn real_task_cancellation_releases_blocked_unicode_send_without_losing_queued_message() {
    let c = generate("Channel(Text) messages = channel(1)");
    let main = c.find("int main(void) {").unwrap();
    let c = format!(
        "{}{}",
        &c[..main],
        r#"
typedef struct { SkChannel *channel; SkUnicodeText value; int64_t status; } UnicodeBlockedSend;
static void __sku_blocked_send(SkTask *task, void *opaque) {
    (void)task;
    UnicodeBlockedSend *context = opaque;
    context->status = sk_channel_send_for_unicode_text(context->channel,context->value,-1);
}
int main(void) {
    int code;
    SkChannel *channel = sk_unicode_channel_create(1,&code);
    if (!channel || code) abort();
    SkUnicodeTextBinding source = sk_unicode_binding_empty(NULL);
    const unsigned char bytes[] = {0xd0,0xaf,0,0xe4,0xb8,0xad};
    if (!sk_unicode_binding_assign_utf8(&source,bytes,sizeof(bytes),SIZE_MAX,NULL)) abort();
    if (sk_channel_send_for_unicode_text(channel,source.value,-1) != SK_CHANNEL_OK) abort();
    UnicodeBlockedSend context = {channel,source.value,-1};
    SkTask task = {0};
    if (!sk_task_start(&task,__sku_blocked_send,&context)) abort();
    bool waiting = false;
    for (size_t i = 0; i < 5000 && !waiting; ++i) {
#ifdef _WIN32
        EnterCriticalSection(&task.stop_lock);
        waiting = task.wait_context == channel;
        LeaveCriticalSection(&task.stop_lock);
        if (!waiting) Sleep(1);
#else
        if (pthread_mutex_lock(&task.stop_mutex)) abort();
        waiting = task.wait_context == channel;
        if (pthread_mutex_unlock(&task.stop_mutex)) abort();
        if (!waiting) { struct timespec delay = {0,1000000}; nanosleep(&delay,NULL); }
#endif
    }
    if (!waiting) abort();
    sk_task_request_stop(&task);
    sk_task_join(&task);
    if (context.status != SK_CHANNEL_CANCELLED || channel->count != 1) abort();
    SkUnicodeTextBinding received = sk_unicode_binding_empty(NULL);
    if (sk_channel_receive_unicode_text(channel,&received,0) != SK_CHANNEL_OK) abort();
    SkUtf8View view = sk_unicode_text_view(received.value);
    if (view.info.bytes != sizeof(bytes) || view.info.scalars != 3 || memcmp(view.data,bytes,sizeof(bytes))) abort();
    sk_unicode_binding_drop(&received);
    sk_unicode_binding_drop(&source);
    sk_unicode_channel_drop(&channel);
    puts("cancelled without losing payload");
    return 0;
}
"#
    );
    run_c(&checked(&c, true), &["cancelled without losing payload"]);
}
