mod support;
use v01::codegen::{CTarget, CodegenOptions, EmbeddedCodegenOptions, RuntimeAllocation};

fn generate(source: &str, allocation: RuntimeAllocation) -> Result<String, String> {
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap())?;
    v01::codegen::transpile_unicode_program_to_c_with_options(
        &program,
        CodegenOptions {
            target: CTarget::EspIdf,
            embedded: EmbeddedCodegenOptions {
                allocation,
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .map(|output| output.c_code)
}

#[test]
fn esp_output_evaluates_nested_calls_before_locking() {
    let c = generate(
        "fn value() returns Int { output(\"inner\")\nreturn 7 }\noutput(\"outer\", value())",
        RuntimeAllocation::Static,
    )
    .unwrap();
    let application = &c[c.find("static int sk_unicode_application").unwrap()..];
    assert!(
        application.find("__sku_0(").unwrap()
            < application.find("sk_unicode_output_lock();").unwrap()
    );
    assert!(
        application.find("fflush(stdout)").unwrap()
            < application.find("sk_unicode_output_unlock();").unwrap()
    );
}

#[test]
fn esp_output_mutex_serializes_fragmented_rows_from_threads() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let c = format!(
        r#"
#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <pthread.h>
#include <sched.h>
typedef pthread_mutex_t portMUX_TYPE;
typedef pthread_mutex_t StaticSemaphore_t;
typedef pthread_mutex_t *SemaphoreHandle_t;
#define portMUX_INITIALIZER_UNLOCKED PTHREAD_MUTEX_INITIALIZER
#define portENTER_CRITICAL(lock) assert(!pthread_mutex_lock(lock))
#define portEXIT_CRITICAL(lock) assert(!pthread_mutex_unlock(lock))
#define portMAX_DELAY 0xffffffff
#define pdTRUE 1
static SemaphoreHandle_t xSemaphoreCreateMutexStatic(StaticSemaphore_t *storage) {{
    assert(!pthread_mutex_init(storage, NULL)); return storage;
}}
static int xSemaphoreTake(SemaphoreHandle_t mutex, unsigned timeout) {{
    (void)timeout; return pthread_mutex_lock(mutex) == 0;
}}
static int xSemaphoreGive(SemaphoreHandle_t mutex) {{ return pthread_mutex_unlock(mutex) == 0; }}
{}
static void *worker(void *argument) {{
    intptr_t id = (intptr_t)argument;
    for (int n=0; n<100; ++n) {{
        sk_unicode_output_lock();
        printf("row=%ld", (long)id);
        sched_yield();
        printf("/%d\n", n);
        fflush(stdout);
        sk_unicode_output_unlock();
    }}
    return NULL;
}}
int main(void) {{
    pthread_t threads[3];
    for (intptr_t n=0;n<3;++n) assert(!pthread_create(&threads[n],NULL,worker,(void*)n));
    for (int n=0;n<3;++n) assert(!pthread_join(threads[n],NULL));
    return 0;
}}
"#,
        include_str!("../src/codegen/unicode_output_esp32.c")
    );
    let workspace = support::Workspace::new();
    let executable = support::build(&cc, &c, &workspace.0, &["-pthread"]).unwrap();
    let result = support::execute(&executable, &workspace.0, &[], "");
    assert!(result.status.success());
    let output = String::from_utf8(result.stdout).unwrap();
    let rows: std::collections::HashSet<_> = output.lines().collect();
    assert_eq!(output.lines().count(), 300);
    assert_eq!(rows.len(), 300);
    for id in 0..3 {
        for sequence in 0..100 {
            assert!(rows.contains(format!("row={id}/{sequence}").as_str()));
        }
    }
}

#[test]
fn dynamic_idf_source_has_real_task_queue_timer_gpio_and_unicode_lowering() {
    let c = generate(
        r#"
external fn board_set_led(Bool enabled)
fn worker(Channel(Int) ticks) returns Int { new Int signal = ticks.receive()
board_set_led(true)
output("Я🙂")
return signal }
Channel(Int) ticks = channel(2)
Task(Int) work = run worker(ticks)
Interrupt timer = interrupts.periodic(10ms)
on interrupt timer { ticks.try_send(1) }
Interrupt button = interrupts.gpio(4,InterruptEdge.Falling,GpioPull.Up)
on interrupt button { ticks.try_send(1) }
new Int signal = wait work
ticks.close()
"#,
        RuntimeAllocation::Dynamic,
    )
    .unwrap();
    for shape in [
        "void app_main(void)",
        "SkUnicodeTextBinding",
        "xTaskCreatePinnedToCore(",
        "xQueueCreate(",
        "gptimer_new_timer(",
        "gpio_isr_handler_add(",
        "xQueueSendFromISR(",
        "sk_channel_retain(",
        "while (eTaskGetState(task->thread) != eSuspended) vTaskDelay(1)",
    ] {
        assert!(c.contains(shape), "missing {shape}");
    }
    assert!(!c.contains("pthread_") && !c.contains("int main(void)"));
}

#[test]
fn static_idf_source_uses_static_control_storage_and_configured_task_profile() {
    let c=generate("fn echo(Channel(Int) values) returns Int { return values.receive() }\nChannel(Int) values = channel(3)\nTask(Int) work = run echo(values)\nvalues.send(7)\nnew Int result = wait work\nvalues.close()",RuntimeAllocation::Static).unwrap();
    for shape in [
        "xQueueCreateStatic(",
        "xTaskCreateStaticPinnedToCore(",
        "xSemaphoreCreateBinaryStatic(",
        "static StaticQueue_t",
        "static uint8_t",
        "static int sk_unicode_application",
        "sk_unicode_task_allocate_static(&",
        "sk_unicode_channel_create_static_typed(&",
        "else if (channel->slot) sk_unicode_static_slot_release(channel->slot)",
    ] {
        assert!(c.contains(shape), "missing {shape}");
    }
    let entry = &c[c.find("static int sk_unicode_application").unwrap()..];
    assert!(!entry.contains("sk_unicode_task_allocate("));
}

#[test]
fn target_restrictions_remain_frontend_or_codegen_errors_before_sdk() {
    for (source, code) in [
        (
            "new Int capacity = 3\nChannel(Int) values = channel(capacity)",
            "SC-CG-304",
        ),
        ("Channel(Text) values = channel(3)", "SC-CG-303"),
        (
            "new Path List names = []\nnames = fs.list(\".\") on error { pass }",
            "SC-CG-303",
        ),
        (
            "new Text List values = []\nvalues = args() on error { pass }",
            "SC-CG-303",
        ),
        (
            "new Text value = \"old\"\nvalue = read(\"data.txt\") on error { pass }",
            "SC-CG-303",
        ),
    ] {
        let error = generate(source, RuntimeAllocation::Static).unwrap_err();
        assert!(error.contains(code), "{error}");
    }
}

#[test]
#[ignore = "requires exported ESP-IDF 5.4 SDK and ESP32 toolchain; compiles, does not flash"]
fn sdk_compiles_unicode_dynamic_and_static_profiles() {
    use std::{fs, process::Command};
    for allocation in [RuntimeAllocation::Dynamic, RuntimeAllocation::Static] {
        let workspace = support::Workspace::new();
        let root = &workspace.0;
        fs::create_dir(root.join("main")).unwrap();
        fs::write(root.join("CMakeLists.txt"),"cmake_minimum_required(VERSION 3.16)\nset(IDF_TARGET esp32)\ninclude($ENV{IDF_PATH}/tools/cmake/project.cmake)\nproject(unicode_sdk)\n").unwrap();
        fs::write(root.join("main/CMakeLists.txt"),"idf_component_register(SRCS skadi_program.c INCLUDE_DIRS . REQUIRES esp_driver_gpio esp_driver_gptimer esp_timer)\ntarget_compile_options(${COMPONENT_LIB} PRIVATE -Wno-unused-function -Wno-unused-variable)\n").unwrap();
        let source = match allocation {
            RuntimeAllocation::Dynamic => {
                r#"
fn echo(Channel(Text) values) returns Text { return values.receive() }
Channel(Text) values = channel(2)
Task(Text) worker = run echo(values)
values.send(concat("Я", "🙂"))
new Text result = wait worker
new Text List words = split(result, "Я") on error { return 1 }
new Int count = len(words)
new Text joined = join(words, "|")
output(joined, count)
values.close()
"#
            }
            RuntimeAllocation::Static => {
                r#"
fn echo(Channel(Int) values, Text name) returns Int {
    output(name)
    return values.receive()
}
Memory parent = memory.static(8kb)
place in parent {
    Memory child = memory.child(4kb)
    place in child { new Text sample = concat("Я", "🙂")
        output(sample, len(sample)) }
}
Channel(Int) values = channel(2)
Task(Int) worker = run echo(values, "unicode worker 🙂")
Interrupt timer = interrupts.periodic(10ms)
on interrupt timer { values.try_send(1) }
Interrupt button = interrupts.gpio(4, InterruptEdge.Falling, GpioPull.Up)
on interrupt button { values.try_send(2) }
new Int result = wait worker
values.close()
new Time started = now()
sleep(1ms)
output(result, as_nanoseconds(elapsed(started)), sin(90deg))
"#
            }
        };
        let c = generate(source, allocation).unwrap();
        fs::write(root.join("main/skadi_program.c"), c).unwrap();
        let output =
            Command::new(std::env::var("SKADI_IDF_PY").unwrap_or_else(|_| "idf.py".into()))
                .arg("-C")
                .arg(root)
                .arg("build")
                .output()
                .expect("export ESP-IDF before running the SDK test");
        assert!(
            output.status.success(),
            "ESP-IDF {allocation:?}:\n{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(root.join("build/unicode_sdk.bin").is_file());
    }
}

#[test]
fn static_slot_guard_rejects_live_reuse_and_serializes_concurrent_acquisition() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let mut c = r#"
#include <assert.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdatomic.h>
#include <stdio.h>
#if defined(_WIN32)
#include <windows.h>
#else
#include <pthread.h>
#endif
typedef atomic_flag portMUX_TYPE;
#define portMUX_INITIALIZER_UNLOCKED ATOMIC_FLAG_INIT
static void enter(portMUX_TYPE *lock) { while (atomic_flag_test_and_set_explicit(lock,memory_order_acquire)) {} }
#define taskENTER_CRITICAL(lock) enter(lock)
#define taskEXIT_CRITICAL(lock) atomic_flag_clear_explicit(lock,memory_order_release)
"#.to_string();
    c.push_str(include_str!("../src/codegen/unicode_static_slots.c"));
    c.push_str(
        r#"
static SkUnicodeStaticSlot slot = SK_UNICODE_STATIC_SLOT_INITIALIZER;
static unsigned payload;
static _Atomic unsigned inside;
#if defined(_WIN32)
static DWORD WINAPI work(LPVOID unused) {
#else
static void *work(void *unused) {
#endif
    (void)unused;
    for (unsigned n=0;n<10000;++n) {
        if (!sk_unicode_static_slot_acquire(&slot)) continue;
        assert(atomic_fetch_add(&inside,1)==0);
        ++payload;
        assert(!sk_unicode_static_slot_acquire(&slot));
        assert(atomic_fetch_sub(&inside,1)==1);
        sk_unicode_static_slot_release(&slot);
    }
    return 0;
}

int main(void) {
    assert(sk_unicode_static_slot_acquire(&slot));
    payload=7;
    assert(!sk_unicode_static_slot_acquire(&slot) && payload==7);
    sk_unicode_static_slot_release(&slot);
#if defined(_WIN32)
    HANDLE threads[4];
    for (int n=0;n<4;++n) { threads[n]=CreateThread(NULL,0,work,NULL,0,NULL); assert(threads[n]); }
    assert(WaitForMultipleObjects(4,threads,TRUE,INFINITE)==WAIT_OBJECT_0);
    for (int n=0;n<4;++n) assert(CloseHandle(threads[n]));
#else
    pthread_t threads[4];
    for (int n=0;n<4;++n) assert(!pthread_create(&threads[n],NULL,work,NULL));
    for (int n=0;n<4;++n) assert(!pthread_join(threads[n],NULL));
#endif
    assert(payload>7 && !inside);
    assert(sk_unicode_static_slot_acquire(&slot));
    sk_unicode_static_slot_release(&slot);
    puts("static slots ok");
}
"#,
    );
    for optimization in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let executable =
            support::build(&cc, &c, &workspace.0, &[optimization, "-pthread"]).unwrap();
        support::assert_lines(
            &support::execute(&executable, &workspace.0, &[], ""),
            &["static slots ok"],
        );
    }
}
