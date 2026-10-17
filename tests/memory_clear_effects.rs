mod support;

const FACTORY: &str = r#"
fn load(Memory arena) returns Text {
    place in arena {
        new Text value = concat("old", "value")
        return value
    }
}
fn reset(Memory arena) { arena.reset() }
"#;

fn parse(source: &str) -> v01::ast_nodes::Program {
    let tokens = v01::lexer::lex(source).unwrap();
    v01::parser::parse_program(&tokens).unwrap()
}

fn rejects(source: &str) {
    for formatted in [false, true] {
        let source = if formatted {
            v01::formatter::format_source(source).unwrap()
        } else {
            source.to_string()
        };
        let program = parse(&source);
        let legacy = v01::semantic_analysis::semantic_analyze(&program);
        let unicode = v01::codegen::transpile_unicode_carrier_slice(&program, Default::default());
        for error in [legacy.map(|_| String::new()), unicode] {
            let error = error.expect_err(source.as_str());
            assert!(
                error.starts_with("Semantic error")
                    && error.contains("SC-SEM-061")
                    && error.contains("clear"),
                "{error}"
            );
        }
    }
}

fn run(source: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for formatted in [false, true] {
        let source = if formatted {
            v01::formatter::format_source(source).unwrap()
        } else {
            source.to_string()
        };
        let program = parse(&source);
        v01::semantic_analysis::semantic_analyze(&program).unwrap();
        let c =
            v01::codegen::transpile_unicode_carrier_slice(&program, Default::default()).unwrap();
        let c = support::check_heap_allocations_at_exit(&c);
        for opt in ["-O0", "-O2"] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
            support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
        }
    }
}

#[test]
fn block_exit_does_not_discard_clear_invalidation() {
    let mut program = parse(&format!(
        "{FACTORY}\nMemory arena = memory(1b, allow grow)\nnew Text value = load(arena)\nreset(arena)\noutput(value)"
    ));
    let index = program.statements.len() - 2;
    let clear = program.statements[index].clone();
    program.statements[index] = v01::ast_nodes::Statement::BlockStatement {
        loc: clear.location().clone(),
        statements: vec![clear],
    };
    for error in [
        v01::semantic_analysis::semantic_analyze(&program).unwrap_err(),
        v01::codegen::transpile_unicode_carrier_slice(&program, Default::default()).unwrap_err(),
    ] {
        assert!(
            error.contains("SC-SEM-061") && error.contains("value"),
            "{error}"
        );
    }
}

#[test]
fn parent_clear_cannot_invalidate_active_child_storage() {
    rejects(&format!(
        "{FACTORY}\nMemory arena = memory(4kb)\nplace in arena {{\nMemory child = memory.child(1kb)\nplace in child {{ reset(arena) }}\n}}"
    ));
}

#[test]
fn temporary_factory_readers_are_protected_from_late_clear() {
    for expression in [
        "output(load(arena), reset_text(arena))",
        "new Text other = concat(load(arena), reset_text(arena))",
        "new Text List values = [load(arena), reset_text(arena)]",
        "output(load(arena)[reset_index(arena)])",
        "consume(load(arena), arena)",
    ] {
        rejects(&format!(
            "{FACTORY}\nfn reset_text(Memory arena) returns Text {{ reset(arena)\nreturn \"tail\" }}\nfn reset_index(Memory arena) returns Int {{ reset(arena)\nreturn 0 }}\nfn consume(view Text text, Memory arena) {{ reset(arena)\noutput(text) }}\nMemory arena = memory(1b, allow grow)\n{expression}"
        ));
    }
}

#[test]
fn clear_then_fresh_return_is_not_confused_with_a_stale_temporary() {
    run(
        &format!(
            r#"
{FACTORY}
fn reload(Memory arena) returns Text {{ reset(arena)
return load(arena) }}
fn reset_text(Memory arena) returns Text {{ reset(arena)
return "tail" }}
Memory arena = memory(1b, allow grow)
output(reload(arena))
output(len(load(arena)), "|", reset_text(arena))
output(reset_text(arena), "|", load(arena))
"#
        ),
        &["oldvalue", "8|tail", "tail|oldvalue"],
    );
}

#[test]
fn repeating_loops_cannot_read_values_they_clear() {
    for body in [
        "while true { output(value)\nreset(arena) }",
        "loop { output(value)\nreset(arena)\ncontinue }",
        "iterate value as symbol { output(symbol)\nreset(arena) }",
        "while len(value) > 0 { reset(arena) }",
        "loop { output(value)\nreset(arena)\nif true { continue }\nbreak }",
        "loop { output(value)\nreset(arena)\nif true { continue }\nreturn 0 }",
    ] {
        rejects(&format!(
            "{FACTORY}\nMemory arena = memory(1b, allow grow)\nnew Text value = load(arena)\n{body}"
        ));
    }
}

