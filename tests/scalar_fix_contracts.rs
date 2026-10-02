mod support;

fn native(source: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for formatted in [false, true] {
        let source = if formatted {
            v01::formatter::format_source(source).unwrap()
        } else {
            source.to_string()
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
fn bool_output_preserves_channel_flags_and_task_results() {
    native(
        r#"
Channel(Int) values = channel(1)
output(values.try_send(1))
output("full: ", values.try_send(2))
new Int value = 0
value = values.receive_for(0ms) on error { return 1 }
value = values.receive_for(0ms) on error { output("timeout: ", timed_out) }
fn ready() returns Bool { return false }
Task(Bool) task = run ready()
output("ready: ", wait task)
"#,
        &["true", "full: false", "timeout: true", "ready: false"],
    );
}

#[test]
fn when_preserves_subject_type_and_evaluates_it_once() {
    native(
        r#"
fn sample(edit Int count) returns f64 { count = count + 1
return 1.0000000001 }
new Int count = 0
when sample(edit count) {
    is 1.0 { output("wrong") }
    is 1.0000000001 { output("exact") }
    else { output("wrong") }
}
output(count)
new u64 zero = 0
new u64 high = bit_not(zero)
when high { is high { output("unsigned") } else { output("wrong") } }
new Float value = 1.5
when value { is 1.25, 1.5 { output("float") } else { output("wrong") } }
"#,
        &["exact", "1", "unsigned", "float"],
    );
}

#[test]
fn unsigned_output_preserves_fields_indexes_calls_and_workers() {
    native(
        r#"
fn maximum() returns u64 { new u64 zero = 0
return bit_not(zero) }
struct Value { u64 number }
new Value value = { number = maximum() }
new u64 List values = [maximum()]
output(maximum())
output(value.number)
output(values[0])
output("max: ", bit_not(values[0]), " / ", maximum())
Task(u64) task = run maximum()
output(wait task)
new u64 zero = 0
output(max(maximum(), maximum()))
output(wrapping_add(maximum(), zero))
new i64 negative = -1
output(negative)
"#,
        &[
            "18446744073709551615",
            "18446744073709551615",
            "18446744073709551615",
            "max: 0 / 18446744073709551615",
            "18446744073709551615",
            "18446744073709551615",
            "18446744073709551615",
            "-1",
        ],
    );
}

#[test]
fn equivalent_task_paths_are_compacted_without_losing_lifecycle_checks() {
    let prefix =
        "fn worker() returns Int { return 1 }\nTask(Int) task = run worker()\nnew Int count = 0\n";
    let branches = "if count == 0 { count = 1 } else { count = 0 }\n".repeat(128);
    let valid = format!("{prefix}{branches}output(wait task)");
    assert!(support::frontend(&valid).is_ok());
    for suffix in [
        "if count == 0 { wait task }\nwait task",
        "if count == 0 { stop task }\nstop task\nwait task",
        "if count == 0 { wait task }",
    ] {
        let error = support::frontend(&format!("{prefix}{branches}{suffix}")).unwrap_err();
        assert!(error.contains("SC-SEM-070"), "{error}");
    }
}

#[test]
fn negative_literals_preserve_width_and_contextual_list_ranges() {
    native(
        r#"
new i64 value = -5000000000
output(value)
new i32 minimum = -2147483648
output(minimum)
new i8 List small = [-128, 0, 127]
output(small[0])
new i16 List medium = [-32768, 32767]
output(medium[0])
new i32 List large = [-2147483648, 2147483647]
output(large[0])
"#,
        &[
            "-5000000000",
            "-2147483648",
            "-128",
            "-32768",
            "-2147483648",
        ],
    );
    for source in [
        "new i8 List values = [-129]",
        "new u8 List values = [-1]",
        "new i16 value = -32769",
    ] {
        assert!(support::frontend(source).is_err(), "{source}");
    }
}

#[test]
fn zero_bytes_and_binary_literals_are_distinct() {
    native(
        "new ByteSize empty = 0b\noutput(as_bytes(empty))\noutput(as_bytes(0b))\nnew Int bits = 0b1010\noutput(bits)\nnew ByteSize other = 0kb\noutput(empty == other)",
        &["0", "0", "10", "true"],
    );
    for source in [
        "new Int value = 0b2",
        "new Int value = 0B",
        "new Int value = 0b102",
        "new Int value = 0b",
    ] {
        assert!(support::frontend(source).is_err(), "{source}");
    }
}

#[test]
fn nominal_containers_compose_with_methods_and_worker_results() {
    native(
        r#"
label Status { Off = 0 On = 7 }
tag Direction { North South }
struct Reading { Status state
fn active() returns Bool { return my.state == Status.On } }
fn transfer(Channel(Status) channel) returns Direction { channel.send(Status.On)
return Direction.South }
new Status List states = [Status.Off]
states.push(Status.On)
states[0] = Status.On
new Status popped = Status.Off
popped = states.pop() on error { return 1 }
new Reading reading = {state = popped}
output(reading.active())
Channel(Status) channel = channel(1)
Task(Direction) task = run transfer(channel)
new Status received = channel.receive()
output(received == states[0])
output((wait task) == Direction.South)
new Direction List directions = [Direction.North]
directions[0] = Direction.South
new Direction direction = Direction.North
direction = directions.pop() on error { return 1 }
output(direction == Direction.South)
"#,
        &["true"; 4],
    );
    assert!(support::frontend("label Status { Off = 0 }\ntag Direction { North }\nnew Status List values = [Direction.North]").is_err());
}

#[test]
fn utf8_file_paths_work_for_read_write_and_file_handles() {
    let name = "\u{0434}\u{0430}\u{043d}\u{043d}\u{044b}\u{0435} \u{1f31f}.txt";
    native(
        &format!(
            r#"
Memory scratch = memory(8kb)
place in scratch {{
    output(write("{name}", "hello"))
    new Text text = read("{name}")
    output(text)
    new File file = fs.open("{name}", FileMode.Append) on error {{ return 1 }}
    file.write("!") on error {{ return 1 }}
    file.close() on error {{ return 1 }}
    new File reader = fs.open("{name}", FileMode.Read) on error {{ return 1 }}
    new Text all = reader.read_all() on error {{ return 1 }}
    output(all)
    reader.close() on error {{ return 1 }}
    new File missing = fs.open("missing-{name}", FileMode.Read) on error {{ output("missing")
    return }}
}}
"#
        ),
        &["0", "hello", "hello!", "missing"],
    );
}
