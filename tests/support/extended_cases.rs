#[derive(Clone)]
pub struct Case {
    pub name: &'static str,
    pub source: String,
    pub expected: Vec<String>,
    pub poison: bool,
    pub leaks: bool,
    pub defect: Option<&'static str>,
    pub c_tail: &'static str,
}

fn case(name: &'static str, source: &str, expected: &[&str]) -> Case {
    Case {
        name,
        source: source.into(),
        expected: expected.iter().map(|s| (*s).into()).collect(),
        poison: false,
        leaks: false,
        defect: None,
        c_tail: "",
    }
}

pub fn ownership() -> Vec<Case> {
    let mut cases = vec![
        case(
            "returned_integer_list",
            "fn make() returns Int List {\nnew Int List values = [10, 20]\nreturn values\n}\nnew Int List values = make()\nvalues[0] = 30\noutput(values[0])\noutput(values[1])",
            &["30", "20"],
        ),
        case(
            "returned_struct_text",
            "struct Item { Text name }\nfn make() returns Item {\nnew Text text = concat(\"hel\", \"lo\")\nnew Item item = {name = text}\nreturn item\n}\nnew Item result = make()\noutput(result.name)",
            &["hello"],
        ),
        case(
            "text_parameter_return",
            "fn identity(Text value) returns Text {\nreturn value\n}\nnew Text text = concat(\"hel\", \"lo\")\nnew Text result = identity(text)\noutput(result)\noutput(text)",
            &["hello", "hello"],
        ),
        case(
            "view_list_indexes",
            "fn first(view Int List values) returns Int {\nreturn values[0]\n}\nnew Int List values = [42]\noutput(first(view values))",
            &["42"],
        ),
        case(
            "edit_list_index",
            "fn replace(edit Int List values) {\nvalues[0] = 42\n}\nnew Int List values = [1]\nreplace(edit values)\noutput(values[0])",
            &["42"],
        ),
        case(
            "edit_scalar_forwarding",
            "fn increment(edit Int value) {\nvalue = value + 1\n}\nfn forward(edit Int value) {\nincrement(edit value)\n}\nnew Int value = 41\nforward(edit value)\noutput(value)",
            &["42"],
        ),
        case(
            "view_scalar_forwarding",
            "fn observe(view Int value) returns Int {\nreturn value\n}\nfn forward(view Int value) returns Int {\nreturn observe(view value)\n}\nnew Int value = 42\noutput(forward(view value))",
            &["42"],
        ),
        case(
            "move_canvas_roundtrip",
            "fn forward(move Canvas frame) returns Canvas {\nframe.clear(Color.red)\nreturn move frame\n}\nnew Canvas frame = canvas(2, 2)\nnew Canvas returned = forward(move frame)\nnew Canvas reference = canvas(2, 2)\nreference.clear(Color.red)\noutput(returned.checksum() == reference.checksum())",
            &["true"],
        ),
        case(
            "canvas_factory_cleanup",
            "fn make() returns Canvas {\nnew Canvas frame = canvas(2, 2)\nreturn move frame\n}\nnew Canvas frame = make()\nframe.clear(Color.red)\noutput(true)",
            &["true"],
        ),
        case(
            "text_list_alias",
            "new Text text = concat(\"hel\", \"lo\")\nnew Text List words = [text]\nnew Text saved = words[0]\nwords[0] = \"other\"\noutput(saved)",
            &["hello"],
        ),
        case(
            "list_copy_mutation",
            "new Int List original = [1, 2]\nnew Int List copied = original\ncopied[0] = 42\noutput(len(original))\noutput(copied[0])",
            &["2", "42"],
        ),
        case(
            "task_allocated_text_result",
            "fn make() returns Text {\nnew Text text = concat(\"hel\", \"lo\")\nreturn text\n}\nTask(Text) task = run make()\nnew Text result = wait task\noutput(result)",
            &["hello"],
        ),
        case(
            "channel_struct_text_lifetime",
            "struct Item { Text name }\nfn deliver(Channel(Item) items) {\nnew Text text = concat(\"hel\", \"lo\")\nnew Item item = {name = text}\nitems.send(item)\n}\nChannel(Item) items = channel(1)\nTask task = run deliver(items)\nwait task\nnew Item result = items.receive()\noutput(result.name)",
            &["hello"],
        ),
        case(
            "function_region_restoration",
            "fn preview(Memory scratch) {\nplace in scratch {\nnew Text text = concat(\"hel\", \"lo\")\noutput(text)\n}\n}\nMemory scratch = memory(4kb)\npreview(scratch)\nscratch.clear()\nnew Text value = concat(\"out\", \"side\")\noutput(value)",
            &["hello", "outside"],
        ),
        case(
            "text_binding_alias_cleanup",
            "new Text first = concat(\"hel\", \"lo\")\nnew Text second = first\noutput(first)\noutput(second)",
            &["hello", "hello"],
        ),
        case(
            "struct_field_survives_assignment",
            "struct Item { Text name }\nnew Item saved = {name = \"\"}\nnew Int i = 0\nwhile i < 1 {\nnew Text text = concat(\"hel\", \"lo\")\nsaved.name = text\ni = i + 1\n}\noutput(saved.name)",
            &["hello"],
        ),
        case(
            "view_struct_forwarding",
            "struct Item { Int value }\nfn inspect(view Item item) returns Int { return item.value }\nfn forward(view Item item) returns Int { return inspect(view item) }\nnew Item item = {value = 42}\noutput(forward(view item))",
            &["42"],
        ),
        case(
            "edit_struct_forwarding",
            "struct Item { Int value }\nfn change(edit Item item) { item.value = 42 }\nfn forward(edit Item item) { change(edit item) }\nnew Item item = {value = 1}\nforward(edit item)\noutput(item.value)",
            &["42"],
        ),
        case(
            "function_returns_text_list",
            "fn make() returns Text List {\nnew Text text = concat(\"hel\", \"lo\")\nnew Text List values = [text]\nreturn values\n}\nnew Text List values = make()\nnew Text saved = values[0]\noutput(saved)",
            &["hello"],
        ),
        case(
            "return_indexed_text",
            "fn make() returns Text {\nnew Text List values = [\"hello\"]\nreturn values[0]\n}\nnew Text saved = make()\noutput(saved)",
            &["hello"],
        ),
        case(
            "move_channel_roundtrip",
            "fn relay(move Channel(Int) messages) returns Channel(Int) {\nmessages.send(42)\nreturn move messages\n}\nChannel(Int) original = channel(1)\nChannel(Int) returned = relay(move original)\nnew Int value = returned.receive()\noutput(value)\nreturned.close()",
            &["42"],
        ),
        case(
            "local_text_on_early_return_cleanup",
            "fn compute() returns Int {\nnew Text text = concat(\"hel\", \"lo\")\nif len(text) == 5 { return 42 }\nreturn 0\n}\noutput(compute())",
            &["42"],
        ),
        case(
            "loop_text_break_cleanup",
            "new Int i = 0\nwhile i < 1 {\nnew Text text = concat(\"hel\", \"lo\")\noutput(text)\nbreak\n}",
            &["hello"],
        ),
        case(
            "loop_text_continue_cleanup",
            "new Int i = 0\nwhile i < 5 {\ni = i + 1\nnew Text text = concat(\"hel\", \"lo\")\noutput(text)\ncontinue\n}",
            &["hello"; 5],
        ),
        case(
            "loop_list_break_cleanup",
            "new Int i = 0\nwhile i < 1 {\nnew Int List values = [1, 2]\noutput(len(values))\nbreak\n}",
            &["2"],
        ),
        case(
            "loop_list_normal_cleanup",
            "new Int i = 0\nwhile i < 5 {\nnew Int List values = [1, 2]\noutput(len(values))\ni = i + 1\n}",
            &["2"; 5],
        ),
        case(
            "loop_text_normal_cleanup",
            "new Int i = 0\nwhile i < 5 {\nnew Text text = concat(\"hel\", \"lo\")\noutput(text)\ni = i + 1\n}",
            &["hello"; 5],
        ),
    ];
    for c in &mut cases {
        c.poison = matches!(
            c.name,
            "returned_struct_text"
                | "text_parameter_return"
                | "text_list_alias"
                | "task_allocated_text_result"
                | "channel_struct_text_lifetime"
                | "struct_field_survives_assignment"
                | "function_returns_text_list"
                | "return_indexed_text"
        );
        c.leaks = matches!(
            c.name,
            "returned_integer_list"
                | "canvas_factory_cleanup"
                | "list_copy_mutation"
                | "text_binding_alias_cleanup"
                | "local_text_on_early_return_cleanup"
                | "loop_text_break_cleanup"
                | "loop_text_continue_cleanup"
                | "loop_list_break_cleanup"
                | "loop_list_normal_cleanup"
                | "loop_text_normal_cleanup"
        );
        c.defect = match c.name {
            "returned_struct_text" | "task_allocated_text_result" => Some("KR-007"),
            "list_copy_mutation" => Some("KR-023"),
            "channel_struct_text_lifetime" => Some("KR-024"),
            "struct_field_survives_assignment" => Some("KR-011"),
            "loop_text_break_cleanup" | "loop_text_continue_cleanup" => Some("KR-029"),
            "loop_list_break_cleanup" | "loop_list_normal_cleanup" => Some("KR-019"),
            _ => None,
        };
    }
    cases
}

