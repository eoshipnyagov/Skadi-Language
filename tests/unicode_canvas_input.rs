mod support;

fn generate(source: &str) -> Result<String, String> {
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap())?;
    v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
        .map(|output| output.c_code)
}
fn run_c(c: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let flags = if cfg!(windows) {
            vec![
                opt,
                "-Werror=incompatible-pointer-types",
                "-Werror=discarded-qualifiers",
                "-luser32",
                "-lgdi32",
            ]
        } else {
            vec![
                opt,
                "-Werror=incompatible-pointer-types",
                "-Werror=discarded-qualifiers",
            ]
        };
        let exe = support::build(&cc, c, &workspace.0, &flags).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
    }
}
fn run(source: &str, expected: &[&str]) {
    for source in [
        source.to_string(),
        v01::formatter::format_source(source).unwrap(),
    ] {
        run_c(
            &support::check_heap_allocations_at_exit(&generate(&source).unwrap()),
            expected,
        );
    }
}

#[test]
fn key_and_mouse_button_inventory_lists_and_nominal_type_checks_work_without_window() {
    let mut keys = (b'A'..=b'Z')
        .map(|key| (String::from_utf8(vec![key]).unwrap(), key as i64))
        .collect::<Vec<_>>();
    keys.extend((0..=9).map(|key| (format!("Digit{key}"), 48 + key)));
    keys.extend((1..=12).map(|key| (format!("F{key}"), 111 + key)));
    for name in [
        "Space",
        "Escape",
        "Enter",
        "Tab",
        "Backspace",
        "Left",
        "Up",
        "Right",
        "Down",
        "Shift",
        "Control",
        "Alt",
    ] {
        keys.push((name.into(), 0));
    }
    let values = keys
        .iter()
        .map(|(key, _)| format!("Key.{key}"))
        .collect::<Vec<_>>()
        .join(",");
    let source = format!(
        "new Key List keys = [{values}]\nnew Key List saved = keys\nkeys[0] = Key.W\nnew Key key = Key.A\nkey = keys.pop() on error {{ return 1 }}\noutput(len(keys), \"|\", saved[0] == Key.A, \"|\", key == Key.Alt)\nnew MouseButton List buttons = [MouseButton.Left, MouseButton.Middle, MouseButton.Right]\nnew MouseButton button = MouseButton.Left\nbutton = buttons.pop() on error {{ return 2 }}\noutput(button == MouseButton.Right)"
    );
    let c = generate(&source).unwrap();
    assert!(!c.contains("typedef struct { SkWindowState *state; } SkWindow"));
    run(&source, &["59|true|true", "true"]);
}

#[test]
fn readonly_input_queries_and_nested_fields_use_existing_snapshot_without_heap_work() {
    let source = r#"
fn inspect(view Input controls, view MouseInput mouse) returns Bool {
    new ButtonState key = controls.key(Key.W)
    new ButtonState click = mouse.button(MouseButton.Left)
    return key.down and key.pressed and not key.released and click.pressed and controls.mouse.position.x == 3.0 and mouse.delta.y == 2.0 and mouse.wheel == 1.0
}
"#;
    let c = generate(source).unwrap();
    let prefix = &c[..c.find("int main(void)").unwrap()];
    let c = format!(
        r#"{prefix}
int main(void) {{
    SkInput controls = {{0}};
    controls.keys[87] = (SkButtonState){{true,true,false}};
    controls.mouse.buttons[0].pressed=true;
    controls.mouse.position.x=3.0f;
    controls.mouse.delta.y=2.0f;
    controls.mouse.wheel=1.0f;
    bool result=false;
    if(!__sku_0(&controls,&controls.mouse,&result) || !result) return 1;
    if(sk_temp_current || sk_mem_current()) return 2;
    puts("ok"); return 0;
}}
"#
    )
    .replace(
        "static void* sk_alloc_bytes_in(SkMemoryRegion *region, size_t size) {",
        "static void* sk_alloc_bytes_in(SkMemoryRegion *region, size_t size) {\nabort();",
    );
    run_c(&c, &["ok"]);
}

