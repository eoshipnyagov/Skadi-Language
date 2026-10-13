mod support;

fn generate(source: &str) -> Result<String, String> {
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap())?;
    v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
        .map(|output| output.c_code)
}
fn run(source: &str, native: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for source in [
        source.to_string(),
        v01::formatter::format_source(source).unwrap(),
    ] {
        let c = format!("{}\n{native}", generate(&source).unwrap());
        let c = support::check_heap_allocations_at_exit(&c);
        for opt in ["-O0", "-O2"] {
            let workspace = support::Workspace::new();
            let exe = support::build(
                &cc,
                &c,
                &workspace.0,
                &[
                    opt,
                    "-Werror=incompatible-pointer-types",
                    "-Werror=discarded-qualifiers",
                ],
            )
            .unwrap();
            support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
        }
    }
}

#[test]
fn scalar_native_abi_and_checked_out_results_preserve_targets_on_failure() {
    let source = r#"
external fn c_add(i32 a,i32 b) returns i32
external fn c_byte(Char value) returns Char
external fn c_ping()
external danger fn c_checked(i32 value) returns i32
new i32 value = c_add(20,22)
c_ping()
value = c_checked(-1) on error { output("caught") }
output(value, "|", c_byte('A'))
value = c_checked(7) on error { return 1 }
output(value)
"#;
    let c = generate(source).unwrap();
    assert!(c.contains("char c_byte(char ") && c.contains("int c_checked(int32_t "));
    run(
        source,
        r#"
int32_t c_add(int32_t a,int32_t b) {return a+b;}
char c_byte(char value) {return value;}
void c_ping(void) {}
int c_checked(int32_t value,int32_t *out) { *out=999; if(value<0) return -7; *out=value; return 0; }
"#,
        &["caught", "42|A", "7"],
    );
}

#[test]
fn external_struct_keeps_c_field_order_and_has_no_region_metadata() {
    let source = r#"
external struct Sample { i32 value f32 confidence Bool valid }
external fn sample(i32 value) returns Sample
external danger fn sample_checked(i32 value) returns Sample
new Sample result = sample(7)
new Sample saved = result
result.value = 9
result = sample_checked(-1) on error { output("caught") }
output(saved.value,"|",result.value,"|",result.confidence,"|",result.valid)
result = sample_checked(10) on error { return 1 }
output(result.value)
"#;
    let c = generate(source).unwrap();
    assert!(
        c.contains("typedef struct {\nint32_t value;\nfloat confidence;\nbool valid;\n} Sample;")
    );
    run(
        source,
        r#"
Sample sample(int32_t value) {return (Sample){value,0.75f,true};}
int sample_checked(int32_t value, Sample *out) { *out=(Sample){999,0.0f,false}; if(value<0) return 3; *out=sample(value); return 0; }
"#,
        &["caught", "7|9|0.750000|true", "10"],
    );
}

#[test]
fn typed_buffers_pass_current_pointer_length_without_copying_and_mutation_is_visible() {
    run(
        r#"
external fn checksum(view Buffer(u8) values) returns u32
external danger fn increment(edit Buffer(u8) values,u8 delta)
new u8 List values = [10,20,30]
output(checksum(view values))
increment(edit values,1) on error { return 1 }
output(checksum(view values),"|",values[0])
new u8 List empty = []
output(checksum(view empty))
new Text text = text_from_utf8(text_bytes("Я")) on error { return 2 }
output(text)
"#,
        r#"
uint32_t checksum(const uint8_t *values,size_t length) {uint32_t sum=0;for(size_t i=0;i<length;++i) sum+=values[i];return sum;}
int increment(uint8_t *values,size_t length,uint8_t delta) {for(size_t i=0;i<length;++i) values[i]+=delta;return 0;}
"#,
        &["60", "63|11", "0", "Я"],
    );
}

#[test]
fn foreign_values_compose_with_skadi_records_lists_task_and_channel_snapshots() {
    run(
        r#"
external struct Sample { i32 value Bool valid }
external fn make_sample(i32 value) returns Sample
struct Envelope { Sample sample Sample List samples }
fn worker(Sample sample) returns Sample { sample.value = sample.value + 1
return sample }
new Sample original = make_sample(7)
new Sample List samples = [original]
new Sample List saved = samples
samples[0] = make_sample(9)
new Sample snapshot = saved[0]
new Envelope envelope = {sample = original, samples = saved}
Task(Sample) task = run worker(original)
new Sample result = wait task
Channel(Sample) messages = channel(1)
messages.send(result)
result.value = 99
new Sample received = messages.receive()
messages.close()
output(original.value,"|",snapshot.value,"|",received.value,"|",envelope.sample.value)
"#,
        r#"
Sample make_sample(int32_t value) { return (Sample){value,true}; }
"#,
        &["7|7|8|7"],
    );
}