pub fn numbers() -> Vec<Case> {
    let mut cases = Vec::new();
    for (ty, width, low, high) in [
        ("i8", 8, "-128", "127"),
        ("i16", 16, "-32768", "32767"),
        ("i32", 32, "-2147483648", "2147483647"),
        ("i64", 64, "-9223372036854775807 - 1", "9223372036854775807"),
    ] {
        let name = match ty {
            "i8" => "signed_bits_i8",
            "i16" => "signed_bits_i16",
            "i32" => "signed_bits_i32",
            _ => "signed_bits_i64",
        };
        let _ = low;
        let source = format!(
            "new {ty} high = {high}\nnew {ty} low = -high - 1\nnew {ty} minus = -1\noutput(bit_shift_right(minus, 1) == high)\noutput(bit_shift_left(minus, {}) == low)\noutput(wrapping_add(high, 1) == low)\noutput(wrapping_sub(low, 1) == high)\noutput(wrapping_neg(low) == low)\noutput(bit_toggle(low, {}) == 0)",
            width - 1,
            width - 1
        );
        cases.push(case(name, &source, &["true"; 6]));
    }
    for (ty, width, high) in [
        ("u8", 8, "255"),
        ("u16", 16, "65535"),
        ("u32", 32, "4294967295"),
        ("u64", 64, "bit_not(zero)"),
    ] {
        let name = match ty {
            "u8" => "unsigned_bits_u8",
            "u16" => "unsigned_bits_u16",
            "u32" => "unsigned_bits_u32",
            _ => "unsigned_bits_u64",
        };
        let source = format!(
            "new {ty} zero = 0\nnew {ty} high = {high}\nnew {ty} one = 1\nnew {ty} highest = bit_shift_left(one, {})\noutput(wrapping_add(high, 1) == 0)\noutput(wrapping_sub(zero, 1) == high)\noutput(bit_shift_right(highest, {}) == 1)\noutput(bit_is_set(highest, {}))\noutput(bit_clear(highest, {}) == 0)\noutput(bit_not(high) == 0)",
            width - 1,
            width - 1,
            width - 1,
            width - 1
        );
        cases.push(case(name, &source, &["true"; 6]));
    }
    cases.extend([
        case("duration_large_roundtrip", "new Duration value = 1min\nnew i64 nanos = as_nanoseconds(value)\noutput(nanos)\nnew Duration divided = value / 60\noutput(as_nanoseconds(divided))\noutput(as_nanoseconds(value - divided * 60))", &["60000000000", "1000000000", "0"]),
        case("bytes_large_roundtrip", "new ByteSize value = 1tb\nnew i64 bytes = as_bytes(value)\noutput(bytes)\nnew ByteSize divided = value / 1024\noutput(as_bytes(divided))\noutput(as_bytes(value - divided * 1024))", &["1099511627776", "1073741824", "0"]),
        case("angle_periodic_identity", "new Angle value = 90deg\noutput(abs(sin(value + 360deg) - sin(value)) < 0.00001)\noutput(abs(as_radians(normalize_angle(270deg)) - as_radians(-90deg)) < 0.00001)", &["true", "true"]),
        case("u64_exact_conversion", "new u64 zero = 0\nnew u64 maximum = bit_not(zero)\nnew u64 result = 0\nresult = as_u64(maximum) on error { return 1 }\noutput(result == maximum)\noutput(result > zero)", &["true", "true"]),
        case("i64_exact_conversion", "new i64 maximum = 9223372036854775807\nnew i64 result = 0\nresult = as_i64(maximum) on error { return 1 }\noutput(result == maximum)", &["true"]),
        case("wide_integer_math", "new i64 positive = 5000000000\nnew i64 negative = -positive\noutput(abs(negative) == positive)\noutput(min(positive, positive) == positive)\noutput(max(positive, positive) == positive)\noutput(clamp(positive, positive, positive) == positive)\noutput(sign(negative) == -1)", &["true"; 5]),
        case("i32_minimum_literal", "new i32 minimum = -2147483648\nnew i32 maximum = 2147483647\noutput(minimum == -maximum - 1)", &["true"]),
        case("checked_integer_conversion_error_preserves_target", "new i64 negative = -1\nnew u64 value = 42\nvalue = as_u64(negative) on error { output(\"negative\") }\noutput(value)\nnew u64 zero = 0\nnew u64 largest = bit_not(zero)\nnew i64 signed_value = 42\nsigned_value = as_i64(largest) on error { output(\"too wide\") }\noutput(signed_value)", &["negative", "42", "too wide", "42"]),
        case("negative_zero_ieee_sign", "new f64 one = 1.0\nnew f64 positive = 0.0\nnew f64 negative = -0.0\noutput(one / positive > 0.0)\noutput(one / negative < 0.0)", &["true", "true"]),
        case("f64_list_math_width", "new f64 value = 1.0000000001\nnew f64 List values = [value]\noutput(values[0] == value)\noutput(abs(values[0]) == value)\noutput(min(values[0], value) == value)\noutput(max(values[0], value) == value)\noutput(clamp(values[0], value, value) == value)", &["true"; 5]),
        case("f64_struct_math_width", "struct Sample { f64 value }\nnew f64 value = 1.0000000001\nnew Sample sample = {value = value}\noutput(abs(sample.value) == value)\noutput(min(sample.value, value) == value)\noutput(max(sample.value, value) == value)", &["true"; 3]),
        case("f64_literal_precision", "new f64 value = 1.0000000001\nnew f64 unit = 1.0\noutput(value > unit)\noutput(value - unit > 0.00000000009)\noutput(value - unit < 0.00000000011)", &["true"; 3]),
    ]);
    for c in &mut cases {
        if c.name == "i32_minimum_literal" {
            c.defect = Some("KR-005");
        }
        if c.name == "negative_zero_ieee_sign" {
            c.defect = Some("KR-027");
        }
    }
    cases
}

