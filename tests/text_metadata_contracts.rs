#[path = "support/cost_probe.rs"]
mod cost_probe;
mod support;

fn native(source: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for source in [
        source.to_string(),
        v01::formatter::format_source(source).unwrap(),
    ] {
        let c = support::check_heap_allocations_at_exit(&support::generate(&source));
        for flags in [vec![], vec!["-O2"]] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
            support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
        }
    }
}

#[test]
fn known_parameters_and_list_queries_scan_no_payload_bytes() {
    for flags in [vec![], vec!["-O2"]] {
        for n in [32, 128, 512] {
            let source = format!(
                r#"
fn query(Text text) returns Int {{ return len(text) }}
fn inspect(view Text text) returns Int {{ return len(text) }}
new Text text = "{}"
new Text List words = [text]
cost_reset()
new Int sum = 0
new Int i = 0
while i < {n} {{
    sum = sum + query(text) + inspect(view text) + len(words[0])
    if words[0][i] == 'x' {{ sum = sum + 1 }}
    i = i + 1
}}
cost_end()
output(sum)
"#,
                "x".repeat(n)
            );
            let Some(counts) = cost_probe::measure(&source, &(3 * n * n + n).to_string(), &flags)
            else {
                return;
            };
            assert_eq!((counts[0], counts[3], counts[4], counts[5]), (0, 0, 0, 0));
        }
    }
}

#[test]
fn text_iteration_uses_slot_metadata_instead_of_entry_strlen() {
    for flags in [vec![], vec!["-O2"]] {
        for n in [32, 128, 512] {
            let source = format!(
                "new Text text = \"{}\"\nnew Text List words = []\nnew Int i = 0\nwhile i < {n} {{ words.push(text)\ni = i + 1 }}\ncost_reset()\nnew Int sum = 0\niterate words as word {{ sum = sum + len(word) }}\ncost_end()\noutput(sum)",
                "x".repeat(n)
            );
            let Some(counts) = cost_probe::measure(&source, &(n * n).to_string(), &flags) else {
                return;
            };
            assert_eq!((counts[0], counts[3], counts[4], counts[5]), (0, 0, 0, 0));
        }
    }
}

#[test]
fn sized_index_slice_and_parameters_survive_mutating_sibling_calls() {
    native(
        r#"
fn replace_value(edit Text List words) returns Int { words = ["x"]
    return 0 }
fn inspect(Text text, Int ignored) returns Bool {
    return (len(text) == 6 and text[5] == 'f') or (len(text) == 1 and text[0] == 'x')
}
new Text List words = ["abcdef"]
output(inspect(words[0], replace_value(edit words)))
words = ["abcdef"]
output(words[0][replace_value(edit words)] == 'a' or words[0][0] == 'x')
words = ["abcdef"]
new Text piece = slice(words[0], replace_value(edit words), 1)
output(piece == "a" or piece == "x")
"#,
        &["true", "true", "true"],
    );
}

#[test]
fn missing_elements_have_safe_direct_queries() {
    native(
        r#"
new Text List words = ["cat"]
output(len(words[99]))
output(len(words[-1]))
output(contains(words[99], "x"))
output(find(words[99], "x"))
output(words[99][0] == '\0')
"#,
        &["0", "0", "false", "-1", "true"],
    );
}

#[test]
fn views_follow_owner_metadata_and_returns_remain_independent() {
    native(
        r#"
fn shorten(edit Text text) { text = "x" }
fn inspect(view Text watching, edit Text other) returns Int { shorten(edit other)
    return len(watching) }
fn snapshot(view Text text) returns Text { return text }
new Text first = "abcdef"
new Text second = "other"
output(inspect(view first, edit second))
new Text saved = snapshot(view first)
first = "changed"
output(saved)
output(second)
"#,
        &["6", "abcdef", "x"],
    );
}

#[test]
fn byte_lengths_and_binary_file_nul_do_not_use_allocation_capacity() {
    native(
        r#"
fn query(Text text) returns Int { return len(text) }
output(query("é"))
output(query("a\0tail"))
new Text List words = ["é", "a\0tail"]
output(len(words[0]))
output(len(words[1]))
"#,
        &["2", "1", "2", "1"],
    );
    let Some(cc) = support::compiler() else {
        return;
    };
    let c = support::generate(
        "fn query(Text text) returns Int { return len(text) }\nnew Text text = read(\"data.bin\")\noutput(query(text))\noutput(query(read(\"data.bin\")))",
    );
    for flags in [vec![], vec!["-O2"]] {
        let workspace = support::Workspace::new();
        std::fs::write(workspace.0.join("data.bin"), b"a\0tail").unwrap();
        let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["1", "1"]);
    }
}

#[test]
fn region_and_path_slots_keep_lengths_after_reuse_and_replacement() {
    native(
        r#"
Memory arena = memory(4kb)
place in arena {
    new Path List paths = ["abcdef", "x"]
    paths[1] = paths[0]
    output(len(paths[1]))
    paths[0] = "z"
    output(len(paths[0]))
    output(len(paths[1]))
    new Text part = slice(paths[1], 1, 4)
    output(part)
} on error { return 1 }
arena.reset()
"#,
        &["6", "1", "6", "bcd"],
    );
}

#[test]
fn concat_join_and_small_slices_do_not_scan_known_operands_or_exact_results() {
    for flags in [vec![], vec!["-O2"]] {
        for n in [32, 128, 512] {
            let source = format!(
                "new Text text = \"{}\"\nnew Text mark = \"!\"\nnew Text List words = [text]\ncost_reset()\nnew Int total = 0\nnew Int i = 0\nwhile i < {n} {{ new Text a = concat(text, mark)\nnew Path b = fs.join(text, mark)\nnew Text c = slice(words[0], 0, 1)\ntotal = total + len(a) + len(b) + len(c)\ni = i + 1 }}\ncost_end()\noutput(total)",
                "x".repeat(n)
            );
            let Some(counts) = cost_probe::measure(&source, &(n * (2 * n + 4)).to_string(), &flags)
            else {
                return;
            };
            assert_eq!(counts[0], (3 * n) as i64);
            assert_eq!((counts[3], counts[4]), (0, 0));
            assert_eq!(
                counts[5],
                (n * (2 * n + 3)) as i64,
                "only necessary output bytes are copied"
            );
        }
    }
}