#[test]
fn frame_snapshot_handles_fast_edges_multiple_keys_and_resets_at_next_frame() {
    let source = "fn snapshot(view Window window) returns Input { return window.input }\nfn dependency() { Window window = windows.open(\"unused\",8,8)\nwindow.close() }";
    let c = generate(source).unwrap();
    let prefix = &c[..c.find("int main(void)").unwrap()];
    let c = format!(
        r#"{prefix}
int main(void) {{
    SkWindowState state={{0}};
    SkWindow window={{&state}};
    state.open=true; state.needs_snapshot=true;
    state.pending.keys[87]=(SkButtonState){{false,true,true}};
    state.pending.keys[65]=(SkButtonState){{true,true,false}};
    state.pending.mouse.buttons[0]=(SkButtonState){{false,true,true}};
    state.pending.mouse.position=(Vec2){{3,4}};
    state.pending.mouse.delta=(Vec2){{2,1}};
    state.pending.mouse.wheel=2;
    SkInput first={{0}},same={{0}},next={{0}};
    if(!__sku_0(&window,&first)) return 1;
    if(first.keys[87].down || !first.keys[87].pressed || !first.keys[87].released || !first.keys[65].down) return 2;
    state.pending.keys[65].down=false; state.pending.keys[65].released=true;
    if(!__sku_0(&window,&same) || !same.keys[65].down) return 3;
    state.needs_snapshot=true;
    if(!__sku_0(&window,&next)) return 4;
    if(next.keys[87].pressed || next.keys[87].released || next.keys[65].down || !next.keys[65].released) return 5;
    if(next.mouse.wheel || next.mouse.delta.x || next.mouse.delta.y || next.mouse.position.x != 3) return 6;
    if(!first.keys[65].down || first.mouse.wheel!=2) return 7;
    puts("ok"); return 0;
}}
"#
    );
    run_c(&c, &["ok"]);
}

#[test]
fn input_snapshots_have_value_semantics_through_records_lists_tasks_and_channels() {
    let source = r#"
struct Frame { Input controls ButtonState List buttons }
fn process(Input controls) returns Input { controls.mouse.wheel = 9.0
return controls }
fn inspect(view Input controls) returns Bool {
    new Frame frame = {controls = controls, buttons = [controls.key(Key.W)]}
    new Input List values = [controls]
    new Input List saved = values
    new MouseInput List mice = [controls.mouse]
    new MouseInput mouse = mice[0]
    mouse.wheel = 5.0
    mice[0] = mouse
    new ButtonState last = controls.key(Key.A)
    last = frame.buttons.pop() on error { return false }
    Task(Input) worker = run process(controls)
    new Input result = wait worker
    Channel(Input) messages = channel(1)
    messages.send(result)
    result.mouse.wheel = 7.0
    new Input received = messages.receive()
    messages.close()
    new Input original = saved[0]
    new MouseInput edited_mouse = mice[0]
    return last.pressed and original.mouse.wheel == 1.0 and controls.mouse.wheel == 1.0 and edited_mouse.wheel == 5.0 and received.mouse.wheel == 9.0
}
"#;
    let c = generate(source).unwrap();
    let inspect = c.find("bool __sku_1(").expect("inspect signature");
    assert!(inspect > 0);
    let prefix = &c[..c.find("int main(void)").unwrap()];
    let c = format!(
        r#"{prefix}
int main(void) {{
    SkInput input={{0}};
    input.keys[87].pressed=true;
    input.mouse.wheel=1;
    bool result=false;
    if(!__sku_1(&input,&result) || !result) return 1;
    if(sk_temp_current || sk_mem_current()) return 2;
    puts("ok"); return 0;
}}
"#
    );
    run_c(&c, &["ok"]);
}

#[cfg(windows)]
#[test]
fn win32_messages_reach_source_snapshot_and_reset_after_present() {
    let source = "fn snapshot(view Window window) returns Input { return window.input }\nfn dependency() { Window window = windows.open(\"unused\",8,8)\nwindow.close() }";
    let c = generate(source)
        .unwrap()
        .replace("ShowWindow(hwnd, SW_SHOW);", "ShowWindow(hwnd, SW_HIDE);");
    let prefix = &c[..c.find("int main(void)").unwrap()];
    let c = format!(
        r#"{prefix}
int main(void) {{
    SkWindow window=sk_window_open("Скади🙂",8,8);
    SkCanvas frame=sk_canvas_create(8,8);
    HWND hwnd=window.state->hwnd;
    PostMessageA(hwnd,WM_KEYDOWN,'W',0);
    PostMessageA(hwnd,WM_KEYUP,'W',0);
    PostMessageA(hwnd,WM_MOUSEMOVE,0,MAKELPARAM(3,4));
    PostMessageA(hwnd,WM_MOUSEMOVE,0,MAKELPARAM(5,7));
    PostMessageA(hwnd,WM_LBUTTONDOWN,MK_LBUTTON,MAKELPARAM(5,7));
    PostMessageA(hwnd,WM_LBUTTONUP,0,MAKELPARAM(5,7));
    PostMessageA(hwnd,WM_MOUSEWHEEL,MAKEWPARAM(0,WHEEL_DELTA),0);
    SkInput first={{0}},same={{0}},next={{0}},released={{0}};
    wchar_t title[32]={{0}};
    bool ok=GetWindowTextW(hwnd,title,32)>0 && lstrcmpW(title,L"Скади🙂")==0;
    ok=ok && __sku_0(&window,&first);
    ok=ok && !first.keys[87].down && first.keys[87].pressed && first.keys[87].released;
    ok=ok && first.mouse.position.x==5 && first.mouse.position.y==7 && first.mouse.delta.x==2 && first.mouse.delta.y==3 && first.mouse.wheel==1;
    ok=ok && first.mouse.buttons[0].pressed && first.mouse.buttons[0].released;
    PostMessageA(hwnd,WM_KEYDOWN,'A',0);
    ok=ok && __sku_0(&window,&same) && !same.keys[65].pressed;
    ok=ok && sk_window_present(&window,&frame)==0;
    ok=ok && __sku_0(&window,&next) && next.keys[65].down && next.keys[65].pressed && !next.keys[87].pressed;
    PostMessageA(hwnd,WM_KILLFOCUS,0,0);
    ok=ok && sk_window_present(&window,&frame)==0;
    ok=ok && __sku_0(&window,&released) && !released.keys[65].down && released.keys[65].released;
    sk_canvas_destroy(&frame); sk_window_destroy(&window);
    if(!ok || sk_temp_current || sk_mem_current()) return 1;
    puts("ok"); return 0;
}}
"#
    );
    run_c(&c, &["ok"]);
}