pub fn data() -> Vec<Case> {
    let mut cases = vec![
        case(
            "struct_list_pop_and_default",
            "struct Point { Int x Int y }\nnew Point first = {x = 1, y = 2}\nnew Point List points = [first]\nnew Point last = {x = 0, y = 0}\nlast = points.pop() on error { return 1 }\noutput(last.x)\nnew Point missing = points[5]\noutput(missing.x)",
            &["1", "0"],
        ),
        case(
            "label_list_mutation",
            "label Status { Ok = 0 Ready = 7 }\nnew Status List states = [Status.Ok]\nstates[0] = Status.Ready\nnew Status saved = states[0]\noutput(saved == Status.Ready)\nnew Status popped = Status.Ok\npopped = states.pop() on error { return 1 }\noutput(popped == Status.Ready)",
            &["true", "true"],
        ),
        case(
            "tag_list_mutation",
            "tag Direction { North South }\nnew Direction List states = [Direction.North]\nstates[0] = Direction.South\nnew Direction saved = states[0]\noutput(saved == Direction.South)\nnew Direction popped = Direction.North\npopped = states.pop() on error { return 1 }\noutput(popped == Direction.South)",
            &["true", "true"],
        ),
        case(
            "struct_bool_output",
            "struct Reading { Bool valid }\nnew Reading reading = {valid = true}\noutput(reading.valid)\noutput(not reading.valid)",
            &["true", "false"],
        ),
        case(
            "struct_text_comparison",
            "struct Item { Text name }\nnew Item first = {name = \"hello\"}\nnew Item second = {name = \"hello\"}\noutput(first.name == second.name)\noutput(first.name == \"hello\")",
            &["true", "true"],
        ),
        case(
            "struct_text_method_comparison",
            "struct Item {\nText name\nfn matches(Text other) returns Bool { return my.name == other }\n}\nnew Item value = {name = \"hello\"}\noutput(value.matches(\"hello\"))",
            &["true"],
        ),
        case(
            "boolean_list_output",
            "new Bool List values = [true, false]\noutput(values[0])\noutput(values[1])",
            &["true", "false"],
        ),
        case(
            "task_boolean_direct_output",
            "fn ready() returns Bool { return true }\nTask(Bool) task = run ready()\noutput(wait task)",
            &["true"],
        ),
        case(
            "standalone_key_constants",
            "new Key key = Key.W\noutput(key == Key.W)\nnew MouseButton button = MouseButton.Left\noutput(button == MouseButton.Left)",
            &["true", "true"],
        ),
        case(
            "text_list_distinct_owners",
            "new Text List first = [\"hello\"]\nnew Text saved = first[0]\nnew Text List second = [saved]\nfirst[0] = \"changed\"\nnew Text retained = second[0]\noutput(retained)",
            &["hello"],
        ),
        case(
            "label_channel_task",
            "label Status { Ok = 0 Ready = 7 }\nfn produce(Channel(Status) states) { states.send(Status.Ready) }\nChannel(Status) states = channel(1)\nTask task = run produce(states)\nnew Status saved = states.receive()\nwait task\noutput(saved == Status.Ready)",
            &["true"],
        ),
        case(
            "tag_channel_task",
            "tag Direction { North South }\nfn produce(Channel(Direction) states) { states.send(Direction.South) }\nChannel(Direction) states = channel(1)\nTask task = run produce(states)\nnew Direction saved = states.receive()\nwait task\noutput(saved == Direction.South)",
            &["true"],
        ),
        case(
            "when_subject_evaluated_once",
            "fn subject(edit Int calls) returns Int {\ncalls = calls + 1\nreturn 3\n}\nnew Int calls = 0\nwhen subject(edit calls) {\nis 1 { output(\"one\") }\nis 2 { output(\"two\") }\nis 3 { output(\"three\") }\nelse { output(\"other\") }\n}\noutput(calls)",
            &["three", "1"],
        ),
        case(
            "method_f64_result_width",
            "struct Sample { f64 value fn get() returns f64 { return my.value } }\nnew f64 value = 1.0000000001\nnew Sample sample = {value = value}\noutput(abs(sample.get()) == value)",
            &["true"],
        ),
    ];
    for c in &mut cases {
        c.defect = match c.name {
            "label_list_mutation" | "tag_list_mutation" => Some("KR-025"),
            "label_channel_task" | "tag_channel_task" => Some("KR-026"),
            "task_boolean_direct_output" => Some("KR-016"),
            _ => None,
        };
    }
    cases
}