#[test]
fn native_buffer_pointer_is_refreshed_after_later_argument_rebind_and_growth() {
    run(
        r#"
external fn inspect_values(view Buffer(u8) values, i32 marker) returns u32
fn replace_values(edit u8 List values) returns i32 { values = [7,8,9]
return 1 }
new u8 List values = [1]
output(inspect_values(view values,replace_values(edit values)))
"#,
        r#"
uint32_t inspect_values(const uint8_t *values,size_t length,int32_t marker) { return (uint32_t)values[0]+(uint32_t)length+(uint32_t)marker; }
"#,
        &["11"],
    );
}

#[test]
fn native_scalar_inventory_preserves_width_sign_and_ieee_values() {
    let cases = [
        ("i8", "-128"),
        ("i16", "-32768"),
        ("i32", "-2147483648"),
        ("i64", "-9223372036854775808"),
        ("u8", "255"),
        ("u16", "65535"),
        ("u32", "4294967295"),
        ("u64", "18446744073709551615"),
        ("f32", "1.25"),
        ("f64", "1.0000000001"),
        ("Bool", "true"),
        ("Char", "'A'"),
    ];
    let ctypes = [
        "int8_t", "int16_t", "int32_t", "int64_t", "uint8_t", "uint16_t", "uint32_t", "uint64_t",
        "float", "double", "bool", "char",
    ];
    let mut source = String::new();
    let mut native = String::new();
    for (index, ((ty, value), c)) in cases.iter().zip(ctypes).enumerate() {
        source.push_str(&format!("external fn echo{index}({ty} value) returns {ty}\nnew {ty} value{index} = {value}\noutput(echo{index}(value{index}) == value{index})\n"));
        native.push_str(&format!("{c} echo{index}({c} value) {{return value;}}\n"));
    }
    run(&source, &native, &["true"; 12]);
}

#[test]
fn source_resource_move_wrappers_return_single_owner_and_consume_on_error() {
    run(
        r#"
external resource Handle
external fn create_handle(i32 value) returns Handle
external fn read_handle(view Handle handle) returns i32
external danger fn close_handle(move Handle handle)
fn relay(move Handle handle) returns Handle { return move handle }
fn inspect(view Handle handle) returns i32 { return read_handle(view handle) }
fn destroy(move Handle handle) { close_handle(move handle) on error { output("consumed") } }
new Handle first = create_handle(7)
new Handle second = relay(move first)
output(inspect(view second))
destroy(move second)
"#,
        r#"
void *create_handle(int32_t value) {int32_t *p=malloc(sizeof(*p));if(!p) abort();*p=value;return p;}
int32_t read_handle(const void *handle) {return *(const int32_t*)handle;}
int close_handle(void *handle) {free(handle);return -9;}
"#,
        &["7", "consumed"],
    );
}

#[test]
fn native_misuse_and_resource_lifetime_errors_remain_in_frontend() {
    for source in [
        "external fn invalid(Text value)",
        "external fn invalid(Int value)",
        "external fn invalid(Buffer(u8) values)",
        "external resource Handle\nexternal fn create() returns Handle\nnew Handle handle = create()",
        "external resource Handle\nexternal fn create() returns Handle\nexternal fn destroy(move Handle handle)\nnew Handle first = create()\nnew Handle second = first\ndestroy(move first)",
        "external resource Handle\nexternal fn create() returns Handle\nexternal fn destroy(move Handle handle)\nnew Handle handle = create()\ndestroy(move handle)\ndestroy(move handle)",
        "external struct Sample { Text text }",
        "external fn inspect(view Buffer(u8) values)\nnew u16 List values = [1]\ninspect(view values)",
        "external danger fn fail() returns i32\nnew i32 value = fail()",
        "external resource Handle\nexternal danger fn create() returns Handle\nnew Handle handle = create() on error { pass }",
        "external fn native_value() returns i32\nTask(i32) task = run native_value()\nwait task",
    ] {
        let error = match generate(source) {
            Err(error) => error,
            Ok(_) => panic!("source accepted: {source}"),
        };
        assert!(error.contains("SC-SEM-"), "{error}\n{source}");
    }
}

#[test]
fn resource_borrow_cannot_outlive_nested_argument_move_but_move_is_deferred_to_call() {
    let declarations = "external resource Handle\nexternal fn make_handle() returns Handle\nexternal fn consume(move Handle handle)\nexternal fn inspect_value(view Handle handle, i32 marker) returns i32\n";
    let source = format!(
        "{declarations}\nfn release(move Handle handle) returns i32 {{ consume(move handle)\nreturn 0 }}\nnew Handle handle = make_handle()\noutput(inspect_value(view handle, release(move handle)))"
    );
    let error = generate(&source).unwrap_err();
    assert!(
        error.contains("SC-SEM-040") && error.contains("another argument"),
        "{error}"
    );
    run(
        r#"
external resource Handle
external fn make_handle(i32 value) returns Handle
external fn inspect_value(view Handle handle) returns i32
external fn consume_with_value(move Handle handle,i32 value)
new Handle handle = make_handle(7)
consume_with_value(move handle,inspect_value(view handle))
"#,
        r#"
void *make_handle(int32_t value) {int32_t *p=malloc(sizeof(*p));if(!p) abort();*p=value;return p;}
int32_t inspect_value(const void *handle) {return *(const int32_t*)handle;}
void consume_with_value(void *handle,int32_t value) {if(value != *(int32_t*)handle) abort();free(handle);puts("ok");}
"#,
        &["ok"],
    );
}

