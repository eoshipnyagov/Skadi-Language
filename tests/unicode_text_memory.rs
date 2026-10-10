mod support;

fn runtime(source: &str) -> String {
    let c = support::generate(source);
    let main = c.find("int main(").expect("generated main");
    c[..main].to_string()
}

fn run(case: &str) {
    run_using("Memory arena = memory(1kb)", "", case);
}

fn run_using(source: &str, helpers: &str, case: &str) {
    run_runtime(runtime(source), helpers, case);
}

fn run_runtime(runtime: String, helpers: &str, case: &str) {
    let Some(cc) = support::compiler() else {
        return;
    };
    let c = runtime.replace(
        "void *allocation = sk_alloc_bytes_in(region, bytes);",
        "if (!sk_test_unicode_budget) { if (region) region->failed = true; return NULL; }\n    if (sk_test_unicode_budget != SIZE_MAX) --sk_test_unicode_budget;\n    void *allocation = sk_alloc_bytes_in(region, bytes);\n    if (allocation) ++sk_test_unicode_calls;",
    );
    let c = c.replace(
        "static void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
        "static size_t sk_test_unicode_budget = SIZE_MAX;\nstatic _Atomic size_t sk_test_unicode_calls = 0;\nstatic void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
    );
    let c = format!(
        "#include <stdatomic.h>\n{c}\n#define CHECK(expr) do {{ if (!(expr)) {{ fprintf(stderr, \"check failed at line %d: %s\\n\", __LINE__, #expr); return 1; }} }} while (0)\n{helpers}\nint main(void) {{\n{case}\nputs(\"ok\"); return 0;\n}}\n"
    );
    let c = support::check_heap_allocations_at_exit(&c).replace(
        "static size_t sk_test_allocations = 0;",
        "static _Atomic size_t sk_test_allocations = 0;",
    );
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["ok"]);
    }
}

#[test]
fn text_limits_follow_all_configured_int_widths() {
    use v01::codegen::{CodegenOptions, IntWidth, transpile_program_to_c_with_options};
    let program = support::frontend("Memory arena = memory(1kb)").unwrap();
    for (width, limit) in [
        (IntWidth::I8, 127u64),
        (IntWidth::I16, 32767),
        (IntWidth::I32, 2147483647),
        (IntWidth::I64, 9223372036854775807),
    ] {
        let c = transpile_program_to_c_with_options(
            &program,
            CodegenOptions {
                int_width: width,
                ..Default::default()
            },
        )
        .c_code;
        let main = c.find("int main(").unwrap();
        run_runtime(
            c[..main].into(),
            "",
            &format!(
                r#"
CHECK((uint64_t)sk_unicode_profile_limit(SIZE_MAX) == (UINT64_C({limit}) < (uint64_t)SIZE_MAX ? UINT64_C({limit}) : (uint64_t)SIZE_MAX));
CHECK(sk_unicode_profile_limit(7) == 7);
SkUnicodeTextBinding text = sk_unicode_binding_empty(NULL);
SkUnicodeTextError error; unsigned char bytes[128]; memset(bytes, 'x', sizeof(bytes));
if (sizeof(SkInt) == 1) {{
    CHECK(!sk_unicode_binding_assign_utf8(&text, bytes, sizeof(bytes), SIZE_MAX, &error));
    CHECK(error.kind == SK_UNICODE_TEXT_LENGTH_LIMIT && !text.value.block && !sk_test_unicode_calls);
}}
sk_unicode_binding_drop(&text);
"#
            ),
        );
    }
}