pub fn generated_bits() -> Vec<Case> {
    let mut result = Vec::new();
    let mut seed = 0xa17d_42e3_u64;
    for (name, ty, width, signed) in [
        ("generated_bits_i8", "i8", 8, true),
        ("generated_bits_u8", "u8", 8, false),
        ("generated_bits_i16", "i16", 16, true),
        ("generated_bits_u16", "u16", 16, false),
    ] {
        let mask = (1_u64 << width) - 1;
        let interpret = |bits: u64| -> i64 {
            let bits = bits & mask;
            if signed && bits & (1 << (width - 1)) != 0 {
                bits as i64 - (1_i64 << width)
            } else {
                bits as i64
            }
        };
        let mut source = String::new();
        let mut expected = Vec::new();
        for index in 0..48 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let left = seed & mask;
            let right = (seed >> 23) & mask;
            let shift = (seed >> 41) % width;
            source.push_str(&format!(
                "new {ty} x{index} = {}\nnew {ty} y{index} = {}\n",
                interpret(left),
                interpret(right)
            ));
            for (op, answer, unary) in [
                ("bit_and", interpret(left & right), false),
                ("bit_or", interpret(left | right), false),
                ("bit_xor", interpret(left ^ right), false),
                ("bit_not", interpret(!left), true),
                ("wrapping_add", interpret(left.wrapping_add(right)), false),
                ("wrapping_sub", interpret(left.wrapping_sub(right)), false),
                ("wrapping_mul", interpret(left.wrapping_mul(right)), false),
                ("wrapping_neg", interpret(left.wrapping_neg()), true),
            ] {
                let arguments = if unary {
                    format!("x{index}")
                } else {
                    format!("x{index}, y{index}")
                };
                source.push_str(&format!(
                    "output(\"{index}:{op}\")\noutput({op}({arguments}) == {answer})\n"
                ));
                expected.extend([format!("{index}:{op}"), "true".into()]);
            }
            for (op, answer) in [
                ("bit_shift_left", interpret(left << shift)),
                ("bit_shift_right", interpret(left >> shift)),
            ] {
                source.push_str(&format!(
                    "output(\"{index}:{op}\")\noutput({op}(x{index}, {shift}) == {answer})\n"
                ));
                expected.extend([format!("{index}:{op}"), "true".into()]);
            }
        }
        let mut entry = case(name, &source, &[]);
        entry.expected = expected;
        result.push(entry);
    }
    result
}