#[test]
fn native_buffer_queries_borrow_exact_backing_without_heap_work_at_multiple_sizes() {
    let source = r#"
external fn sum_values(view Buffer(u64) values) returns u64
fn inspect(view u64 List values) returns u64 {
    new u64 total = 0
    new Int i = 0
    while i < 100 { total = total + sum_values(view values)
        i++
    }
    return total
}
"#;
    let c=generate(source).unwrap().replace(
        "static void* sk_alloc_bytes_in(SkMemoryRegion *region, size_t size) {",
        "static bool sk_test_reading;\nstatic void* sk_alloc_bytes_in(SkMemoryRegion *region, size_t size) {\nif(sk_test_reading) abort();",
    );
    let prefix = &c[..c.find("int main(void)").unwrap()];
    for size in [1, 64, 1024] {
        let c = format!(
            r#"{prefix}
static const uint64_t *expected_pointer;
uint64_t sum_values(const uint64_t *values,size_t length) {{
    if(values!=expected_pointer || length!={size}) abort();
    uint64_t sum=0; for(size_t i=0;i<length;++i) sum+=values[i]; return sum;
}}
int main(void) {{
    SkUnicodePodList_u64 values=sk_unicode_pod_list_u64_empty(NULL);
    uint64_t one=1,total=0;
    for(size_t i=0;i<{size};++i) if(!sk_unicode_pod_list_u64_push(&values,&one,NULL)) return 1;
    expected_pointer=values.data; sk_test_reading=true;
    if(!__sku_0(&values,&total) || total!={size}*100) return 2;
    sk_unicode_pod_list_u64_drop(&values);
    puts("ok"); return 0;
}}
"#
        );
        let Some(cc) = support::compiler() else {
            return;
        };
        for opt in ["-O0", "-O2"] {
            let workspace = support::Workspace::new();
            let exe = support::build(
                &cc,
                &support::check_heap_allocations_at_exit(&c),
                &workspace.0,
                &[opt],
            )
            .unwrap();
            support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["ok"]);
        }
    }
}

#[test]
fn native_edit_failure_preserves_scalar_out_but_does_not_rollback_buffer_effects() {
    run(
        r#"
external danger fn change(edit Buffer(u8) values) returns i32
new u8 List values = [1]
new i32 result = 7
result = change(edit values) on error { output("caught") }
output(result,"|",values[0])
"#,
        r#"
int change(uint8_t *values,size_t length,int32_t *out) { if(length) values[0]=9; *out=99; return 3; }
"#,
        &["caught", "7|9"],
    );
}

#[test]
fn empty_native_and_nominal_list_channels_emit_their_layouts_without_values() {
    run(
        "external struct Sample { i32 value }\nlabel Status { Ready = 0 }\nChannel(Sample List) samples = channel(1)\nChannel(Status List) states = channel(1)\nsamples.close()\nstates.close()\noutput(\"ok\")",
        "",
        &["ok"],
    );
}

#[test]
fn opaque_resources_keep_explicit_view_edit_move_and_checked_factory_contracts() {
    run(
        r#"
external resource Handle
external danger fn handle_open(i32 value) returns Handle
external fn read_value(view Handle handle) returns i32
external danger fn adjust(edit Handle handle,i32 value)
external danger fn handle_close(move Handle handle)
fn inspect(i32 value) returns i32 {
    new Handle handle = handle_open(value) on error { output("open failed")
return -1 }
    new i32 before = read_value(view handle)
    adjust(edit handle,2) on error { output("adjust failed") }
    new i32 after = read_value(view handle)
    handle_close(move handle) on error { output("close failed") }
    return after-before
}
output(inspect(7))
output(inspect(-1))
"#,
        r#"
int handle_open(int32_t value,void **out) {if(value<0) { *out=NULL;return 1; } int32_t *p=malloc(sizeof(*p));if(!p) return 2;*p=value;*out=p;return 0;}
int32_t read_value(const void *handle) {return *(const int32_t*)handle;}
int adjust(void *handle,int32_t value) {*(int32_t*)handle+=value;return 0;}
int handle_close(void *handle) {free(handle);return 3;}
"#,
        &["close failed", "2", "open failed", "-1"],
    );
}
