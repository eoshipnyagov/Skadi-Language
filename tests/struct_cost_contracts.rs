#[path = "support/cost_probe.rs"]
mod cost_probe;
#[path = "support/fault_cases.rs"]
mod fault_cases;
mod support;

fn native(source: &str, expected: &[&str], threaded: bool) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for source in [
        source.to_string(),
        v01::formatter::format_source(source).unwrap(),
    ] {
        let c = support::generate(&source);
        let c = if threaded {
            c
        } else {
            support::check_heap_allocations_at_exit(&c)
        };
        for flags in [vec![], vec!["-O2"]] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
            support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
        }
    }
}

#[test]
fn subtree_cost_depends_on_replaced_payload_not_unchanged_parent() {
    for flags in [vec![], vec!["-O2"]] {
        for n in [32, 128, 512] {
            let source = format!(
                "struct Leaf {{ Text value }}\nstruct Parent {{ Text payload\nLeaf leaf }}\nnew Parent item = {{payload = \"{}\", leaf = {{value = \"a\"}}}}\nnew Leaf changed = {{value = \"z\"}}\ncost_reset()\nnew Int i = 0\nwhile i < {n} {{ item.leaf = changed\ni = i + 1 }}\ncost_end()\noutput(len(item.payload))",
                "x".repeat(n)
            );
            let Some(counts) = cost_probe::measure(&source, &n.to_string(), &flags) else {
                return;
            };
            assert_eq!(counts[0], n as i64);
            assert_eq!(counts[3], n as i64);
            assert_eq!(counts[4], n as i64);
            assert_eq!(counts[5], (2 * n) as i64);
        }
    }
}

#[test]
fn fresh_struct_arguments_are_adopted_but_named_values_remain_independent() {
    let body = r#"
struct Item { Text value }
fn make() returns Item { return {value = "hello"} }
fn size(Item item) returns Int { return len(item.value) }
cost_reset()
new Int result = size(make())
cost_end()
output(result)
"#;
    for flags in [vec![], vec!["-O2"]] {
        let Some(counts) = cost_probe::measure(body, "5", &flags) else {
            return;
        };
        assert_eq!(
            counts[0], 1,
            "factory result needs no second parameter snapshot"
        );
        assert_eq!(counts[5], 6);
    }
    native(
        r#"
struct Item { Text value }
fn change(Item item) { item.value = "edited"
    output(item.value) }
new Item original = {value = "original"}
change(original)
output(original.value)
"#,
        &["edited", "original"],
        false,
    );
}

#[test]
fn subtree_partial_copy_failure_preserves_parent_source_and_metadata() {
    fault_cases::run(&fault_cases::Case {
        name: "nested subtree partial OOM",
        source: r#"
label ErrorCode { Ok = 0 Failed = 1 }
struct Leaf { Text first Text second }
struct Parent { Text untouched Leaf leaf }
danger fn replace_value(edit Parent target, view Leaf source) { target.leaf = source
    return }
new Parent target = {untouched = "keep", leaf = {first = "old", second = "stable"}}
new Leaf source = {first = "new", second = "value"}
audit_alloc(1)
replace_value(edit target, view source) on error { output("failed") }
new Leaf saved = target.leaf
output(target.untouched)
output(saved.first)
output(saved.second)
output(source.first)
output(audit_hits())
"#,
        expected: &["failed", "keep", "old", "stable", "new", "1"],
        defect: None,
    });
}

#[test]
fn region_replacement_spends_budget_only_on_the_subtree() {
    let source = format!(
        r#"
struct Leaf {{ Text value }}
struct Parent {{ Text payload Leaf leaf }}
new Leaf changed = {{value = "z"}}
Memory arena = memory(2kb)
place in arena {{
    new Parent item = {{payload = "{}", leaf = {{value = "a"}}}}
    new Int i = 0
    while i < 16 {{ item.leaf = changed
        i = i + 1 }}
    new Leaf saved = item.leaf
    output(saved.value)
    output(len(item.payload))
}} on error {{ return 1 }}
"#,
        "x".repeat(512)
    );
    native(&source, &["z", "512"], false);
}

