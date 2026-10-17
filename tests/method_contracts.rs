mod support;

fn run(source: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    let c = support::generate(source);
    for flags in [vec![], vec!["-O2"]] {
        let workspace = support::Workspace::new();
        let exe =
            support::build(&cc, &c, &workspace.0, &flags).unwrap_or_else(|error| panic!("{error}"));
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
    }
}

#[test]
fn e2e_canvas_primitives_have_visible_effects_and_clipped_boundaries() {
    let setup = "new Canvas actual = canvas(8, 8)\nnew Canvas blank = canvas(8, 8)\nactual.clear(Color.black)\nblank.clear(Color.black)\nnew Vec2 center = {x = 3.0, y = 3.0}\nnew Vec2 end = {x = 6.0, y = 6.0}\nnew Vec2 outside = {x = -20.0, y = -20.0}\n";
    for (ordinary, boundary) in [
        (
            "actual.pixel(center, Color.red)",
            "actual.pixel(outside, Color.red)",
        ),
        (
            "actual.line(center, end, Color.red)",
            "actual.line(outside, outside, Color.red)",
        ),
        (
            "actual.rect(rect(1.0, 1.0, 4.0, 4.0), Color.red)",
            "actual.rect(rect(-20.0, -20.0, 2.0, 2.0), Color.red)",
        ),
        (
            "actual.fill_rect(rect(1.0, 1.0, 4.0, 4.0), Color.red)",
            "actual.fill_rect(rect(1.0, 1.0, 0.0, 0.0), Color.red)",
        ),
        (
            "actual.circle(center, 2.0, Color.red)",
            "actual.circle(outside, 1.0, Color.red)",
        ),
        (
            "actual.fill_circle(center, 2.0, Color.red)",
            "actual.fill_circle(outside, 1.0, Color.red)",
        ),
    ] {
        run(
            &format!(
                "{setup}{ordinary}\noutput(actual.checksum() != blank.checksum())\nactual.clear(Color.black)\n{boundary}\noutput(actual.checksum() == blank.checksum())\n"
            ),
            &["true", "true"],
        );
    }
}

#[test]
fn canvas_method_type_and_arity_errors_are_coded() {
    for invalid in [
        "frame.clear(1)",
        "frame.pixel(1, Color.red)",
        "frame.line(point, point)",
        "frame.rect(point, Color.red)",
        "frame.fill_rect(point, Color.red)",
        "frame.circle(point, true, Color.red)",
        "frame.fill_circle(point, 1.0)",
        "frame.checksum(1)",
    ] {
        let source = format!(
            "new Canvas frame = canvas(8, 8)\nnew Vec2 point = {{x = 1.0, y = 1.0}}\n{invalid}\n"
        );
        let error = support::frontend(&source).expect_err(invalid);
        assert!(
            error.contains("Semantic error") && error.contains("SC-SEM-"),
            "{invalid}: {error}"
        );
    }
}

#[test]
fn e2e_channel_methods_cover_full_empty_timeout_close_and_drain() {
    run(
        r#"
Channel(Int) values = channel(1)
new Bool accepted = values.try_send(11)
output(accepted)
output(not values.try_send(22))
new Int first = values.receive()
output(first == 11)
values.send(33)
new Int received = 0
received = values.receive_for(0ms) on error { output(false) }
output(received == 33)
received = values.receive_for(0ms) on error { if timed_out { output("timeout") } }
values.send_for(44, 0ms) on error { output(false) }
values.send_for(55, 0ms) on error { if timed_out { output("timeout") } }
values.close()
received = values.receive() on error { output(false) }
output(received == 44)
received = values.receive() on error { output("drained") }
"#,
        &[
            "true", "true", "true", "true", "timeout", "timeout", "true", "drained",
        ],
    );
}

#[test]
fn channel_methods_reject_bad_payload_timeout_and_arity() {
    for invalid in [
        "values.send(true)",
        "values.try_send(true)",
        "values.receive(1)",
        "values.send_for(1, 10) on error { return 1 }",
        "new Int value = 0\nvalue = values.receive_for(10) on error { return 1 }",
        "values.close(1)",
    ] {
        let error = support::frontend(&format!("Channel(Int) values = channel(1)\n{invalid}\n"))
            .expect_err(invalid);
        assert!(error.contains("SC-SEM-"), "{error}");
    }
}

#[test]
fn e2e_file_methods_cover_append_empty_and_wrong_mode_recovery() {
    run(
        r#"
fn test_files() returns Int {
    new File writer = fs.open("data.txt", FileMode.Write) on error { return -1 }
    writer.write("first") on error { return -2 }
    writer.close() on error { return -3 }
    new File appender = fs.open("data.txt", FileMode.Append) on error { return -4 }
    appender.write("+second") on error { return -5 }
    appender.close() on error { return -6 }
    new File reader = fs.open("data.txt", FileMode.Read) on error { return -7 }
    new Text contents = reader.read_all() on error { return -8 }
    output(contents == "first+second")
    reader.write("invalid") on error { output("read-only") }
    reader.close() on error { return -9 }
    new File empty = fs.open("empty.txt", FileMode.Write) on error { return -10 }
    empty.close() on error { return -11 }
    new File empty_reader = fs.open("empty.txt", FileMode.Read) on error { return -12 }
    new Text data = empty_reader.read_all() on error { return -13 }
    output(len(data) == 0)
    return 0
}
output(test_files() == 0)
"#,
        &["true", "read-only", "true", "true"],
    );
}

#[test]
fn e2e_memory_clear_reuse_child_and_static_regions() {
    run(
        r#"
Memory parent = memory.static(4kb)
new Int cycle = 0
while cycle < 3 {
    place in parent {
        Memory child = memory.child(1kb)
        place in child {
            new Text text = concat("cycle", " text")
            new Text List values = []
            values.push(text)
            values[0] = "stored"
            new Text saved = values[0]
            output(saved)
        } on error { output("child overflow") }
    } on error { output("parent overflow") }
    parent.reset()
    cycle = cycle + 1
}
Memory small = memory(32b)
place in small {
    new Text large = concat("this allocation is too large", " for the small region")
} on error {
    output("overflow")
    small.reset()
}
"#,
        &["stored", "stored", "stored", "overflow"],
    );
}
