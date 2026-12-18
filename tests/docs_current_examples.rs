use v01::{lexer::lex, parser::parse_program};

fn blocks(text: &str) -> impl Iterator<Item = &str> {
    text.split("```skadi")
        .skip(1)
        .map(|part| part.split("```").next().unwrap().trim())
}

#[test]
fn io_function_list_and_memory_reference_examples_use_current_backend() {
    for (file, prefixes) in [
        (
            "docs/SKADI_ERROR_HANDLING_RU.md",
            &["new Text content = \"previous\"", "label ErrorCode"][..],
        ),
        (
            "docs-en/SKADI_ERROR_HANDLING_EN.md",
            &["new Text content = \"previous\"", "label ErrorCode"][..],
        ),
        ("docs/SKADI_CONTROL_FLOW_RU.md", &["iterate range(5)"][..]),
        (
            "docs-en/SKADI_CONTROL_FLOW_EN.md",
            &["iterate range(5)"][..],
        ),
        (
            "docs/SKADI_LANGUAGE_EXAMPLES_RU.md",
            &["new Path root", "Memory scratch_memory"][..],
        ),
        (
            "docs/SKADI_IO_FILES_RU.md",
            &[
                "new Text List cli_args",
                "new Path path",
                "fn copy_preview",
                "new Path root",
            ][..],
        ),
        (
            "docs-en/SKADI_IO_FILES_EN.md",
            &[
                "new Text List cli_args",
                "new Path List names",
                "fn inspect",
            ][..],
        ),
        (
            "docs/SKADI_FUNCTIONS_ERRORS_RU.md",
            &["fn main() returns Int", "fn add", "label ErrorCode"][..],
        ),
        (
            "docs-en/SKADI_FUNCTIONS_ERRORS_EN.md",
            &["fn main() returns Int"][..],
        ),
        (
            "docs/SKADI_CONCURRENCY_GUIDE_RU.md",
            &["fn save_report"][..],
        ),
        (
            "docs-en/SKADI_CONCURRENCY_GUIDE_EN.md",
            &["fn save_report"][..],
        ),
        (
            "docs/SKADI_LISTS_RU.md",
            &[
                "new Text List words",
                "new Int List values",
                "new Int List original",
                "new Int List List matrix",
            ][..],
        ),
        (
            "docs-en/SKADI_LISTS_EN.md",
            &[
                "new Text List words",
                "new Int List values",
                "new Int List original",
                "new Int List List matrix",
            ][..],
        ),
        (
            "docs/SKADI_MEMORY_ADVANCED_RU.md",
            &["Memory cache_memory"][..],
        ),
        (
            "docs/SKADI_MATH_RU.md",
            &["new Vec2 velocity = {x = 120.0", "new Vec2 point ="][..],
        ),
        (
            "docs/SKADI_ANGLE_RU.md",
            &["new Angle turn = angle_delta"][..],
        ),
        ("docs/SKADI_VECTORS_RU.md", &["new Vec2 start ="][..]),
        (
            "docs/SKADI_TIME_DURATION_RU.md",
            &["new Float seconds = 0.25"][..],
        ),
        (
            "docs-en/SKADI_MATH_EN.md",
            &["new Vec2 velocity = {x = 120.0", "new Vec2 point ="][..],
        ),
        (
            "docs-en/SKADI_MEMORY_ADVANCED_EN.md",
            &["Memory cache_memory"][..],
        ),
    ] {
        let text =
            std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(file))
                .unwrap();
        for prefix in prefixes {
            let source = blocks(&text)
                .find(|source| source.starts_with(prefix))
                .expect("curated documentation block must remain present");
            let program = parse_program(&lex(source).unwrap()).unwrap();
            v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
                .unwrap_or_else(|error| panic!("{file}: {prefix}: {error}"));
        }
    }
}