pub fn abi() -> Vec<Case> {
    let mut buffer = case(
        "c_buffer_view_edit_empty",
        r#"
label ErrorCode { Ok = 0 Failed = 1 }
external fn audit_sum(view Buffer(u16) data) returns u64
external danger fn audit_fill(edit Buffer(u16) data)
new u16 List values = [1, 2, 3]
output(audit_sum(view values) == 6)
audit_fill(edit values) on error { return 1 }
output(values[0] == 100)
output(values[2] == 102)
new u16 List empty = []
output(audit_sum(view empty) == 0)
audit_fill(edit empty) on error { return 1 }
output(len(empty))
"#,
        &["true", "true", "true", "true", "0"],
    );
    buffer.c_tail = r#"
uint64_t audit_sum(const uint16_t *data, size_t length) {
    uint64_t total = 0;
    for (size_t i = 0; i < length; ++i) total += data[i];
    return total;
}
int audit_fill(uint16_t *data, size_t length) {
    for (size_t i = 0; i < length; ++i) data[i] = (uint16_t)(100 + i);
    return 0;
}
"#;
    let mut layout = case(
        "c_struct_mixed_layout_roundtrip",
        r#"
external struct Sample { u8 marker u64 count f64 value Bool valid }
external fn audit_relay(Sample value) returns Sample
new Sample original = {marker = 255, count = 5000000000, value = 1.25, valid = true}
new Sample returned = audit_relay(original)
output(returned.marker == original.marker)
output(returned.count == original.count)
output(returned.value == original.value)
output(returned.valid == original.valid)
"#,
        &["true"; 4],
    );
    layout.c_tail = "\nSample audit_relay(Sample value) { return value; }\n";
    vec![buffer, layout]
}

