#[path = "support/fault_cases.rs"]
mod fault_cases;
mod support;

fn clean(source: &'static str, expected: &'static [&'static str]) {
    fault_cases::run(&fault_cases::Case {
        name: "resource_cleanup",
        source,
        expected,
        defect: None,
    });
}

#[test]
fn e2e_file_move_and_early_return_cleanup() {
    clean(
        r#"
fn forward(move File file) returns File { return move file }
fn write_then_return(Bool early) returns Int {
    new File writer = fs.open("written.txt", FileMode.Write) on error { return -1 }
    writer.write("hello") on error { return -2 }
    if early { return 1 }
    return 2
}
output(write_then_return(true))
new Text first = read("written.txt")
output(first)
output(write_then_return(false))
new File original = fs.open("written.txt", FileMode.Read) on error { return 1 }
new File returned = forward(move original)
new Text result = returned.read_all() on error { return 2 }
output(result)
returned.close() on error { return 3 }
output(audit_hits())
"#,
        &["1", "hello", "2", "hello", "0"],
    );
}

#[test]
fn e2e_danger_return_error_releases_moved_file() {
    clean(
        r#"
label ErrorCode { Ok = 0 Failed = 1 }
danger fn fail(move File reader) {
    reader.write("wrong mode") on error { return error ErrorCode.Failed }
    return
}
new File original = fs.open("data.txt", FileMode.Read) on error { return 1 }
fail(move original) on error { output("failed") }
output(audit_hits())
"#,
        &["failed", "0"],
    );
}

#[test]
fn e2e_nested_struct_borrows_and_branch_returns() {
    clean(
        r#"
struct Item { Int score Text name }
struct Bundle { Item item Bool active }
fn increase(edit Bundle bundle, Bool change) {
    if change {
        new Item changed = bundle.item
        changed.score = changed.score + 1
        bundle.item = changed
    }
}
fn score(view Bundle bundle) returns Int {
    if bundle.active {
        new Item item = bundle.item
        return item.score
    }
    return 0
}
new Text name = concat("hel", "lo")
new Item item = {score = 41, name = name}
new Bundle bundle = {item = item, active = true}
increase(edit bundle, false)
output(score(view bundle))
increase(edit bundle, true)
output(score(view bundle))
new Item saved_item = bundle.item
output(saved_item.name)
output(audit_hits())
"#,
        &["41", "42", "hello", "0"],
    );
}

fn run(source: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for formatted in [false, true] {
        let source = if formatted {
            v01::formatter::format_source(source).unwrap()
        } else {
            source.into()
        };
        let c = support::generate(&source);
        for flags in [vec![], vec!["-O2"]] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
            support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
        }
    }
}

#[test]
fn e2e_three_producers_and_three_consumers_exact_delivery() {
    for capacity in [1, 3, 16] {
        let source = format!(
            r#"
fn produce(Channel(Int) messages, Int base) {{
    new Int i = 0
    while i < 60 {{
        messages.send(base + i)
        i = i + 1
    }}
}}
fn consume(Channel(Int) messages, Channel(Int) receipts) {{
    new Int i = 0
    while i < 60 {{
        new Int value = messages.receive()
        receipts.send(value)
        i = i + 1
    }}
}}
Channel(Int) messages = channel({capacity})
Channel(Int) receipts = channel(180)
Task c0 = run consume(messages, receipts)
Task c1 = run consume(messages, receipts)
Task c2 = run consume(messages, receipts)
Task p0 = run produce(messages, 0)
Task p1 = run produce(messages, 60)
Task p2 = run produce(messages, 120)
wait p0
wait p1
wait p2
wait c0
wait c1
wait c2
messages.close()
new Int List seen = []
new Int i = 0
while i < 180 {{ seen.push(0)
    i = i + 1
}}
i = 0
while i < 180 {{
    new Int value = receipts.receive()
    if value < 0 or value >= 180 {{ return 1 }}
    seen[value] = seen[value] + 1
    i = i + 1
}}
new Bool unique = true
iterate seen as count {{ if count != 1 {{ unique = false }} }}
output(unique)
"#
        );
        run(&source, &["true"]);
    }
}

#[test]
fn e2e_close_stop_race_is_bounded_and_handled() {
    run(
        r#"
fn blocked(Channel(Int) messages, Channel(Int) ready) returns Int {
    ready.send(1)
    new Int value = 0
    value = messages.receive_for(500ms) on error {
        if stopping { return 1 }
        if timed_out { return 3 }
        return 2
    }
    return 4
}
fn cycle() returns Bool {
    Channel(Int) messages = channel(1)
    Channel(Int) ready = channel(1)
    Task(Int) worker = run blocked(messages, ready)
    new Int signal = ready.receive()
    messages.close()
    stop worker
    new Int result = wait worker
    return result == 1 or result == 2
}
new Bool correct = true
new Int i = 0
while i < 30 {
    if not cycle() { correct = false }
    i = i + 1
}
output(correct)
"#,
        &["true"],
    );
}

#[test]
fn e2e_separate_c_translation_unit_and_partial_external_failure() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let source = r#"
label ErrorCode { Ok = 0 Failed = 1 }
external struct Sample { u8 marker u64 count f64 value Bool valid }
external fn audit_native_relay(Sample value) returns Sample
external fn audit_distance(f64 x, f64 y) returns f64
external danger fn audit_partial(edit Buffer(u16) data)
new Sample original = {marker = 255, count = 5000000000, value = 1.25, valid = true}
new Sample returned = audit_native_relay(original)
output(returned.marker == 255)
output(returned.count == 5000000000)
output(returned.value == 2.5)
output(returned.valid)
new f64 x = 3.0
new f64 y = 4.0
output(audit_distance(x, y) == 5.0)
new u16 List values = [1, 2, 3]
audit_partial(edit values) on error { output("partial") }
output(values[0] == 100)
output(values[1] == 2)
output(values[2] == 3)
"#;
    // A separately compiled consumer cannot inherit Skadi's generated layout.
    let native = r#"
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <math.h>
typedef struct { uint8_t marker; uint64_t count; double value; bool valid; } Sample;
Sample audit_native_relay(Sample value) { value.value *= 2.0; return value; }
double audit_distance(double x, double y) { return hypot(x, y); }
int audit_partial(uint16_t *data, size_t length) {
    if (length) data[0] = 100;
    return 1;
}
"#;
    for formatted in [false, true] {
        let source = if formatted {
            v01::formatter::format_source(source).unwrap()
        } else {
            source.into()
        };
        let c = support::generate(&source);
        for optimized in [false, true] {
            let workspace = support::Workspace::new();
            let library = workspace.0.join("native.c");
            std::fs::write(&library, native).unwrap();
            let mut flags = vec![library.to_str().unwrap()];
            if optimized {
                flags.push("-O2");
            }
            let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
            support::assert_lines(
                &support::execute(&exe, &workspace.0, &[], ""),
                &[
                    "true", "true", "true", "true", "true", "partial", "true", "true", "true",
                ],
            );
        }
    }
}
