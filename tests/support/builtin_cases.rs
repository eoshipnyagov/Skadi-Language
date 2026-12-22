pub struct Case {
    pub name: &'static str,
    pub body: String,
    pub invalid: Option<String>,
    pub expected: Vec<&'static str>,
}

#[allow(dead_code)]
pub fn requires_unicode_backend(name: &str) -> bool {
    matches!(
        name,
        "replace"
            | "to_text"
            | "text_bytes"
            | "text_from_utf8"
            | "split"
            | "join"
            | "symbol_text"
            | "symbol_code"
            | "symbol_from_text"
            | "symbol_from_code"
            | "rotate"
            | "angle_delta"
            | "lerp_angle"
            | "as_degrees"
            | "duration_from_seconds"
            | "images.load_rgba8"
            | "images.load_png"
            | "fs.working_directory"
            | "fs.executable_directory"
    )
}

fn case(name: &'static str, body: &str, invalid: &str) -> Case {
    Case {
        name,
        body: body.replace("output(false) return", "output(false)\nreturn 0"),
        invalid: Some(invalid.to_owned()),
        expected: vec!["true", "true"],
    }
}

// Each registry entry has executable assertions, not just a mention in a source file.
pub fn cases() -> Vec<Case> {
    let mut cases = vec![
        case("range", "new Int total = 0\niterate range(4) as i { total = total + i }\noutput(total == 6)\ntotal = 0\niterate range(5, 0, -2) as i { total = total + i }\noutput(total == 9)", "iterate range(true) as i { pass }"),
        case("to_text", "output(to_text(90deg) == \"90deg\")\noutput(to_text(1536b) == \"1.5kb\")", "to_text([1])"),
        case("rotate", "new Vec2 a = {x = 1.0, y = 0.0}\nnew Vec2 b = rotate(a, 90deg)\noutput(abs(b.y - 1.0) < 0.0001)\nb = rotate(a, 0deg)\noutput(b.x == 1.0)", "rotate(1, 90deg)"),
        case("angle_delta", "output(abs(as_degrees(angle_delta(350deg, 10deg))-20.0) < 0.0001)\noutput(abs(as_degrees(angle_delta(0deg,180deg))+180.0) < 0.0001)", "angle_delta(0, 90deg)"),
        case("lerp_angle", "output(abs(as_degrees(lerp_angle(350deg,10deg,0.5))) < 0.0001)\noutput(abs(as_degrees(lerp_angle(350deg,10deg,2.0))-30.0) < 0.0001)", "lerp_angle(0deg,90deg,true)"),
        case("as_degrees", "output(abs(as_degrees(90deg)-90.0) < 0.0001)\noutput(as_degrees(0deg) == 0.0)", "as_degrees(90)"),
        case("duration_from_seconds", "new Duration value = duration_from_seconds(0.25) on error { return 1 }\noutput(value == 250ms)\nvalue = duration_from_seconds(sqrt(-1.0)) on error { output(value == 250ms) }", "new Duration value = duration_from_seconds(true) on error { return 1 }"),
        case("replace", "output(replace(\"aaaaa\", \"aa\", \"b\") == \"bba\")\noutput(replace(\"ab\", \"\", \"-\") == \"-a-b-\")", "replace(true, \"a\", \"b\")"),
        case("text_bytes", "new u8 List bytes = text_bytes(\"Я\\0\")\noutput(len(bytes) == 3)\noutput(bytes[0] == 208 and bytes[2] == 0)", "text_bytes(1)"),
        case("text_from_utf8", "new Text text = text_from_utf8([208, 175]) on error { return 1 }\noutput(text == \"Я\")\ntext = text_from_utf8([255]) on error { output(text == \"Я\") }", "new Text text = text_from_utf8([true]) on error { return 1 }"),
        case("join", "output(join([\"a\", \"b\"], \"|\") == \"a|b\")\noutput(join([], \"|\") == \"\")", "join([1], \"|\")"),
        case("symbol_text", "new Symbol symbol = \"Я\"\noutput(symbol_text(symbol) == \"Я\")\noutput(byte_len(symbol_text(\"\\0\")) == 1)", "symbol_text(1)"),
        case("symbol_code", "output(symbol_code(\"Я\") == 1071)\noutput(symbol_code(\"\\0\") == 0)", "symbol_code(true)"),
        case("symbol_from_text", "new Symbol symbol = symbol_from_text(\"Я\") on error { return 1 }\noutput(symbol == \"Я\")\nsymbol = symbol_from_text(\"ab\") on error { output(symbol == \"Я\") }", "new Symbol symbol = symbol_from_text(1) on error { return 1 }"),
        case("symbol_from_code", "new Symbol symbol = symbol_from_code(1071) on error { return 1 }\noutput(symbol == \"Я\")\nsymbol = symbol_from_code(55296) on error { output(symbol == \"Я\") }", "new Symbol symbol = symbol_from_code(true) on error { return 1 }"),
        case("split", "new Text List parts = split(\"a,,b,\", \",\") on error { return 1 }\noutput(len(parts) == 4)\noutput(parts[1] == \"\" and parts[3] == \"\")", "new Text List parts = split(true, \",\") on error { return 1 }"),
        case("byte_len", "output(byte_len(\"Я\") == 2)\noutput(byte_len(\"\") == 0)", "byte_len([1])"),
        case("len", "output(len(\"abc\") == 3)\noutput(len(\"\") == 0)", "len(1)"),
        case("contains", "output(contains(\"abc\", \"b\"))\noutput(contains(\"abc\", \"\"))", "contains(1, \"x\")"),
        case("find", "output(find(\"ababa\", \"ba\") == 1)\noutput(find(\"abc\", \"z\") == -1)", "find(true, \"x\")"),
        case("slice", "output(slice(\"abcde\", 1, 4) == \"bcd\")\noutput(slice(\"abc\", -5, 99) == \"abc\")", "slice(\"abc\", true, 1)"),
        case("concat", "output(concat(\"ab\", \"cd\") == \"abcd\")\noutput(concat(\"\", \"x\") == \"x\")", "concat(1, \"x\")"),
        case("fs.list", "new Text List entries = fs.list(\"fixture\")\noutput(len(entries) == 1)\nnew Text List missing = fs.list(\"missing\")\noutput(len(missing) == 0)", "fs.list(1)"),
        case("fs.is_dir", "new Bool directory = fs.is_dir(\"fixture\")\nnew Bool file = fs.is_dir(\"fixture/data.txt\")\noutput(directory)\noutput(not file)", "fs.is_dir(true)"),
        case("fs.join", "new Text joined = fs.join(\"fixture\", \"data.txt\")\nnew Text bare = fs.join(\"\", \"x\")\noutput(contains(joined, \"data.txt\"))\noutput(bare == \"x\")", "fs.join(1, \"x\")"),
        case("fs.working_directory", "new Path cwd = fs.working_directory() on error { output(false) return }\noutput(fs.is_dir(cwd))\noutput(fs.is_dir(fs.join(cwd, \".\")))", "new Path cwd = fs.working_directory()\noutput(fs.is_dir(cwd))"),
        case("fs.executable_directory", "new Path exe = fs.executable_directory() on error { output(false) return }\noutput(fs.is_dir(exe))\noutput(fs.is_dir(fs.join(exe, \"..\")))", "new Path exe = fs.executable_directory()\noutput(fs.is_dir(exe))"),
        case("fs.open", "new File file = fs.open(\"fixture/data.txt\", FileMode.Read) on error { output(false) return }\nnew Text data = file.read_all() on error { output(false) return }\noutput(data == \"fixture\")\nfile.close() on error { output(false) return }\noutput(true)", "new File file = fs.open(1, FileMode.Read) on error { return }"),
        Case { name: "args", body: "new Text List values = args()\noutput(len(values) == 2)\nnew Text empty = values[1]\noutput(empty == \"\")".into(), invalid: None, expected: vec!["true", "true"] },
        Case { name: "output", body: "output(\"mixed:\", 42, true, 'x')\noutput(\"\")".into(), invalid: Some("new Int List values = []\noutput(values)".into()), expected: vec!["mixed:42truex", ""] },
        case("input", "new Text first = input(\"\")\noutput(first == \"hello\")\nnew Text second = input(\"\")\noutput(second == \"\")", "input(true)"),
        case("read", "output(read(\"fixture/data.txt\") == \"fixture\")\noutput(read(\"missing\") == \"\")", "read(1)"),
        case("write", "output(write(\"written.txt\", \"abc\") == 0)\noutput(read(\"written.txt\") == \"abc\")", "write(\"x\", true)"),
        case("abs", "output(abs(-5) == 5)\noutput(abs(0) == 0)", "abs(true)"),
        case("min", "output(min(3, -2) == -2)\noutput(min(2, 2) == 2)", "min(true, 1)"),
        case("max", "output(max(-3, 2) == 2)\noutput(max(2, 2) == 2)", "max(1, false)"),
        case("clamp", "output(clamp(-2, 0, 4) == 0)\noutput(clamp(9, 0, 4) == 4)", "clamp(true, 0, 1)"),
        case("floor", "output(floor(1.9) == 1.0)\noutput(floor(-1.1) == -2.0)", "floor(\"x\")"),
        case("ceil", "output(ceil(1.1) == 2.0)\noutput(ceil(-1.9) == -1.0)", "ceil(true)"),
        case("round", "output(round(0.5) == 1.0)\noutput(round(-0.5) == -1.0)", "round(true)"),
        case("sign", "output(sign(-3) == -1)\noutput(sign(0) == 0)", "sign(\"x\")"),
        case("trunc", "output(trunc(1.9) == 1.0)\noutput(trunc(-1.9) == -1.0)", "trunc(true)"),
        case("fract", "output(abs(fract(1.25) - 0.25) < 0.0001)\noutput(abs(fract(-1.25) - 0.75) < 0.0001)", "fract(true)"),
        case("lerp", "output(lerp(10.0, 20.0, 0.5) == 15.0)\noutput(lerp(10.0, 20.0, 0.0) == 10.0)", "lerp(1, 2, true)"),
        case("inverse_lerp", "output(inverse_lerp(10.0, 20.0, 15.0) == 0.5)\noutput(inverse_lerp(10.0, 20.0, 10.0) == 0.0)", "inverse_lerp(true, 2, 1)"),
        case("remap", "output(remap(5.0, 0.0, 10.0, 0.0, 100.0) == 50.0)\noutput(remap(0.0, 0.0, 10.0, -1.0, 1.0) == -1.0)", "remap(1, 0, 2, 0, true)"),
        case("smoothstep", "output(smoothstep(0.0, 1.0, 0.5) == 0.5)\noutput(smoothstep(0.0, 1.0, -1.0) == 0.0)", "smoothstep(true, 1, 0)"),
        case("sin", "output(abs(sin(90deg) - 1.0) < 0.0001)\noutput(sin(0deg) == 0.0)", "sin(true)"),
        case("cos", "output(abs(cos(180deg) + 1.0) < 0.0001)\noutput(cos(0deg) == 1.0)", "cos(true)"),
        case("tan", "output(abs(tan(45deg) - 1.0) < 0.0001)\noutput(tan(0deg) == 0.0)", "tan(\"x\")"),
        case("asin", "output(abs(as_radians(asin(1.0)) - PI / 2.0) < 0.0001)\noutput(as_radians(asin(0.0)) == 0.0)", "asin(true)"),
        case("acos", "output(abs(as_radians(acos(-1.0)) - PI) < 0.0001)\noutput(as_radians(acos(1.0)) == 0.0)", "acos(true)"),
        case("atan", "output(abs(as_radians(atan(1.0)) - PI / 4.0) < 0.0001)\noutput(as_radians(atan(0.0)) == 0.0)", "atan(true)"),
        case("atan2", "output(abs(as_radians(atan2(1.0, 0.0)) - PI / 2.0) < 0.0001)\noutput(as_radians(atan2(0.0, 1.0)) == 0.0)", "atan2(1, true)"),
        case("normalize_angle", "output(abs(as_radians(normalize_angle(360deg))) < 0.0001)\noutput(as_radians(normalize_angle(0deg)) == 0.0)", "normalize_angle(\"x\")"),
        case("sqrt", "output(sqrt(9.0) == 3.0)\noutput(sqrt(0.0) == 0.0)", "sqrt(true)"),
        case("root", "output(abs(root(27.0, 3.0) - 3.0) < 0.0001)\noutput(root(0.0, 2.0) == 0.0)", "root(1, true)"),
        case("is_nan", "output(is_nan(sqrt(-1.0)))\nnew f32 zero = 0.0\noutput(not is_nan(zero))", "is_nan(\"x\")"),
        case("is_finite", "new f32 one = 1.0\noutput(is_finite(one))\noutput(not is_finite(sqrt(-1.0)))", "is_finite(\"x\")"),
        case("is_infinite", "output(is_infinite(root(0.0, -1.0)))\nnew f32 one = 1.0\noutput(not is_infinite(one))", "is_infinite(true)"),
        case("deg_to_rad", "output(abs(as_radians(deg_to_rad(180.0)) - PI) < 0.0001)\noutput(as_radians(deg_to_rad(0.0)) == 0.0)", "deg_to_rad(true)"),
        case("rad_to_deg", "output(abs(rad_to_deg(180deg) - 180.0) < 0.0001)\noutput(rad_to_deg(0deg) == 0.0)", "rad_to_deg(true)"),
        case("as_radians", "output(abs(as_radians(180deg) - PI) < 0.0001)\noutput(as_radians(0deg) == 0.0)", "as_radians(true)"),
    ];
    let vectors =
        "new Vec3 x = {x = 3.0, y = 4.0, z = 0.0}\nnew Vec3 zero = {x = 0.0, y = 0.0, z = 0.0}\n";
    for (name, checks, invalid) in [
        (
            "dot",
            "output(dot(x, x) == 25.0)\noutput(dot(x, zero) == 0.0)",
            "dot(1, 2)",
        ),
        (
            "length",
            "output(length(x) == 5.0)\noutput(length(zero) == 0.0)",
            "length(1)",
        ),
        (
            "length_sq",
            "output(length_sq(x) == 25.0)\noutput(length_sq(zero) == 0.0)",
            "length_sq(true)",
        ),
        (
            "normalize",
            "new Vec3 unit = normalize(x)\nnew Vec3 empty = normalize(zero)\noutput(abs(length(unit) - 1.0) < 0.0001)\noutput(length(empty) == 0.0)",
            "normalize(1)",
        ),
        (
            "distance",
            "output(distance(x, zero) == 5.0)\noutput(distance(x, x) == 0.0)",
            "distance(1, 2)",
        ),
        (
            "distance_sq",
            "output(distance_sq(x, zero) == 25.0)\noutput(distance_sq(x, x) == 0.0)",
            "distance_sq(1, 2)",
        ),
        (
            "cross",
            "new Vec3 y = {x = 0.0, y = 0.0, z = 1.0}\nnew Vec3 normal = cross(x, y)\noutput(normal.x == 4.0 and normal.y == -3.0)\noutput(length(cross(x, x)) == 0.0)",
            "cross(1, 2)",
        ),
    ] {
        cases.push(case(name, &format!("{vectors}{checks}"), invalid));
    }
    cases.extend([
        Case { name: "now", body: "new Time first = now()\nnew Time second = now()\noutput(second >= first)\noutput(as_nanoseconds(second - first) >= 0)".into(), invalid: None, expected: vec!["true", "true"] },
        case("elapsed", "new Time start = now()\noutput(as_nanoseconds(elapsed(start)) >= 0)\noutput(as_nanoseconds(elapsed(start)) >= 0)", "elapsed(1)"),
        case("sleep", "sleep(0ns)\noutput(true)\nsleep(1ms)\noutput(true)", "sleep(1)"),
        case("delay", "delay(0ns)\noutput(true)\ndelay(1ms)\noutput(true)", "delay(true)"),
        case("as_nanoseconds", "output(as_nanoseconds(1ns) == 1)\noutput(as_nanoseconds(1min) == 60000000000)", "as_nanoseconds(1)"),
        case("as_bytes", "output(as_bytes(1b) == 1)\noutput(as_bytes(1tb) == 1099511627776)", "as_bytes(1)"),
    ]);
    for (name, ty, good, edge) in [
        ("as_i8", "i8", "12", "-128"),
        ("as_i16", "i16", "12", "-32768"),
        ("as_i32", "i32", "12", "2147483647"),
        ("as_i64", "i64", "12", "9223372036854775807"),
        ("as_u8", "u8", "12", "255"),
        ("as_u16", "u16", "12", "65535"),
        ("as_u32", "u32", "12", "4294967295"),
        ("as_u64", "u64", "12", "9223372036854775807"),
        ("as_int", "Int", "12", "2147483647"),
    ] {
        cases.push(case(name, &format!("new i64 source = {good}\nnew {ty} value = 0\nvalue = {name}(source) on error {{ output(false) return }}\noutput(value == 12)\nnew i64 boundary = {edge}\nnew {ty} limit = 0\nlimit = {name}(boundary) on error {{ output(false) return }}\noutput(limit == {edge})"), &format!("new {ty} value = 0\nvalue = {name}(\"x\") on error {{ return 0 }}")));
    }
    cases.extend([
        case("as_f32", "new f64 source = 1.5\nnew f32 small = 0.0\nsmall = as_f32(source) on error { output(false) return }\noutput(small == 1.5)\nnew f64 zero = 0.0\nnew f32 compact = 0.0\ncompact = as_f32(zero) on error { output(false) return }\noutput(compact == 0.0)", "new f32 value = 0.0\nvalue = as_f32(\"x\") on error { return 0 }"),
        case("as_f64", "new i32 source = 12\noutput(as_f64(source) == 12.0)\nnew f32 zero = 0.0\noutput(as_f64(zero) == 0.0)", "as_f64(\"x\")"),
        case("wrapping_add", "new u8 x = 255\noutput(wrapping_add(x, 1) == 0)\noutput(wrapping_add(x, 0) == 255)", "wrapping_add(true, 1)"),
        case("wrapping_sub", "new u8 x = 0\noutput(wrapping_sub(x, 1) == 255)\noutput(wrapping_sub(x, 0) == 0)", "wrapping_sub(true, 1)"),
        case("wrapping_mul", "new u8 x = 128\noutput(wrapping_mul(x, 2) == 0)\noutput(wrapping_mul(x, 1) == 128)", "wrapping_mul(true, 1)"),
        case("wrapping_neg", "new i8 x = -128\noutput(wrapping_neg(x) == -128)\nnew i8 zero = 0\noutput(wrapping_neg(zero) == 0)", "wrapping_neg(true)"),
    ]);
    for (name, checks, invalid) in [
        (
            "bit_and",
            "output(bit_and(x, 15) == 10)\noutput(bit_and(x, 0) == 0)",
            "bit_and(true, 1)",
        ),
        (
            "bit_or",
            "output(bit_or(x, 15) == 175)\noutput(bit_or(x, 0) == 170)",
            "bit_or(true, 1)",
        ),
        (
            "bit_xor",
            "output(bit_xor(x, 255) == 85)\noutput(bit_xor(x, 170) == 0)",
            "bit_xor(true, 1)",
        ),
        (
            "bit_not",
            "output(bit_not(x) == 85)\nnew u8 zero = 0\noutput(bit_not(zero) == 255)",
            "bit_not(true)",
        ),
        (
            "bit_shift_left",
            "output(bit_shift_left(x, 1) == 84)\noutput(bit_shift_left(x, 0) == 170)",
            "bit_shift_left(true, 1)",
        ),
        (
            "bit_shift_right",
            "output(bit_shift_right(x, 1) == 85)\noutput(bit_shift_right(x, 7) == 1)",
            "bit_shift_right(true, 1)",
        ),
        (
            "bit_is_set",
            "output(bit_is_set(x, 7))\noutput(not bit_is_set(x, 0))",
            "bit_is_set(true, 1)",
        ),
        (
            "bit_set",
            "output(bit_set(x, 0) == 171)\noutput(bit_set(x, 7) == 170)",
            "bit_set(true, 1)",
        ),
        (
            "bit_clear",
            "output(bit_clear(x, 7) == 42)\noutput(bit_clear(x, 0) == 170)",
            "bit_clear(true, 1)",
        ),
        (
            "bit_toggle",
            "output(bit_toggle(x, 0) == 171)\noutput(bit_toggle(x, 7) == 42)",
            "bit_toggle(true, 1)",
        ),
        (
            "bit_write",
            "output(bit_write(x, 0, true) == 171)\noutput(bit_write(x, 7, false) == 42)",
            "bit_write(true, 1, false)",
        ),
    ] {
        cases.push(case(name, &format!("new u8 x = 170\n{checks}"), invalid));
    }
    cases.extend([
        case("color", "new Canvas actual = canvas(1, 1)\nnew Canvas expected = canvas(1, 1)\nactual.clear(color(204, 102, 102, 255))\nexpected.clear(Color.red)\noutput(actual.checksum() == expected.checksum())\nactual.clear(color(29, 31, 33, 255))\nexpected.clear(Color.black)\noutput(actual.checksum() == expected.checksum())", "color(true, 0, 0, 0)"),
        case("color_hex", "new Canvas actual = canvas(1, 1)\nnew Canvas expected = canvas(1, 1)\nactual.clear(color_hex(\"#cc6666\", 255))\nexpected.clear(Color.red)\noutput(actual.checksum() == expected.checksum())\nactual.clear(color_hex(\"1d1f21\", 255))\nexpected.clear(Color.black)\noutput(actual.checksum() == expected.checksum())", "color_hex(1, 0)"),
        case("rect", "new Canvas actual = canvas(2, 3)\nnew Canvas expected = canvas(2, 3)\nactual.fill_rect(rect(0.0, 0.0, 2.0, 3.0), Color.red)\nexpected.clear(Color.red)\noutput(actual.checksum() == expected.checksum())\nactual.fill_rect(rect(0.0, 0.0, 0.0, 0.0), Color.blue)\noutput(actual.checksum() == expected.checksum())", "rect(true, 0, 1, 1)"),
        case("canvas", "new Canvas frame = canvas(2, 3)\nnew Canvas pixel = canvas(1, 1)\noutput(frame.checksum() != pixel.checksum())\nnew Canvas same = canvas(2, 3)\noutput(frame.checksum() == same.checksum())", "canvas(true, 1)"),
        Case {
            name: "images.load_rgba8",
            body: "new Image sprite = images.load_rgba8(\"missing.rgba\", 1, 1) on error {\n    output(true)\n    output(true)\n    return 0\n}\noutput(false)".into(),
            invalid: Some("images.load_rgba8(\"missing.rgba\", 1, 1)".into()),
            expected: vec!["true", "true"],
        },
        Case {
            name: "images.load_png",
            body: "new Image sprite = images.load_png(\"missing.png\") on error {\n    output(true)\n    output(true)\n    return 0\n}\noutput(false)".into(),
            invalid: Some("images.load_png()".into()),
            expected: vec!["true", "true"],
        },
    ]);
    cases
}
