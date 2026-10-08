#[path = "support/cost_probe.rs"]
mod cost_probe;
mod support;

fn unrelated() -> String {
    format!(
        "struct Unrelated {{ {} }}\n",
        (0..64)
            .map(|i| format!("Text f{i}"))
            .collect::<Vec<_>>()
            .join("\n")
    )
}

#[test]
fn scalar_calls_and_queries_create_no_frames_even_with_large_unrelated_structs() {
    for flags in [vec![], vec!["-O2"]] {
        let source = format!(
            "{}\nfn add(Int value) returns Int {{ return value + 1 }}\nnew Int List values = [1, 2]\nnew Text text = \"abc\"\ncost_reset()\nnew Int sum = 0\nnew Int i = 0\nwhile i < 512 {{ sum = sum + len(values) + len(text) + abs(i) + add(i)\ni = i + 1 }}\ncost_end()\noutput(sum)",
            unrelated()
        );
        let Some(stats) = cost_probe::measure(&source, &(512 * 6 + 512 * 511).to_string(), &flags)
        else {
            return;
        };
        assert_eq!((stats[7], stats[9]), (0, 0));
        assert_eq!((stats[0], stats[2], stats[5]), (0, 0, 0));
    }
}

#[test]
fn text_read_guard_reserves_one_entry_not_all_fields_in_the_program() {
    let source = format!(
        "{}\nfn inspect(Text before, edit Text current) {{ current = \"other\"\noutput(before) }}\nnew Text text = concat(\"ca\", \"t\")\ninspect(text, edit text)",
        unrelated()
    );
    let c = support::generate(&source);
    assert!(c.contains("_entries[1];"));
    assert!(!c.contains("_entries[256]"));
    let Some(cc) = support::compiler() else {
        return;
    };
    for flags in [vec![], vec!["-O2"]] {
        let workspace = support::Workspace::new();
        let exe = support::build(
            &cc,
            &support::check_heap_allocations_at_exit(&c),
            &workspace.0,
            &flags,
        )
        .unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["cat"]);
    }
}

#[test]
fn nested_owned_results_and_readers_get_a_bounded_exact_budget() {
    let source = format!(
        "{}\nnew Text result = concat(concat(\"a\", \"b\"), \"c\")\noutput(result)",
        unrelated()
    );
    let c = support::generate(&source);
    assert!(
        c.contains("_entries[4];"),
        "two owned results plus two protected operands"
    );
    let Some(cc) = support::compiler() else {
        return;
    };
    for flags in [vec![], vec!["-O2"]] {
        let workspace = support::Workspace::new();
        let exe = support::build(
            &cc,
            &support::check_heap_allocations_at_exit(&c),
            &workspace.0,
            &flags,
        )
        .unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["abc"]);
    }
}

#[test]
fn owning_struct_budget_uses_the_actual_result_fields() {
    let source = format!(
        "{}\nstruct Small {{ Text a Text b }}\nfn make(Text value) returns Small {{ return {{a = value, b = \"b\"}} }}\nnew Small small = make(\"a\")\noutput(small.a)\noutput(small.b)",
        unrelated()
    );
    let c = support::generate(&source);
    assert!(
        c.contains("_entries[3];"),
        "two owned fields plus one argument reader"
    );
    let Some(cc) = support::compiler() else {
        return;
    };
    for flags in [vec![], vec!["-O2"]] {
        let workspace = support::Workspace::new();
        let exe = support::build(
            &cc,
            &support::check_heap_allocations_at_exit(&c),
            &workspace.0,
            &flags,
        )
        .unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["a", "b"]);
    }
}

#[test]
fn many_struct_literal_and_array_readers_have_enough_entries() {
    let source = format!(
        "{}\nstruct Pair {{ Text a Text b }}\nfn change(edit Text text) returns Text {{ text = \"other\"\nreturn \"!\" }}\nfn make(edit Text text) returns Pair {{ new Pair value = {{a = text, b = change(edit text)}}\nreturn value }}\nfn inspect(Pair List pairs) returns Int {{ return len(pairs) }}\nnew Text text = concat(\"ca\", \"t\")\nnew Pair first = {{a = text, b = change(edit text)}}\nnew Pair List pairs = []\npairs = [first, make(edit text)]\noutput(inspect([first, make(edit text)]))\noutput(len(pairs))",
        unrelated()
    );
    let Some(cc) = support::compiler() else {
        return;
    };
    for formatted in [false, true] {
        let source = if formatted {
            v01::formatter::format_source(&source).unwrap()
        } else {
            source.clone()
        };
        let c = support::check_heap_allocations_at_exit(&support::generate(&source));
        for flags in [vec![], vec!["-O2"]] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
            support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["2", "2"]);
        }
    }
}

#[test]
fn capacity_does_not_count_helpers_spelled_inside_text_literals() {
    let c = support::generate(
        "new Text text = \"sk_temp_text(sk_temp_read_text(value))\"\noutput(text)\n",
    );
    assert!(!c.contains("SkTempEntry __sk_temporary_"));
}