#[test]
fn worker_adoption_preserves_capture_isolation_and_return_transfer() {
    native(
        r#"
struct Item { Text name }
fn worker(Item item) returns Item {
    item.name = concat(item.name, "!")
    return item
}
new Item original = {name = "before"}
Task(Item) job = run worker(original)
original.name = "after"
new Item result = wait job
output(original.name)
output(result.name)
Task(Item) ignored = run worker(original)
wait ignored
"#,
        &["after", "before!"],
        true,
    );
}

#[test]
fn worker_has_no_second_capture_allocation_or_payload_copy() {
    let Some(cc) = support::compiler() else {
        return;
    };
    for flags in [vec![], vec!["-O2"]] {
        for n in [32, 128, 512] {
            for argument in ["item", "make()"] {
                let payload = "x".repeat(n);
                let source = format!(
                    "{}new Int List dependency = []\nstruct Item {{ Text payload }}\nstruct Probe {{ i64 allocations\ni64 copied }}\nfn make() returns Item {{ return {{payload = \"{payload}\"}} }}\nfn worker(Item item) returns Probe {{ if len(item.payload) != {n} {{ return {{allocations = -1, copied = -1}} }}\ncost_end()\nreturn {{allocations = cost_read(0), copied = cost_read(5)}} }}\nnew Item item = {{payload = \"{payload}\"}}\ncost_reset()\nTask(Probe) job = run worker({argument})\nnew Probe result = wait job\ncost_end()\noutput(result.allocations)\noutput(result.copied)\noutput(cost_read(0))\noutput(cost_read(5))",
                    cost_probe::DECLARATIONS
                );
                let c = cost_probe::instrument(&support::generate(&source)).replace(
                    "static int64_t cost_values[",
                    "static _Thread_local int64_t cost_values[",
                );
                let workspace = support::Workspace::new();
                let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
                // The parent allocates only the task context and its Text payload.
                support::assert_lines(
                    &support::execute(&exe, &workspace.0, &[], ""),
                    &["0", "0", "2", &(n + 1).to_string()],
                );
            }
        }
    }
}
#[test]
fn scoped_reader_and_unrelated_parent_storage_survive_subtree_commit() {
    let source = "struct Leaf { Text first }\nstruct Parent { Text untouched Leaf leaf }\nexternal fn inspect() returns Bool\nnew Parent dependency = {untouched = \"\", leaf = {first = \"\"}}\noutput(inspect())";
    let mut c = support::generate(source);
    c.push_str(r#"
bool inspect(void) {
    Parent value = sk_struct_Parent_copy((Parent){.untouched = "keep", .leaf = {.first = "old"}}, NULL);
    const char *unchanged = value.untouched;
    SkTempFrame frame;
    SkTempEntry entries[1];
    sk_temp_begin(&frame, entries, 1);
    const char *reading = sk_temp_read_text(value.leaf.first);
    bool ok = sk_struct_Parent_set_leaf(&value, (Leaf){.first = "new"}, false) == 0;
    ok = ok && strcmp(reading, "old") == 0 && strcmp(value.leaf.first, "new") == 0
        && unchanged == value.untouched && value.__sk_owners[0].allocation == unchanged;
    sk_temp_end(&frame);
    sk_struct_Parent_drop(&value);
    return ok;
}
"#);
    let c = support::check_heap_allocations_at_exit(&c);
    let Some(cc) = support::compiler() else {
        return;
    };
    for flags in [vec![], vec!["-O2"]] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["true"]);
    }
}

#[test]
fn deep_sibling_owners_and_fresh_subtrees_remain_independent() {
    native(
        r#"
struct Inner { Text title Path file }
struct Leaf { Text summary Inner inner Int count }
struct Parent { Text keep Leaf left Leaf right }
fn make() returns Leaf { return {summary = "fresh", inner = {title = "new", file = "path"}, count = 7} }
new Parent item = {keep = "keep", left = {summary = "left", inner = {title = "old", file = "old"}, count = 1}, right = {summary = "right", inner = {title = "right", file = "right"}, count = 2}}
item.left = make()
item.right = item.left
new Leaf saved = item.right
new Leaf edited = item.left
edited.inner = {title = "edited", file = "changed"}
new Inner original = saved.inner
new Inner changed = edited.inner
output(item.keep)
output(saved.summary)
output(original.title)
output(original.file)
output(changed.title)
output(saved.count)
"#,
        &["keep", "fresh", "new", "path", "edited", "7"],
        false,
    );
}
