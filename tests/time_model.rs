mod support;
use v01::ast_nodes::{Expression, Statement};
use v01::codegen::transpile_program_to_c;
use v01::formatter::format_source;
use v01::lexer::lex;
use v01::parser::parse_program;
use v01::semantic_analysis::semantic_analyze;

fn parse_ok(source: &str) -> v01::ast_nodes::Program {
    let tokens = lex(source).expect("lex time model source");
    parse_program(&tokens).expect("parse time model source")
}

fn semantic_ok(source: &str) {
    let program = parse_ok(source);
    semantic_analyze(&program).expect("semantic time model source");
}

fn semantic_err(source: &str) -> String {
    let program = parse_ok(source);
    semantic_analyze(&program).expect_err("expected semantic error")
}

fn esp_sleep_runtime(unicode: bool) -> String {
    use v01::codegen::{
        CTarget, CodegenOptions, transpile_program_to_c_with_options,
        transpile_unicode_program_to_c_with_options,
    };
    let program = parse_ok("sleep(20ms)\n");
    let options = CodegenOptions {
        target: CTarget::EspIdf,
        ..Default::default()
    };
    let generated = if unicode {
        transpile_unicode_program_to_c_with_options(&program, options).unwrap()
    } else {
        transpile_program_to_c_with_options(&program, options)
    }
    .c_code;
    let start = generated.find("static int64_t sk_time_sleep(").unwrap();
    let body = generated[start..].find('{').unwrap() + start;
    let mut depth = 0;
    let mut end = body;
    for (offset, ch) in generated[body..].char_indices() {
        if ch == '{' {
            depth += 1;
        }
        if ch == '}' {
            depth -= 1;
            if depth == 0 {
                end = body + offset + 1;
                break;
            }
        }
    }
    generated[start..end].to_string()
}