#[test]
fn concat_slice_iteration_and_symbol_conversions_preserve_nul_and_bound_cost() {
    run(r#"
SkUnicodeTextBinding left = sk_unicode_binding_empty(NULL), right = sk_unicode_binding_empty(NULL);
SkUnicodeTextBinding result = sk_unicode_binding_empty(NULL), slice = sk_unicode_binding_empty(NULL);
SkUnicodeTextError error;
const unsigned char first[] = {0xd0,0xaf,0}, second[] = {0xf0,0x90,0x8d,0x88,'A'};
CHECK(sk_unicode_binding_assign_utf8(&left, first, sizeof(first), SIZE_MAX, &error));
CHECK(sk_unicode_binding_assign_utf8(&right, second, sizeof(second), SIZE_MAX, &error));
size_t before = sk_test_unicode_calls;
CHECK(sk_unicode_binding_concat(&result, sk_unicode_argument(left.value), sk_unicode_argument(right.value), SIZE_MAX, &error));
CHECK(sk_test_unicode_calls == before + 1);
SkUnicodeTextArgument argument = sk_unicode_argument(result.value);
CHECK(argument.view.info.scalars == 4 && argument.view.info.bytes == 8);
CHECK(sk_unicode_binding_slice(&slice, argument, sk_utf8_bound_signed(1), sk_utf8_bound_unsigned(3), SIZE_MAX, &error));
CHECK(sk_unicode_text_view(slice.value).info.scalars == 2 && sk_unicode_text_view(slice.value).info.bytes == 5);
const SkUnicodeTextBlock *old = result.value.block;
CHECK(!sk_unicode_binding_concat(&result, argument, argument, 15, &error) && result.value.block == old);
before = sk_test_unicode_calls;
SkUnicodeTextIterator iterator = {argument.view, 0}; uint32_t symbol;
const uint32_t expected[] = {0x42f,0,0x10348,'A'};
for (size_t i = 0; i < 4; ++i) CHECK(sk_unicode_next(&iterator, &symbol, NULL) && symbol == expected[i]);
symbol = 777;
CHECK(!sk_unicode_next(&iterator, &symbol, NULL) && symbol == 777 && sk_test_unicode_calls == before);
CHECK(sk_unicode_binding_slice(&result, argument, sk_utf8_bound_signed(1), sk_utf8_bound_signed(2), SIZE_MAX, &error));
CHECK(sk_unicode_single_symbol(sk_unicode_argument(result.value), &symbol, NULL) && symbol == 0);
CHECK(sk_unicode_binding_symbol(&left, 0x10348, SIZE_MAX, &error));
CHECK(sk_unicode_single_symbol(sk_unicode_argument(left.value), &symbol, NULL) && symbol == 0x10348);
old = left.value.block;
CHECK(!sk_unicode_binding_symbol(&left, 0xd800, SIZE_MAX, &error) && left.value.block == old);
CHECK(sk_unicode_binding_slice(&right, sk_unicode_argument(right.value), sk_utf8_bound_unsigned(UINT64_MAX), sk_utf8_bound_unsigned(UINT64_MAX), SIZE_MAX, &error));
CHECK(!right.value.block);
CHECK(sk_unicode_compare(sk_unicode_argument(result.value), sk_unicode_argument(left.value)) < 0);
sk_unicode_binding_drop(&left); sk_unicode_binding_drop(&right);
sk_unicode_binding_drop(&result); sk_unicode_binding_drop(&slice);
"#);
}

#[test]
fn length_aware_io_validates_across_chunks_and_preserves_targets_on_failure() {
    run(r#"
SkUnicodeTextBinding text = sk_unicode_binding_empty(NULL), loaded = sk_unicode_binding_empty(NULL);
SkUnicodeTextError error;
unsigned char data[4102]; memset(data, 'a', 4095);
memcpy(data + 4095, "\xf0\x90\x8d\x88\0\xd0\xaf", 7);
CHECK(sk_unicode_binding_assign_utf8(&text, data, sizeof(data), SIZE_MAX, &error));
FILE *file = tmpfile(); CHECK(file != NULL);
CHECK(sk_unicode_write(file, sk_unicode_argument(text.value), &error));
CHECK(fflush(file) == 0); rewind(file);
CHECK(sk_unicode_read_all(file, &loaded, sizeof(data), &error));
SkUtf8View view = sk_unicode_text_view(loaded.value); uint32_t scalar;
CHECK(view.info.bytes == sizeof(data) && view.info.scalars == 4098);
CHECK(memcmp(view.data, data, sizeof(data)) == 0);
CHECK(sk_utf8_at(&view, 4096, &scalar, NULL, NULL) && scalar == 0);
CHECK(sk_utf8_at(&view, 4097, &scalar, NULL, NULL) && scalar == 0x42f);
const SkUnicodeTextBlock *old = loaded.value.block;
rewind(file); CHECK(!sk_unicode_read_all(file, &loaded, sizeof(data) - 1, &error));
CHECK(error.kind == SK_UNICODE_TEXT_LENGTH_LIMIT && loaded.value.block == old);
rewind(file); sk_test_unicode_budget = 2;
CHECK(!sk_unicode_read_all(file, &loaded, SIZE_MAX, &error));
CHECK(error.kind == SK_UNICODE_TEXT_NO_MEMORY && loaded.value.block == old);
rewind(file); sk_test_unicode_budget = 0;
CHECK(!sk_unicode_read_all(file, &loaded, SIZE_MAX, &error));
CHECK(error.kind == SK_UNICODE_TEXT_NO_MEMORY && loaded.value.block == old);
sk_test_unicode_budget = SIZE_MAX; CHECK(fclose(file) == 0);
file = tmpfile(); CHECK(file != NULL);
CHECK(fwrite("a\x80", 1, 2, file) == 2); rewind(file);
CHECK(!sk_unicode_read_all(file, &loaded, SIZE_MAX, &error));
CHECK(error.kind == SK_UNICODE_TEXT_INVALID_UTF8 && error.byte_offset == 1 && loaded.value.block == old);
rewind(file); sk_test_unicode_budget = 1;
CHECK(!sk_unicode_read_all(file, &loaded, SIZE_MAX, &error));
CHECK(error.kind == SK_UNICODE_TEXT_INVALID_UTF8 && loaded.value.block == old);
sk_test_unicode_budget = SIZE_MAX; CHECK(fclose(file) == 0);
file = tmpfile(); CHECK(file != NULL);
CHECK(sk_unicode_read_all(file, &loaded, 0, &error) && !loaded.value.block);
CHECK(fclose(file) == 0);
sk_unicode_binding_drop(&text); sk_unicode_binding_drop(&loaded);
"#);
}

#[test]
fn derived_values_keep_checkpoint_metadata_at_growing_sizes_without_read_allocations() {
    run(r#"
const size_t counts[] = {0,1,63,64,65,127,128,129,4096,65536};
for (size_t sample = 0; sample < sizeof(counts) / sizeof(counts[0]); ++sample) {
    size_t count = counts[sample], length = count * 2;
    unsigned char *data = malloc(length ? length : 1); CHECK(data != NULL);
    for (size_t i = 0; i < count; ++i) { data[2*i] = 0xd0; data[2*i+1] = 0xaf; }
    SkUnicodeTextBinding source = sk_unicode_binding_empty(NULL), joined = sk_unicode_binding_empty(NULL);
    SkUnicodeTextBinding sliced = sk_unicode_binding_empty(NULL); SkUnicodeTextError error;
    size_t before = sk_test_unicode_calls;
    CHECK(sk_unicode_binding_assign_utf8(&source, data, length, SIZE_MAX, &error));
    CHECK(sk_test_unicode_calls == before + (count != 0));
    before = sk_test_unicode_calls;
    SkUnicodeTextArgument arg = sk_unicode_argument(source.value);
    CHECK(sk_unicode_binding_concat(&joined, arg, arg, SIZE_MAX, &error));
    CHECK(sk_test_unicode_calls == before + (count != 0));
    SkUtf8View view = sk_unicode_text_view(joined.value);
    CHECK(view.info.bytes == length * 2 && view.info.scalars == count * 2);
    before = sk_test_unicode_calls;
    SkUnicodeTextIterator iterator = {view,0}; uint32_t scalar; size_t seen = 0;
    while (sk_unicode_next(&iterator, &scalar, NULL)) { CHECK(scalar == 0x42f); ++seen; }
    CHECK(seen == count * 2 && sk_test_unicode_calls == before);
    for (size_t i = 0; i < view.info.scalars; i += 17) {
        size_t decoded;
        CHECK(sk_utf8_at(&view, i, &scalar, &decoded, NULL) && scalar == 0x42f && decoded <= 64);
    }
    CHECK(sk_test_unicode_calls == before);
    CHECK(sk_unicode_binding_slice(&sliced, sk_unicode_argument(joined.value), sk_utf8_bound_unsigned(count / 2), sk_utf8_bound_unsigned(count), SIZE_MAX, &error));
    sk_unicode_binding_drop(&source); sk_unicode_binding_drop(&joined); free(data);
    view = sk_unicode_text_view(sliced.value);
    CHECK(view.info.scalars == count - count / 2 && view.info.bytes == view.info.scalars * 2);
    if (view.info.scalars) CHECK(sk_utf8_at(&view, view.info.scalars - 1, &scalar, NULL, NULL) && scalar == 0x42f);
    sk_unicode_binding_drop(&sliced);
}
"#);
}

#[test]
fn region_list_growth_failure_after_payload_copy_preserves_existing_slots() {
    run(r#"
SkMemoryRegion region; CHECK(sk_mem_region_init(&region, 4096, false, false));
SkUnicodeTextList list = sk_unicode_list_empty(&region);
SkUnicodeTextBinding value = sk_unicode_binding_empty(NULL); SkUnicodeTextError error;
CHECK(sk_unicode_binding_assign_utf8(&value, (const unsigned char*)"x", 1, SIZE_MAX, &error));
for (size_t i = 0; i < 4; ++i) CHECK(sk_unicode_list_push(&list, value.value, &error));
CHECK(list.length == list.capacity && list.capacity == 4);
SkUnicodeText *old_data = list.data;
const SkUnicodeTextBlock *old_slot = list.data[0].block;
size_t block_size; CHECK(sk_unicode_text_size(value.value.block->info, &block_size, &error));
region.current->capacity = sk_mem_align_up(region.current->offset, sizeof(SkMemoryAlignment)) + sizeof(SkAllocHeader) + block_size;
CHECK(!sk_unicode_list_push(&list, value.value, &error));
CHECK(error.kind == SK_UNICODE_TEXT_NO_MEMORY && region.failed);
CHECK(list.length == 4 && list.capacity == 4 && list.data == old_data && list.data[0].block == old_slot);
CHECK(sk_unicode_text_view(list.data[3]).info.bytes == 1);
sk_mem_region_clear(&region); sk_unicode_list_drop(&list);
sk_mem_region_destroy(&region); sk_unicode_binding_drop(&value);
"#);
}

#[test]
fn unicode_payloads_cross_real_tasks_and_channels_with_metadata_intact() {
    run_using(
        "Channel(Text) messages = channel(1)\nmessages.close()",
        r#"
typedef struct { SkUnicodeText captured, returned; SkChannel *channel; int status; } Context;
static void unicode_worker(SkTask *task, void *opaque) {
    (void)task;
    Context *context = opaque;
    SkUtf8View view = sk_unicode_text_view(context->captured);
    uint32_t scalar;
    if (view.info.bytes != 7 || view.info.scalars != 3 || !sk_utf8_at(&view, 1, &scalar, NULL, NULL) || scalar != 0) {
        context->status = 1; return;
    }
    if (sk_channel_send_for_unicode_text(context->channel, context->captured, -1) != SK_CHANNEL_OK) {
        context->status = 2; return;
    }
    context->returned = context->captured;
    context->captured.block = NULL;
}

"#,
        r#"
SkChannel *channel = sk_channel_create(1, sizeof(SkUnicodeText));
channel->drop_value = sk_unicode_payload_drop;
SkMemoryRegion region; CHECK(sk_mem_region_init(&region, 4096, false, false));
SkUnicodeTextBinding source = sk_unicode_binding_empty(&region), received = sk_unicode_binding_empty(NULL);
SkUnicodeTextError error;
const unsigned char input[] = {0xd0,0xaf,0,0xf0,0x90,0x8d,0x88};
CHECK(sk_unicode_binding_assign_utf8(&source, input, sizeof(input), SIZE_MAX, &error));
Context contexts[5] = {0}; SkTask tasks[5] = {0};
for (size_t i = 0; i < 5; ++i) {
    contexts[i].channel = channel;
    CHECK(sk_unicode_payload_copy(source.value, &contexts[i].captured, &error));
}
sk_mem_region_clear(&region); sk_unicode_binding_drop(&source); sk_mem_region_destroy(&region);
for (size_t i = 0; i < 5; ++i) CHECK(sk_task_start(&tasks[i], unicode_worker, &contexts[i]));
for (size_t i = 0; i < 5; ++i) {
    CHECK(sk_channel_receive_unicode_text(channel, &received, -1) == SK_CHANNEL_OK);
    SkUtf8View view = sk_unicode_text_view(received.value);
    CHECK(view.info.scalars == 3 && view.info.bytes == 7 && memcmp(view.data, input, 7) == 0);
}
for (size_t i = 0; i < 5; ++i) {
    sk_task_join(&tasks[i]);
    CHECK(contexts[i].status == 0 && !contexts[i].captured.block);
    CHECK(sk_unicode_text_view(contexts[i].returned).info.scalars == 3);
    sk_unicode_payload_drop(&contexts[i].returned);
}
CHECK(sk_channel_try_send_unicode_text(channel, received.value));
size_t before = sk_test_unicode_calls;
for (size_t i = 0; i < 50; ++i) CHECK(!sk_channel_try_send_unicode_text(channel, received.value));
CHECK(before == sk_test_unicode_calls);
CHECK(sk_channel_close(channel));
CHECK(!sk_channel_try_send_unicode_text(channel, received.value) && before == sk_test_unicode_calls);
sk_channel_destroy(channel); sk_unicode_binding_drop(&received);
"#,
    );
}

#[test]
fn channel_failures_preserve_target_and_release_consumed_snapshots() {
    run_using(
        "Channel(Text) messages = channel(1)\nmessages.close()",
        "",
        r#"
SkChannel *channel = sk_channel_create(1, sizeof(SkUnicodeText));
channel->drop_value = sk_unicode_payload_drop;
SkMemoryRegion region; CHECK(sk_mem_region_init(&region, 4096, false, false));
SkUnicodeTextBinding source = sk_unicode_binding_empty(NULL), target = sk_unicode_binding_empty(&region);
SkUnicodeTextError error;
CHECK(sk_unicode_binding_assign_utf8(&source, (const unsigned char*)"new", 3, SIZE_MAX, &error));
CHECK(sk_unicode_binding_assign_utf8(&target, (const unsigned char*)"old", 3, SIZE_MAX, &error));
const SkUnicodeTextBlock *old = target.value.block;
CHECK(sk_channel_receive_unicode_text(channel, &target, 0) == SK_CHANNEL_TIMED_OUT);
CHECK(target.value.block == old);
sk_test_unicode_budget = 0;
CHECK(sk_channel_send_for_unicode_text(channel, source.value, 0) == SK_CHANNEL_NO_MEMORY && channel->count == 0);
sk_test_unicode_budget = SIZE_MAX;
CHECK(sk_channel_try_send_unicode_text(channel, source.value) && channel->count == 1);
sk_test_unicode_budget = 0;
CHECK(sk_channel_receive_unicode_text(channel, &target, 0) == SK_CHANNEL_NO_MEMORY);
CHECK(target.value.block == old && channel->count == 0 && region.failed);
sk_test_unicode_budget = SIZE_MAX; sk_mem_clear_failure(&region);
CHECK(sk_channel_close(channel));
CHECK(sk_channel_send_for_unicode_text(channel, source.value, 0) == SK_CHANNEL_CLOSED);
CHECK(sk_channel_receive_unicode_text(channel, &target, 0) == SK_CHANNEL_CLOSED && target.value.block == old);
sk_channel_destroy(channel); sk_unicode_binding_drop(&source);
sk_mem_region_destroy(&region); sk_unicode_binding_drop(&target);
"#,
    );
}

#[test]
fn compound_field_copy_unwinds_partial_failure_and_retains_nul_metadata() {
    run_using(
        "Memory arena = memory(1kb)",
        r#"
typedef struct { SkUnicodeTextBinding name, description; } Record;
static Record record_empty(SkMemoryRegion *region) {
    return (Record){sk_unicode_binding_empty(region), sk_unicode_binding_empty(region)};
}
static void record_drop(Record *record) {
    sk_unicode_binding_drop(&record->description); sk_unicode_binding_drop(&record->name);
}
static bool record_copy(Record *out, const Record *source, SkUnicodeTextError *error) {
    Record fresh = record_empty(out->name.region);
    if (!sk_unicode_binding_copy(&fresh.name, source->name.value, error) ||
        !sk_unicode_binding_copy(&fresh.description, source->description.value, error)) {
        record_drop(&fresh); return false;
    }
    record_drop(out); *out = fresh; return true;
}
"#,
        r#"
Record source = record_empty(NULL), destination = record_empty(NULL); SkUnicodeTextError error;
const unsigned char value[] = {0xd0,0xaf,0,'x'};
CHECK(sk_unicode_binding_assign_utf8(&source.name, value, sizeof(value), SIZE_MAX, &error));
CHECK(sk_unicode_binding_assign_utf8(&source.description, value, sizeof(value), SIZE_MAX, &error));
CHECK(sk_unicode_binding_assign_utf8(&destination.name, (const unsigned char*)"old", 3, SIZE_MAX, &error));
const SkUnicodeTextBlock *old = destination.name.value.block;
sk_test_unicode_budget = 1;
CHECK(!record_copy(&destination, &source, &error));
CHECK(destination.name.value.block == old && !destination.description.value.block);
sk_test_unicode_budget = SIZE_MAX;
CHECK(record_copy(&destination, &source, &error)); record_drop(&source);
SkUtf8View view = sk_unicode_text_view(destination.description.value);
CHECK(view.info.bytes == sizeof(value) && view.info.scalars == 3 && memcmp(view.data, value, sizeof(value)) == 0);
record_drop(&destination);
"#,
    );
}

#[test]
fn carrier_and_memory_bridge_are_emitted_once_with_symbol_codec() {
    let c =
        support::generate("Memory arena = memory(1kb)\nnew Symbol letter = \"A\"\noutput(letter)");
    assert_eq!(c.matches("static bool sk_utf8_measure(").count(), 1);
    assert_eq!(
        c.matches("static void *sk_unicode_memory_allocate(void *context, size_t bytes) {")
            .count(),
        1
    );
    assert!(c.contains("sk_unicode_binding_take"));
    assert!(!support::generate("new Int value = 1").contains("SkUnicodeTextBlock"));
}

#[test]
fn region_binding_transfers_keep_allocator_and_survive_growth_clear_cleanup() {
    run(r#"
SkMemoryRegion region; CHECK(sk_mem_region_init(&region, 256, true, false));
CHECK(!sk_unicode_memory_allocate(&region, SIZE_MAX - sizeof(SkAllocHeader)));
CHECK(region.failed && !region.first.next && region.first.offset == 0);
sk_mem_clear_failure(&region);
SkUnicodeTextBinding source = sk_unicode_binding_empty(NULL);
SkUnicodeTextBinding placed = sk_unicode_binding_empty(&region);
SkUnicodeTextBinding escaped = sk_unicode_binding_empty(NULL);
SkUnicodeTextError error;
const unsigned char input[] = {'A',0,0xd0,0xaf,0xf0,0x90,0x8d,0x88};
CHECK(sk_unicode_binding_assign_utf8(&source, input, sizeof(input), SIZE_MAX, &error));
CHECK(sk_unicode_binding_take(&placed, &source, &error));
CHECK(!source.value.block && placed.value.block->allocator.context == &region);
CHECK(sk_unicode_binding_copy(&escaped, placed.value, &error));
unsigned char large[4096]; memset(large, 'x', sizeof(large));
CHECK(sk_unicode_binding_assign_utf8(&placed, large, sizeof(large), SIZE_MAX, &error));
CHECK(region.first.next != NULL);
sk_mem_region_clear(&region);
sk_unicode_binding_drop(&placed); sk_unicode_binding_drop(&placed);
SkUtf8View view = sk_unicode_text_view(escaped.value);
CHECK(view.info.bytes == sizeof(input) && view.info.scalars == 4);
CHECK(memcmp(view.data, input, sizeof(input)) == 0);
sk_unicode_binding_drop(&source); sk_unicode_binding_drop(&escaped);
sk_mem_region_destroy(&region);

SkMemoryRegion tiny; CHECK(sk_mem_region_init(&tiny, 64, false, false));
SkUnicodeTextBinding empty = sk_unicode_binding_empty(&tiny);
source = sk_unicode_binding_empty(NULL);
CHECK(sk_unicode_binding_assign_utf8(&source, input, sizeof(input), SIZE_MAX, &error));
const SkUnicodeTextBlock *original = source.value.block;
CHECK(!sk_unicode_binding_take(&empty, &source, &error));
CHECK(error.kind == SK_UNICODE_TEXT_NO_MEMORY && tiny.failed);
CHECK(!empty.value.block && empty.region == &tiny && source.value.block == original);
sk_unicode_binding_drop(&empty); sk_unicode_binding_drop(&source); sk_mem_region_destroy(&tiny);
"#);
}

#[test]
fn nested_read_guards_keep_replaced_backing_and_parameter_return_independent() {
    run(r#"
SkUnicodeTextBinding caller = sk_unicode_binding_empty(NULL);
SkUnicodeTextBinding result = sk_unicode_binding_empty(NULL);
SkUnicodeTextError error;
const unsigned char original[] = {'A',0,0xd0,0xaf};
CHECK(sk_unicode_binding_assign_utf8(&caller, original, sizeof(original), SIZE_MAX, &error));
SkTempEntry outer_entries[2], inner_entries[2]; SkTempFrame outer, inner;
sk_temp_begin(&outer, outer_entries, 2);
size_t before = sk_test_unicode_calls;
SkUnicodeTextArgument outer_arg = sk_unicode_argument_guard(sk_unicode_argument(caller.value));
SkUnicodeTextBinding parameter = sk_unicode_binding_parameter(outer_arg, NULL);
CHECK(sk_test_unicode_calls == before);
sk_temp_begin(&inner, inner_entries, 2);
SkUnicodeTextArgument inner_arg = sk_unicode_argument_guard(sk_unicode_argument(caller.value));
CHECK(sk_unicode_binding_assign_utf8(&caller, (const unsigned char*)"new", 3, SIZE_MAX, &error));
CHECK(memcmp(inner_arg.view.data, original, sizeof(original)) == 0);
sk_temp_end(&inner);
CHECK(memcmp(outer_arg.view.data, original, sizeof(original)) == 0);
CHECK(sk_unicode_binding_take(&result, &parameter, &error));
CHECK(result.value.block != outer_arg.block && !parameter.value.block);
sk_temp_end(&outer);
CHECK(sk_text_readers == 0);
CHECK(memcmp(sk_unicode_text_view(result.value).data, original, sizeof(original)) == 0);

sk_temp_begin(&outer, outer_entries, 2);
parameter = sk_unicode_binding_parameter(sk_unicode_argument_guard(sk_unicode_argument(caller.value)), NULL);
CHECK(sk_unicode_binding_assign_utf8(&parameter, original, sizeof(original), SIZE_MAX, &error));
CHECK(!parameter.borrowed && parameter.value.block != caller.value.block);
sk_unicode_binding_drop(&parameter); sk_temp_end(&outer);
CHECK(sk_unicode_text_view(caller.value).info.scalars == 3);
sk_unicode_binding_drop(&caller); sk_unicode_binding_drop(&result);
"#);
}

#[test]
fn lists_copy_slots_metadata_and_pop_without_losing_ownership() {
    run(r#"
SkUnicodeTextBinding value = sk_unicode_binding_empty(NULL), popped = sk_unicode_binding_empty(NULL);
SkUnicodeTextList list = sk_unicode_list_empty(NULL), copy = sk_unicode_list_empty(NULL);
SkUnicodeTextError error;
const unsigned char input[] = {0xd0,0xaf,0,0xf0,0x90,0x8d,0x88};
CHECK(sk_unicode_binding_assign_utf8(&value, input, sizeof(input), SIZE_MAX, &error));
for (size_t i = 0; i < 65; ++i) CHECK(sk_unicode_list_push(&list, value.value, &error));
CHECK(list.length == 65 && list.capacity >= 65);
CHECK(sk_unicode_list_copy(&copy, &list, &error));
CHECK(copy.data != list.data && copy.data[0].block == list.data[0].block);
CHECK(sk_unicode_list_set(&list, 1, list.data[0], &error));
size_t before = sk_test_unicode_calls;
for (size_t i = 0; i < list.length; ++i) {
    SkUtf8View view = sk_unicode_text_view(list.data[i]); uint32_t scalar;
    CHECK(view.info.scalars == 3 && view.info.bytes == 7);
    CHECK(sk_utf8_at(&view, 1, &scalar, NULL, NULL) && scalar == 0);
}
CHECK(before == sk_test_unicode_calls);
CHECK(sk_unicode_list_pop(&list, &popped, &error));
CHECK(list.length == 64 && sk_test_unicode_calls == before);
sk_unicode_list_drop(&list); sk_unicode_binding_drop(&value);
CHECK(memcmp(sk_unicode_text_view(popped.value).data, input, sizeof(input)) == 0);
CHECK(sk_unicode_text_view(copy.data[64]).info.scalars == 3);
sk_unicode_list_drop(&copy); sk_unicode_binding_drop(&popped);

SkMemoryRegion region; CHECK(sk_mem_region_init(&region, 256, true, false));
list = sk_unicode_list_empty(&region);
value = sk_unicode_binding_empty(NULL);
CHECK(sk_unicode_binding_assign_utf8(&value, input, sizeof(input), SIZE_MAX, &error));
for (size_t i = 0; i < 65; ++i) CHECK(sk_unicode_list_push(&list, value.value, &error));
CHECK(region.first.next != NULL);
CHECK(sk_unicode_list_pop(&list, &popped, &error));
sk_mem_region_destroy(&region);
sk_unicode_list_drop(&list);
CHECK(sk_unicode_text_view(popped.value).info.scalars == 3);
sk_unicode_binding_drop(&popped); sk_unicode_binding_drop(&value);
"#);
}

#[test]
fn shared_slots_keep_guarded_reads_and_sorting_value_semantics() {
    run(r#"
SkUnicodeTextList words = sk_unicode_list_empty(NULL), original = sk_unicode_list_empty(NULL);
SkUnicodeTextBinding value = sk_unicode_binding_empty(NULL); SkUnicodeTextError error;
const char *inputs[] = {"cat","dog","a","ox"}, *sorted[] = {"a","ox","cat","dog"};
for (size_t i = 0; i < 4; ++i) {
    CHECK(sk_unicode_binding_assign_utf8(&value, (const unsigned char*)inputs[i], strlen(inputs[i]), SIZE_MAX, &error));
    CHECK(sk_unicode_list_push(&words, value.value, &error));
}
size_t before = sk_test_unicode_calls;
CHECK(sk_unicode_list_copy(&original, &words, &error) && sk_test_unicode_calls == before + 1);
before = sk_test_unicode_calls;
for (size_t i = 1; i < words.length; ++i) {
    size_t j = i;
    while (j) {
        SkTempFrame frame; SkTempEntry entries[2]; sk_temp_begin(&frame, entries, 2);
        SkUnicodeTextArgument left = sk_unicode_argument_guard(sk_unicode_argument(words.data[j - 1]));
        SkUnicodeTextArgument right = sk_unicode_argument_guard(sk_unicode_argument(words.data[j]));
        int order = left.view.info.scalars > right.view.info.scalars ? 1 :
            left.view.info.scalars < right.view.info.scalars ? -1 : sk_unicode_compare(left, right);
        if (order <= 0) { sk_temp_end(&frame); break; }
        SkUnicodeText saved = words.data[j - 1];
        CHECK(sk_unicode_list_set(&words, j - 1, words.data[j], &error));
        CHECK(sk_unicode_list_set(&words, j, saved, &error));
        sk_temp_end(&frame); --j;
    }
}
CHECK(sk_test_unicode_calls == before);
for (size_t i = 0; i < 4; ++i) {
    CHECK(strcmp((const char*)sk_unicode_text_view(words.data[i]).data, sorted[i]) == 0);
    CHECK(strcmp((const char*)sk_unicode_text_view(original.data[i]).data, inputs[i]) == 0);
}
sk_unicode_list_drop(&original);
SkTempFrame outer, inner; SkTempEntry outer_entries[2], inner_entries[2];
sk_temp_begin(&outer, outer_entries, 2);
SkUnicodeTextArgument outer_arg = sk_unicode_argument_guard(sk_unicode_argument(words.data[0]));
sk_temp_begin(&inner, inner_entries, 2);
SkUnicodeTextArgument inner_arg = sk_unicode_argument_guard(sk_unicode_argument(words.data[0]));
CHECK(sk_unicode_list_set(&words, 0, words.data[1], &error));
sk_unicode_list_drop(&words);
CHECK(inner_arg.view.data[0] == 'a'); sk_temp_end(&inner);
CHECK(outer_arg.view.data[0] == 'a'); sk_temp_end(&outer);
CHECK(!sk_text_readers);
sk_unicode_binding_drop(&value);
"#);
}

#[test]
fn retired_and_saturated_slot_references_clone_instead_of_being_revived_or_wrapped() {
    run(r#"
SkUnicodeTextList source = sk_unicode_list_empty(NULL), target = sk_unicode_list_empty(NULL);
SkUnicodeTextBinding value = sk_unicode_binding_empty(NULL); SkUnicodeTextError error;
CHECK(sk_unicode_binding_assign_utf8(&value, (const unsigned char*)"word", 4, SIZE_MAX, &error));
CHECK(sk_unicode_list_push(&source, value.value, &error));
SkUnicodeText borrowed = source.data[0]; SkUnicodeTextSlot *slot = sk_unicode_slot_owner(borrowed);
CHECK(slot != NULL);
slot->references = SIZE_MAX;
CHECK(sk_unicode_list_push(&target, borrowed, &error));
CHECK(target.data[0].block != borrowed.block && slot->references == SIZE_MAX);
slot->references = 1; sk_unicode_list_drop(&target);
SkTempFrame frame; SkTempEntry entries[2]; sk_temp_begin(&frame, entries, 2);
sk_temp_read_text((const char*)borrowed.block);
sk_unicode_list_drop(&source);
CHECK(slot->references == 0);
CHECK(sk_unicode_list_push(&target, borrowed, &error));
CHECK(target.data[0].block != borrowed.block);
sk_temp_end(&frame);
CHECK(sk_unicode_text_view(target.data[0]).info.bytes == 4);
CHECK(memcmp(sk_unicode_text_view(target.data[0]).data, "word", 4) == 0);
sk_unicode_list_drop(&target); sk_unicode_binding_drop(&value);
"#);
}

#[test]
fn retained_slot_is_released_on_failed_growth_and_pop_ownership_can_be_reinserted() {
    run(r#"
SkUnicodeTextList list = sk_unicode_list_empty(NULL);
SkUnicodeTextBinding value = sk_unicode_binding_empty(NULL), popped = sk_unicode_binding_empty(NULL);
SkUnicodeTextError error;
CHECK(sk_unicode_binding_assign_utf8(&value, (const unsigned char*)"word", 4, SIZE_MAX, &error));
for (size_t i = 0; i < 4; ++i) CHECK(sk_unicode_list_push(&list, value.value, &error));
SkUnicodeTextSlot *slot = sk_unicode_slot_owner(list.data[0]); CHECK(slot && slot->references == 1);
SkUnicodeText *array = list.data; sk_test_unicode_budget = 0;
CHECK(!sk_unicode_list_push(&list, list.data[0], &error));
CHECK(error.kind == SK_UNICODE_TEXT_NO_MEMORY && list.data == array && list.length == 4 && slot->references == 1);
sk_test_unicode_budget = SIZE_MAX;
size_t before = sk_test_unicode_calls;
CHECK(sk_unicode_list_pop(&list, &popped, &error));
CHECK(sk_unicode_list_push(&list, popped.value, &error));
CHECK(sk_test_unicode_calls == before);
sk_unicode_binding_drop(&popped);
CHECK(memcmp(sk_unicode_text_view(list.data[3]).data, "word", 4) == 0);
CHECK(sk_unicode_binding_assign_utf8(&popped, (const unsigned char*)"changed", 7, SIZE_MAX, &error));
CHECK(sk_unicode_list_pop(&list, &popped, &error));
CHECK(sk_unicode_binding_assign_utf8(&popped, (const unsigned char*)"next", 4, SIZE_MAX, &error));
sk_unicode_binding_drop(&popped); sk_unicode_list_drop(&list); sk_unicode_binding_drop(&value);
"#);
}

#[test]
fn region_reuse_keeps_cross_region_copies_independent() {
    run(r#"
SkMemoryRegion first, second;
CHECK(sk_mem_region_init(&first, 4096, false, false) && sk_mem_region_init(&second, 4096, false, false));
SkUnicodeTextBinding value = sk_unicode_binding_empty(&first);
SkUnicodeTextList source = sk_unicode_list_empty(&first), same = sk_unicode_list_empty(&first);
SkUnicodeTextList other = sk_unicode_list_empty(&second), heap = sk_unicode_list_empty(NULL);
SkUnicodeTextError error; const unsigned char bytes[] = {0xd0,0xaf,0,'x'};
CHECK(sk_unicode_binding_assign_utf8(&value, bytes, sizeof(bytes), SIZE_MAX, &error));
size_t before = sk_test_unicode_calls;
CHECK(sk_unicode_list_push(&source, value.value, &error));
CHECK(source.data[0].block == value.value.block && sk_test_unicode_calls == before + 1);
before = sk_test_unicode_calls;
CHECK(sk_unicode_list_copy(&same, &source, &error) && same.data != source.data);
CHECK(same.data[0].block == source.data[0].block && sk_test_unicode_calls == before + 1);
first.failed = true;
CHECK(!sk_unicode_list_set(&same, 0, same.data[0], &error) && error.kind == SK_UNICODE_TEXT_NO_MEMORY);
CHECK(!sk_unicode_list_copy(&same, &same, &error) && error.kind == SK_UNICODE_TEXT_NO_MEMORY);
sk_mem_clear_failure(&first);
CHECK(sk_unicode_list_copy(&other, &source, &error));
CHECK(other.data[0].block != source.data[0].block && other.data[0].block->allocator.context == &second);
CHECK(sk_unicode_list_copy(&heap, &source, &error));
sk_mem_region_clear(&first); sk_unicode_list_drop(&same); sk_unicode_list_drop(&source);
sk_unicode_binding_drop(&value); sk_mem_region_destroy(&first);
CHECK(memcmp(sk_unicode_text_view(other.data[0]).data, bytes, sizeof(bytes)) == 0);
sk_mem_region_destroy(&second); sk_unicode_list_drop(&other);
CHECK(sk_unicode_text_view(heap.data[0]).info.scalars == 3);
sk_unicode_list_drop(&heap);
"#);
}

#[test]
fn shared_slot_references_are_safe_across_five_real_tasks() {
    run_using(
        "Channel(Text) messages = channel(1)\nmessages.close()",
        r#"
typedef struct { SkUnicodeTextList source; int status; } SharedContext;
static int share_loop(SharedContext *context) {
    for (size_t i = 0; i < 500; ++i) {
        SkUnicodeTextList copy = sk_unicode_list_empty(NULL);
        CHECK(sk_unicode_list_copy(&copy, &context->source, NULL));
        SkTempFrame frame; SkTempEntry entries[2]; sk_temp_begin(&frame, entries, 2);
        SkUnicodeText first = copy.data[0];
        SkUnicodeTextArgument held = sk_unicode_argument_guard(sk_unicode_argument(first));
        CHECK(sk_unicode_list_set(&copy, 0, copy.data[1], NULL));
        CHECK(sk_unicode_list_set(&copy, 1, first, NULL));
        sk_unicode_list_drop(&copy);
        CHECK(held.view.info.bytes == 3 && held.view.data[0] == 'a' && held.view.data[1] == 0 && held.view.data[2] == 'b');
        sk_temp_end(&frame);
    }
    return 0;
}
static void share_worker(SkTask *task, void *opaque) {
    (void)task; SharedContext *context = opaque;
    context->status = share_loop(context); sk_unicode_list_drop(&context->source);
}
"#,
        r#"
CHECK(SK_UNICODE_SHARED_THREADS == 1);
SkUnicodeTextList source = sk_unicode_list_empty(NULL);
SkUnicodeTextBinding value = sk_unicode_binding_empty(NULL); SkUnicodeTextError error;
const unsigned char bytes[] = {'a',0,'b'};
CHECK(sk_unicode_binding_assign_utf8(&value, bytes, sizeof(bytes), SIZE_MAX, &error));
CHECK(sk_unicode_list_push(&source, value.value, &error));
CHECK(sk_unicode_list_push(&source, value.value, &error));
sk_unicode_binding_drop(&value);
SharedContext contexts[5] = {0}; SkTask tasks[5] = {0};
for (size_t i = 0; i < 5; ++i) {
    contexts[i].source = sk_unicode_list_empty(NULL);
    CHECK(sk_unicode_list_copy(&contexts[i].source, &source, &error));
}
sk_unicode_list_drop(&source);
for (size_t i = 0; i < 5; ++i) CHECK(sk_task_start(&tasks[i], share_worker, &contexts[i]));
for (size_t i = 0; i < 5; ++i) { sk_task_join(&tasks[i]); CHECK(contexts[i].status == 0); }
"#,
    );
}

#[test]
fn injected_failures_do_not_commit_bindings_lists_or_payloads() {
    run(r#"
SkUnicodeTextBinding value = sk_unicode_binding_empty(NULL), destination = sk_unicode_binding_empty(NULL);
SkUnicodeTextList list = sk_unicode_list_empty(NULL), copy = sk_unicode_list_empty(NULL);
SkUnicodeTextError error;
CHECK(sk_unicode_binding_assign_utf8(&value, (const unsigned char*)"source", 6, SIZE_MAX, &error));
CHECK(sk_unicode_binding_assign_utf8(&destination, (const unsigned char*)"old", 3, SIZE_MAX, &error));
CHECK(sk_unicode_list_push(&list, destination.value, &error));
CHECK(sk_unicode_list_push(&copy, destination.value, &error));
const SkUnicodeTextBlock *old = destination.value.block, *slot = list.data[0].block, *copy_slot = copy.data[0].block;
sk_test_unicode_budget = 0;
CHECK(!sk_unicode_binding_copy(&destination, value.value, &error));
CHECK(destination.value.block == old && value.value.block);
CHECK(!sk_unicode_list_set(&list, 0, value.value, &error) && list.data[0].block == slot);
CHECK(!sk_unicode_list_push(&list, value.value, &error) && list.length == 1);
SkMemoryRegion region; CHECK(sk_mem_region_init(&region, 4096, false, false));
SkUnicodeTextBinding placed = sk_unicode_binding_empty(&region);
CHECK(!sk_unicode_list_pop(&list, &placed, &error) && list.length == 1 && !placed.value.block);
sk_unicode_binding_drop(&placed); sk_mem_region_destroy(&region);
CHECK(!sk_unicode_list_copy(&copy, &list, &error) && copy.data[0].block == copy_slot);
SkUnicodeText payload = {0};
CHECK(!sk_unicode_payload_copy(value.value, &payload, &error) && !payload.block);
sk_test_unicode_budget = SIZE_MAX;
CHECK(sk_unicode_list_push(&list, value.value, &error));
sk_test_unicode_budget = 1;
CHECK(sk_unicode_list_copy(&copy, &list, &error));
CHECK(copy.length == 2 && copy.data[0].block == list.data[0].block);
sk_test_unicode_budget = SIZE_MAX;
CHECK(sk_mem_region_init(&region, 4096, false, false));
SkUnicodeTextList partial = sk_unicode_list_empty(&region);
CHECK(sk_unicode_list_push(&partial, destination.value, &error));
const SkUnicodeTextBlock *partial_slot = partial.data[0].block;
sk_test_unicode_budget = 2;
CHECK(!sk_unicode_list_copy(&partial, &list, &error));
CHECK(partial.length == 1 && partial.data[0].block == partial_slot && region.failed);
sk_unicode_list_drop(&partial); sk_mem_region_destroy(&region);
sk_test_unicode_budget = SIZE_MAX;
const unsigned char invalid[] = {0x80};
size_t before = sk_test_unicode_calls;
CHECK(!sk_unicode_binding_assign_utf8(&destination, invalid, 1, SIZE_MAX, &error));
CHECK(error.kind == SK_UNICODE_TEXT_INVALID_UTF8 && destination.value.block == old && before == sk_test_unicode_calls);
CHECK(!sk_unicode_list_set(&list, SIZE_MAX, value.value, &error) && error.kind == SK_UNICODE_TEXT_BOUNDS);
sk_unicode_binding_drop(&destination); sk_unicode_binding_drop(&value);
sk_unicode_list_drop(&list); sk_unicode_list_drop(&copy); sk_unicode_payload_drop(&payload);
"#);
}