#[test]
fn snapshot_queries_inside_record_methods_remain_readonly_through_view_receiver() {
    let source = r#"
struct Controls { Input input
    fn active() returns Bool { new ButtonState key = my.input.key(Key.W)
        new ButtonState mouse = my.input.mouse.button(MouseButton.Left)
        return key.down and mouse.pressed
    }
}
fn inspect(view Controls controls) returns Bool { return controls.active() }
"#;
    let c = generate(source).unwrap();
    let prefix = &c[..c.find("int main(void)").unwrap()];
    let c = format!(
        r#"{prefix}
int main(void) {{
    SkUnicodeRecord_0 controls=sk_unicode_record_0_empty(NULL);
    controls.input.keys[87].down=true;
    controls.input.mouse.buttons[0].pressed=true;
    bool result=false;
    if(!__sku_0(&controls,&result) || !result) return 1;
    puts("ok"); return 0;
}}
"#
    );
    run_c(&c, &["ok"]);
}

#[test]
fn computed_snapshot_query_is_materialized_once_without_borrowing_a_temporary() {
    let source = r#"
fn inspect(view Window window) returns Bool {
    new ButtonState key = window.input.key(Key.W)
    new ButtonState mouse = window.input.mouse.button(MouseButton.Left)
    return key.down and mouse.pressed
}
"#;
    let c = generate(source).unwrap();
    let prefix = &c[..c.find("int main(void)").unwrap()];
    let c = format!(
        r#"{prefix}
int main(void) {{
    SkWindowState state={{0}};
    state.open=true; state.needs_snapshot=true;
    state.pending.keys[87].down=true;
    state.pending.mouse.buttons[0].pressed=true;
    SkWindow window={{&state}};
    bool result=false;
    if(!__sku_0(&window,&result) || !result) return 1;
    puts("ok"); return 0;
}}
"#
    );
    run_c(&c, &["ok"]);
}

#[cfg(windows)]
#[test]
fn independent_worker_windows_have_thread_local_registration_and_input_state() {
    let source = r#"
fn worker() returns Bool {
    Window window = windows.open("Скади🙂",8,8)
    new Input controls = window.input
    new ButtonState key = controls.key(Key.W)
    window.close()
    return not key.down
}
Task(Bool) first = run worker()
Task(Bool) second = run worker()
output(wait first, "|", wait second)
"#;
    let c = generate(source)
        .unwrap()
        .replace("ShowWindow(hwnd, SW_SHOW);", "ShowWindow(hwnd, SW_HIDE);");
    assert!(c.contains("static SK_THREAD_LOCAL bool class_registered"));
    run_c(&c, &["true|true"]);
}

#[test]
fn official_canvas_input_example_compiles_through_unicode_backend() {
    let c = generate(include_str!("../examples/canvas-input/src/main.skd")).unwrap();
    assert!(
        c.contains("sk_window_input(")
            && c.contains("sk_input_key(")
            && c.contains("sk_mouse_button(")
    );
    let Some(cc) = support::compiler() else {
        return;
    };
    let workspace = support::Workspace::new();
    let flags = if cfg!(windows) {
        vec!["-Werror=incompatible-pointer-types", "-luser32", "-lgdi32"]
    } else {
        vec!["-Werror=incompatible-pointer-types"]
    };
    support::build(&cc, &c, &workspace.0, &flags).unwrap();
}

#[test]
fn wrong_query_types_and_computed_property_mutations_are_frontend_errors() {
    for source in [
        "fn inspect(view Input input) { input.key(1) }",
        "fn inspect(view Input input) { input.key(MouseButton.Left) }",
        "fn inspect(view MouseInput mouse) { mouse.button(Key.W) }",
        "Window window = windows.open(\"unused\",8,8)\nwindow.input.mouse.wheel = 1.0",
        "Window window = windows.open(\"unused\",8,8)\nwindow.input.mouse.wheel++",
        "fn inspect(view Input input) {}\nWindow window = windows.open(\"unused\",8,8)\ninspect(view window.input)",
        "new Key key = 87",
        "new Key List keys = [MouseButton.Left]",
    ] {
        let error = generate(source).unwrap_err();
        assert!(error.contains("SC-SEM-"), "{error}\n{source}");
    }
}