pub fn canvas_properties() -> Vec<Case> {
    let mut source = String::from(
        "new Canvas actual = canvas(8, 8)\nnew Canvas reference = canvas(8, 8)\nnew Vec2 point = {x = 0.0, y = 0.0}\n",
    );
    let mut seed = 20261001_u64;
    for index in 0..32 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let x = (seed % 13) as i32 - 6;
        let y = ((seed >> 16) % 13) as i32 - 6;
        let width = ((seed >> 32) % 7) as i32;
        let height = ((seed >> 48) % 7) as i32;
        source.push_str(&format!("actual.clear(Color.black)\nreference.clear(Color.black)\nactual.fill_rect(rect({x}.0, {y}.0, {width}.0, {height}.0), Color.red)\n"));
        for py in 0..8 {
            for px in 0..8 {
                if px >= x && px < x + width && py >= y && py < y + height {
                    source.push_str(&format!(
                        "point.x = {px}.0\npoint.y = {py}.0\nreference.pixel(point, Color.red)\n"
                    ));
                }
            }
        }
        source.push_str(&format!(
            "output(\"rect:{index}\")\noutput(actual.checksum() == reference.checksum())\n"
        ));
    }
    let mut entry = case("canvas_rect_clipping_independent_pixels", &source, &[]);
    for index in 0..32 {
        entry
            .expected
            .extend([format!("rect:{index}"), "true".into()]);
    }
    vec![entry]
}