#[test]
fn esp_idf_sleep_respects_duration_at_every_tick_phase() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let runtime = esp_sleep_runtime(false);
    assert_eq!(
        runtime,
        esp_sleep_runtime(true),
        "both backends must share sleep semantics"
    );
    let source = format!(
        r#"
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#if SK_TEST_TICK_BITS == 16
typedef uint16_t TickType_t;
#define portMAX_DELAY UINT16_MAX
#else
typedef uint32_t TickType_t;
#define portMAX_DELAY UINT32_MAX
#endif
#define pdMS_TO_TICKS(ms) ((TickType_t)((ms) * configTICK_RATE_HZ / 1000))
#define TICK_NS (1000000000LL / configTICK_RATE_HZ)
static int64_t clock_ns;
static int64_t finish_after_chunk;
static unsigned waits;
static TickType_t first_ticks;
static int64_t sk_time_now(void) {{ return clock_ns; }}
static int64_t sk_time_elapsed(int64_t start) {{ return clock_ns - start; }}
static void vTaskDelay(TickType_t ticks) {{
    if (!ticks || ticks == portMAX_DELAY || ++waits > 100) abort();
    if (waits == 1) first_ticks = ticks;
    if (finish_after_chunk) clock_ns = finish_after_chunk;
    else clock_ns = (clock_ns / TICK_NS + ticks) * TICK_NS;
}}
{}
int main(void) {{
    int64_t durations[] = {{INT64_MIN, -1, 0, 1, 1000, 1000000, 15000000, 20000000, TICK_NS, TICK_NS + 1}};
    int64_t phases[] = {{0, 1, TICK_NS / 2, TICK_NS - 1}};
    for (unsigned phase_index = 0; phase_index < sizeof(phases)/sizeof(phases[0]); phase_index++) {{
        int64_t phase = phases[phase_index];
        for (unsigned i = 0; i < sizeof(durations)/sizeof(durations[0]); i++) {{
            clock_ns = phase; waits = 0;
            if (sk_time_sleep(durations[i]) != 0) return 3;
            int64_t spent = clock_ns - phase;
            int64_t wanted = durations[i] > 0 ? durations[i] : 0;
            if (spent < wanted || spent > wanted + TICK_NS + 1000000LL) {{
                fprintf(stderr,"early/oversized sleep: phase=%lld wanted=%lld spent=%lld\n",(long long)phase,(long long)wanted,(long long)spent);
                return 1;
            }}
            if (durations[i] <= 0 && waits) return 2;
        }}
    }}
    // Long waits must be finite chunks, not a narrowing cast or portMAX_DELAY.
    int64_t long_duration = ((int64_t)portMAX_DELAY + 3) * TICK_NS;
    clock_ns = 0; waits = 0;
    sk_time_sleep(long_duration);
    if (clock_ns < long_duration || waits < 2 || first_ticks != portMAX_DELAY - 1) return 4;
    // Simulate a long scheduling pause without iterating billions of short chunks.
    clock_ns = 0; waits = 0; finish_after_chunk = INT64_MAX;
    sk_time_sleep(INT64_MAX);
    if (clock_ns != INT64_MAX || waits != 1 || first_ticks != portMAX_DELAY - 1) return 5;
    return 0;
}}
"#,
        runtime
    );
    for hz in [1, 128, 1000] {
        for bits in [16, 32] {
            let workspace = support::Workspace::new();
            let hz_flag = format!("-DconfigTICK_RATE_HZ={hz}");
            let bits_flag = format!("-DSK_TEST_TICK_BITS={bits}");
            let exe = support::build(
                &cc,
                &source,
                &workspace.0,
                &["-std=c11", &hz_flag, &bits_flag],
            )
            .expect("compile generated ESP-IDF sleep with simulated tick boundaries");
            let result = support::execute(&exe, &workspace.0, &[], "");
            assert!(result.status.success(), "hz={hz} bits={bits}: {result:?}");
        }
    }
    // Negative control: the former one-shot pdMS_TO_TICKS implementation wakes early.
    let old_runtime = r#"static int64_t sk_time_sleep(int64_t duration_ns) {
        if (duration_ns <= 0) return 0;
        uint64_t millis = ((uint64_t)duration_ns + 999999ULL) / 1000000ULL;
        TickType_t ticks = pdMS_TO_TICKS(millis);
        if (ticks == 0) ticks = 1;
        vTaskDelay(ticks);
        return 0;
    }"#;
    let workspace = support::Workspace::new();
    let exe = support::build(
        &cc,
        &source.replace(&runtime, old_runtime),
        &workspace.0,
        &[
            "-std=c11",
            "-DconfigTICK_RATE_HZ=1000",
            "-DSK_TEST_TICK_BITS=32",
        ],
    )
    .expect("compile the early-wake negative control");
    let result = support::execute(&exe, &workspace.0, &[], "");
    assert_eq!(
        result.status.code(),
        Some(1),
        "oracle must detect the old early wake: {result:?}"
    );
}

#[test]
fn parser_accepts_duration_literals_and_preserves_units() {
    let program = parse_ok(
        r#"
new Duration short_delay = 25ms
new Duration normal_delay = 2s
new Duration long_delay = 3min
new Duration tick = 1ns
new Duration pulse = 10us
new Duration session = 2h
"#,
    );

    let expected = [
        (25, "ms", 25_000_000),
        (2, "s", 2_000_000_000),
        (3, "min", 180_000_000_000),
        (1, "ns", 1),
        (10, "us", 10_000),
        (2, "h", 7_200_000_000_000),
    ];
    for (statement, (magnitude, unit, nanoseconds)) in program.statements.iter().zip(expected) {
        assert!(matches!(
            statement,
            Statement::VarDecl { value, .. }
                if matches!(
                    value.as_ref(),
                    Expression::LiteralDuration {
                        magnitude: actual_magnitude,
                        unit: actual_unit,
                        nanoseconds: actual_nanoseconds,
                    } if *actual_magnitude == magnitude
                        && actual_unit == unit
                        && *actual_nanoseconds == nanoseconds
                )
        ));
    }
}