#[test]
fn per_iteration_factories_and_one_shot_clear_are_safe() {
    run(
        &format!(
            r#"
{FACTORY}
Memory arena = memory(1b, allow grow)
new Int count = 0
while count < 3 {{
    new Text value = load(arena)
    output(value)
    reset(arena)
    count = count + 1
}}
new Text last = load(arena)
while true {{
    output(last)
    reset(arena)
    break
}}
"#
        ),
        &["oldvalue", "oldvalue", "oldvalue", "oldvalue"],
    );
}

#[test]
fn continuing_conditional_clear_invalidates_the_joined_state() {
    rejects(&format!(
        "{FACTORY}\nMemory arena = memory(1b, allow grow)\nnew Text value = load(arena)\nif false {{ reset(arena) }}\noutput(value)"
    ));
}

#[test]
fn terminating_recovery_does_not_invalidate_the_success_path() {
    run(
        &format!(
            r#"
{FACTORY}
label ErrorCode {{ Ok = 0
Bad = 1 }}
danger fn success() returns Int {{ return 1 }}
Memory arena = memory(1b, allow grow)
new Text value = load(arena)
success() on error {{ reset(arena)
return 1 }}
output(value)
"#
        ),
        &["oldvalue"],
    );
}

#[test]
fn forwarding_conditionals_and_recursion_propagate_clear_effects() {
    for helper in [
        "fn forward(Memory arena) { tail(arena) }\nfn tail(Memory arena) { reset(arena) }",
        "fn forward(Memory arena) { if true { reset(arena) } }",
        "fn forward(Memory arena) { while true { reset(arena)\nbreak } }",
        "fn forward(Memory arena) { recursive(arena, 2) }\nfn recursive(Memory arena, Int depth) { if depth == 0 { reset(arena) } else { recursive(arena, depth - 1) } }",
    ] {
        rejects(&format!(
            "{FACTORY}\n{helper}\nMemory arena = memory(1b, allow grow)\nnew Text value = load(arena)\nforward(arena)\noutput(value)"
        ));
    }
}

#[test]
fn methods_propagate_clear_effects() {
    rejects(&format!(
        r#"
{FACTORY}
struct Cleaner {{
    Int marker
    fn reset(Memory arena) {{ reset(arena) }}
    fn consume(Memory arena) {{
        new Text value = load(arena)
        my.reset(arena)
        output(value)
    }}
}}
new Cleaner cleaner = {{marker = 0}}
Memory arena = memory(1b, allow grow)
cleaner.consume(arena)
"#
    ));
    rejects(&format!(
        r#"
{FACTORY}
struct Cleaner {{
    Int marker
    fn reset(Memory arena) {{ my.forward(arena) }}
    fn forward(Memory arena) {{ reset(arena) }}
}}
new Cleaner cleaner = {{marker = 0}}
Memory arena = memory(1b, allow grow)
new Text value = load(arena)
cleaner.reset(arena)
output(value)
"#
    ));
}

#[test]
fn nested_expressions_cannot_keep_regional_readers_across_clear() {
    for expression in [
        "output(value, reset_text(arena))",
        "output(reset_text(arena), value)",
        "new Text other = concat(value, reset_text(arena))",
        "new Text List other = [value, reset_text(arena)]",
        "if value == reset_text(arena) { pass }",
        "while value == reset_text(arena) { break }",
    ] {
        rejects(&format!(
            "{FACTORY}\nfn reset_text(Memory arena) returns Text {{ reset(arena)\nreturn \"tail\" }}\nMemory arena = memory(1b, allow grow)\nnew Text value = load(arena)\n{expression}"
        ));
    }
}

#[test]
fn hidden_clear_invalidates_all_regional_payload_kinds() {
    for (factory, declaration, access) in [
        (
            "fn make(Memory arena) returns Text List { place in arena { new Text List values = [concat(\"old\", \"value\")]\nreturn values } }",
            "Text List",
            "value[0]",
        ),
        (
            "fn make(Memory arena) returns Path { place in arena { new Path path = fs.join(\"a\", \"b\")\nreturn path } }",
            "Path",
            "value",
        ),
        (
            "struct Record { Text text }\nfn make(Memory arena) returns Record { place in arena { new Record result = {text = concat(\"old\", \"value\")}\nreturn result } }",
            "Record",
            "value.text",
        ),
    ] {
        rejects(&format!(
            "{FACTORY}\n{factory}\nMemory arena = memory(1b, allow grow)\nnew {declaration} value = make(arena)\nreset(arena)\noutput({access})"
        ));
    }
}

#[test]
fn aliased_memory_arguments_cannot_hide_active_placement() {
    for helper in [
        "fn clean(Memory first, Memory second) { place in second { reset(first) } }",
        "fn clean(Memory first, Memory second) { place in second { first.reset() } second.reset() }",
    ] {
        rejects(&format!(
            "{FACTORY}\n{helper}\nMemory arena = memory(1b, allow grow)\nclean(arena, arena)"
        ));
    }
}