pub fn concurrency() -> Vec<Case> {
    let mut cases = Vec::new();
    for (name, capacity) in [
        ("five_producers_capacity_one", 1),
        ("five_producers_capacity_three", 3),
        ("five_producers_capacity_sixteen", 16),
    ] {
        let source = format!(
            r#"
fn produce(Channel(Int) messages, Int base) {{
    new Int i = 0
    while i < 40 {{
        messages.send(base + i)
        i = i + 1
    }}
}}
Channel(Int) messages = channel({capacity})
Task p0 = run produce(messages, 0)
Task p1 = run produce(messages, 40)
Task p2 = run produce(messages, 80)
Task p3 = run produce(messages, 120)
Task p4 = run produce(messages, 160)
new Int List seen = []
new Int i = 0
while i < 200 {{
    seen.push(0)
    i = i + 1
}}
new Int List previous = [-1, 39, 79, 119, 159]
i = 0
new Bool ordered = true
while i < 200 {{
    new Int value = messages.receive()
    if value < 0 or value >= 200 {{
        ordered = false
    }} else {{
        seen[value] = seen[value] + 1
        new Int producer = value / 40
        if value != previous[producer] + 1 {{ ordered = false }}
        previous[producer] = value
    }}
    i = i + 1
}}
wait p0
wait p1
wait p2
wait p3
wait p4
new Bool unique = true
iterate seen as count {{
    if count != 1 {{ unique = false }}
}}
messages.close()
output(unique)
output(ordered)
"#
        );
        cases.push(case(name, &source, &["true", "true"]));
    }
    cases.extend([
        case("five_consumers_exact_delivery", r#"
fn consume(Channel(Int) messages, Channel(Int) receipts) returns Int {
    new Int total = 0
    new Int count = 0
    while count < 40 {
        new Int value = messages.receive()
        receipts.send(value)
        total = total + value
        count = count + 1
    }
    return total
}
Channel(Int) messages = channel(3)
Channel(Int) receipts = channel(200)
Task(Int) p0 = run consume(messages, receipts)
Task(Int) p1 = run consume(messages, receipts)
Task(Int) p2 = run consume(messages, receipts)
Task(Int) p3 = run consume(messages, receipts)
Task(Int) p4 = run consume(messages, receipts)
new Int i = 0
while i < 200 {
    messages.send(i)
    i = i + 1
}
new Int s0 = wait p0
new Int s1 = wait p1
new Int s2 = wait p2
new Int s3 = wait p3
new Int s4 = wait p4
output(s0 + s1 + s2 + s3 + s4)
new Int List seen = []
i = 0
while i < 200 {
    seen.push(0)
    i = i + 1
}
i = 0
while i < 200 {
    new Int value = receipts.receive()
    if value < 0 or value >= 200 { return 2 }
    seen[value] = seen[value] + 1
    i = i + 1
}
new Bool unique = true
iterate seen as count {
    if count != 1 { unique = false }
}
output(unique)
"#, &["19900", "true"]),
        case("close_wakes_five_waiters", r#"
fn await_close(Channel(Int) messages, Channel(Int) ready) returns Int {
    ready.send(1)
    new Int value = 0
    value = messages.receive_for(5s) on error {
        if timed_out { return 2 }
        return 1
    }
    return 3
}
Channel(Int) messages = channel(1)
Channel(Int) ready = channel(5)
Task(Int) p0 = run await_close(messages, ready)
Task(Int) p1 = run await_close(messages, ready)
Task(Int) p2 = run await_close(messages, ready)
Task(Int) p3 = run await_close(messages, ready)
Task(Int) p4 = run await_close(messages, ready)
new Int count = 0
while count < 5 {
    new Int signal = ready.receive()
    count = count + signal
}
messages.close()
new Int s0 = wait p0
new Int s1 = wait p1
new Int s2 = wait p2
new Int s3 = wait p3
new Int s4 = wait p4
output(s0 + s1 + s2 + s3 + s4)
"#, &["5"]),
        case("restart_cancel_receive_fifty_times", r#"
fn blocked(Channel(Int) messages, Channel(Int) ready) returns Int {
    ready.send(1)
    new Int value = 0
    value = messages.receive_for(5s) on error {
        if stopping { return 1 }
        return 2
    }
    return 3
}
fn cycle() returns Int {
    Channel(Int) messages = channel(1)
    Channel(Int) ready = channel(1)
    Task(Int) worker = run blocked(messages, ready)
    new Int signal = ready.receive()
    stop worker
    new Int result = wait worker
    messages.send(42)
    new Int retained = messages.receive()
    if retained != 42 { return 4 }
    return result
}
new Int i = 0
new Int total = 0
while i < 50 {
    total = total + cycle()
    i = i + 1
}
output(total)
"#, &["50"]),
        case("restart_cancel_send_fifty_times", r#"
fn blocked(Channel(Int) messages, Channel(Int) ready) returns Int {
    ready.send(1)
    messages.send_for(22, 5s) on error {
        if stopping { return 1 }
        return 2
    }
    return 3
}
fn cycle() returns Int {
    Channel(Int) messages = channel(1)
    Channel(Int) ready = channel(1)
    messages.send(11)
    Task(Int) worker = run blocked(messages, ready)
    new Int signal = ready.receive()
    stop worker
    new Int result = wait worker
    new Int retained = messages.receive()
    if retained != 11 { return 4 }
    new Bool usable = messages.try_send(33)
    if not usable { return 5 }
    retained = messages.receive()
    if retained != 33 { return 6 }
    return result
}
new Int i = 0
new Int total = 0
while i < 50 {
    total = total + cycle()
    i = i + 1
}
output(total)
"#, &["50"]),
        case("task_completed_before_stop", "fn ready() returns Int { return 42 }\nTask(Int) worker = run ready()\nsleep(20ms)\nstop worker\nnew Int result = wait worker\noutput(result)", &["42"]),
    ]);
    cases
}