#[test]
fn parser_rejects_fractional_and_overflowing_duration_literals() {
    let fractional = lex("new Duration value = 1.5s\n").expect("lex fractional duration");
    let err = parse_program(&fractional).expect_err("fractional duration must fail");
    assert!(err.contains("SC-PARSE-216"), "{err}");
    assert!(err.contains("integer magnitude"), "{err}");

    let overflow =
        lex("new Duration value = 999999999999999999min\n").expect("lex overflowing duration");
    let err = parse_program(&overflow).expect_err("overflowing duration must fail");
    assert!(err.contains("SC-PARSE-216"), "{err}");
    assert!(err.contains("exceeds i64 nanoseconds"), "{err}");
}

#[test]
fn semantic_accepts_nominal_time_operations() {
    semantic_ok(
        r#"
new Duration interval = 1s + 250ms
new Duration remaining = interval - 50ms
new Duration doubled = remaining * 2
new Duration half = doubled / 2
new Float frames = doubled / interval
new i64 exact_nanoseconds = as_nanoseconds(half)
new Time started_at = now()
new Time deadline = started_at + remaining
new Duration window = deadline - started_at
new Bool enough = window >= 1s
sleep(1ms)
delay(1ms)
new Duration measured = elapsed(started_at)
"#,
    );
}

#[test]
fn semantic_rejects_implicit_numbers_and_invalid_time_arithmetic() {
    let duration_from_int = semantic_err("new Duration value = 1\n");
    assert!(duration_from_int.contains("cannot assign Int to Duration"));

    let time_from_duration = semantic_err("new Time value = 1s\n");
    assert!(time_from_duration.contains("cannot assign Duration to Time"));

    let sleep_int = semantic_err("sleep(1)\n");
    assert!(sleep_int.contains("expects (Duration), got (Int)"));

    let fractional_scale = semantic_err("new Duration value = 1s * 0.5\n");
    assert!(fractional_scale.contains("operator '*' is not defined for Duration and Float"));

    let add_times = semantic_err(
        r#"
new Time first = now()
new Time second = now()
new Time invalid = first + second
"#,
    );
    assert!(add_times.contains("operator '+' is not defined for Time and Time"));
}

#[test]
fn formatter_keeps_canonical_duration_literals() {
    let formatted = format_source(
        r#"
new Duration interval=1s+250ms
new Time started=now()
sleep(5ms)
"#,
    )
    .expect("format time source");
    assert_eq!(
        formatted,
        "new Duration interval = 1s + 250ms\n\nnew Time started = now()\n\nsleep(5ms)\n"
    );
}

#[test]
fn codegen_emits_portable_monotonic_time_runtime() {
    let program = parse_ok(
        r#"
new Time started_at = now()
sleep(5ms)
new Duration measured = elapsed(started_at)
new Bool passed = measured >= 1ms
"#,
    );
    semantic_analyze(&program).expect("semantic time codegen source");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("QueryPerformanceCounter"));
    assert!(c.contains("clock_gettime(CLOCK_MONOTONIC"));
    assert!(c.contains("nanosleep(&request, &request)"));
    assert!(c.contains("int64_t started_at = sk_time_now();"));
    assert!(c.contains("(void)(sk_time_sleep(5000000));"));
    assert!(c.contains("int64_t measured = sk_time_elapsed(started_at);"));
}

#[test]
fn specialized_time_values_cross_supported_container_and_task_boundaries() {
    let program = parse_ok(
        r#"
fn measure() returns Duration {
    return 2ms
}

Task(Duration) measurement_task = run measure()
new Duration measured = wait measurement_task
new Duration List samples = [1ms, measured]
Channel(Duration) durations = channel(1)
durations.send(measured)
new Duration received = durations.receive()
"#,
    );
    semantic_analyze(&program).expect("semantic specialized time boundary source");
    let c = transpile_program_to_c(&program);
    assert!(c.contains("SkadiList_duration samples"));
    assert!(c.contains("sk_channel_send_Duration"));
    assert!(c.contains("sk_channel_receive_Duration"));
    assert!(c.contains("int64_t result;"));
}