#[test]
fn clearing_outer_placement_from_inner_placement_is_forbidden() {
    rejects(&format!(
        "{FACTORY}\nMemory first = memory(1kb)\nMemory second = memory(1kb)\nplace in first {{ place in second {{ reset(first) }} }}"
    ));
    let error = v01::semantic_analysis::semantic_analyze(&parse(
        "Memory first = memory(1kb)\nMemory second = memory(1kb)\nplace in first { place in second { first.reset() } }"
    )).unwrap_err();
    assert!(
        error.contains("SC-SEM-060") && error.contains("clear"),
        "{error}"
    );
}

#[test]
fn continuing_recovery_preserves_clear_effects() {
    for helper in [
        "fail() on error { reset(arena) }",
        "new Int result = 0\nresult = fail() on error { reset(arena) }",
        "place in arena { new Text scratch = concat(\"x\", \"y\") } on error { reset(arena) }",
    ] {
        rejects(&format!(
            "{FACTORY}\nlabel ErrorCode {{ Ok = 0\nBad = 1 }}\ndanger fn fail() returns Int {{ return error Bad }}\nMemory arena = memory(1b, allow grow)\nnew Text value = load(arena)\n{helper}\noutput(value)"
        ));
    }
}

#[test]
fn recovery_effects_are_included_in_function_summaries() {
    rejects(&format!(
        r#"
{FACTORY}
label ErrorCode {{ Ok = 0
Bad = 1 }}
danger fn fail() returns Int {{ return error Bad }}
fn forward(Memory arena) {{ fail() on error {{ reset(arena) }} }}
Memory arena = memory(1b, allow grow)
new Text value = load(arena)
forward(arena)
output(value)
"#
    ));
}

#[test]
fn heap_snapshots_and_fresh_factory_results_survive_region_reuse() {
    run(
        &format!(
            r#"
{FACTORY}
Memory arena = memory(1b, allow grow)
new Text old = load(arena)
new Text saved = old
reset(arena)
new Text fresh = load(arena)
output(saved, "|", fresh)
reset(arena)
output(saved)
"#
        ),
        &["oldvalue|oldvalue", "oldvalue"],
    );
}

#[test]
fn unused_capabilities_and_local_clears_do_not_infect_the_caller() {
    run(
        &format!(
            r#"
{FACTORY}
fn local_reset(Memory unused) {{
    Memory scratch = memory(1b, allow grow)
    scratch.reset()
}}
Memory arena = memory(1b, allow grow)
new Text value = load(arena)
local_reset(arena)
output(value)
"#
        ),
        &["oldvalue"],
    );
}

#[test]
fn clearing_unrelated_memory_inside_a_placement_is_allowed() {
    run(
        &format!(
            r#"
{FACTORY}
Memory arena = memory(1b, allow grow)
Memory other = memory(1b, allow grow)
place in arena {{
    new Text value = concat("old", "value")
    reset(other)
    output(value)
}}
reset(arena)
"#
        ),
        &["oldvalue"],
    );
}

#[test]
fn effect_argument_mapping_respects_reordering() {
    run(
        &format!(
            r#"
{FACTORY}
fn forward(Memory untouched, Memory cleared) {{ reset(cleared) }}
Memory arena = memory(1b, allow grow)
Memory other = memory(1b, allow grow)
new Text value = load(arena)
forward(arena, other)
output(value)
"#
        ),
        &["oldvalue"],
    );
    rejects(&format!(
        "{FACTORY}\nfn forward(Memory untouched, Memory cleared) {{ reset(cleared) }}\nMemory arena = memory(1b, allow grow)\nMemory other = memory(1b, allow grow)\nnew Text value = load(arena)\nforward(other, arena)\noutput(value)"
    ));
}

#[test]
fn new_allocation_does_not_revive_old_values() {
    rejects(&format!(
        "{FACTORY}\nMemory arena = memory(1b, allow grow)\nnew Text old = load(arena)\nreset(arena)\nnew Text fresh = load(arena)\noutput(old)"
    ));
}

#[test]
fn indexed_writes_and_pushes_cannot_use_cleared_lists() {
    for action in ["values[0] = \"new\"", "values.push(\"new\")"] {
        rejects(&format!(
            "{FACTORY}\nfn make(Memory arena) returns Text List {{ place in arena {{ new Text List values = [\"old\"]\nreturn values }} }}\nMemory arena = memory(1b, allow grow)\nnew Text List values = make(arena)\nreset(arena)\n{action}"
        ));
    }
}

#[test]
fn hidden_clear_is_forbidden_inside_active_placement() {
    rejects(&format!(
        "{FACTORY}\nMemory arena = memory(1b, allow grow)\nplace in arena {{\nnew Text value = concat(\"old\", \"value\")\nreset(arena)\noutput(value)\n}}"
    ));
}

#[test]
fn hidden_clear_invalidates_factory_results() {
    rejects(&format!(
        "{FACTORY}\nMemory arena = memory(1b, allow grow)\nnew Text value = load(arena)\nreset(arena)\noutput(value)"
    ));
}
