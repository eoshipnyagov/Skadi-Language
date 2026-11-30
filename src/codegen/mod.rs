pub mod c;
mod channel_payloads;
mod lists;
mod names;
mod numeric_support;
mod runtime_channels;
mod runtime_interrupts;
mod runtime_memory;
mod runtime_numbers;
mod runtime_tasks;
mod runtime_time;
mod runtime_vectors;
mod runtime_visual;
mod structs;
mod symbols;
mod temporaries;
mod texts;
mod unicode_aggregate_lists;
mod unicode_lowering;
mod unicode_nominals;
mod unicode_payload_channels;
mod unicode_pod_lists;
mod unicode_records;
mod unicode_tasks;
mod unicode_texts;

// Retained test seam; the CLI enters through the checked Unicode backend below.
#[doc(hidden)]
pub use unicode_lowering::transpile_unicode_carrier_slice;

pub use c::{
    CTarget, CodegenOptions, CodegenOutput, CodegenSourceMapEntry, EmbeddedCodegenOptions,
    IntWidth, RuntimeAllocation, ensure_codegen_supported, ensure_codegen_supported_with_options,
    transpile_program_to_c, transpile_program_to_c_with_map, transpile_program_to_c_with_options,
};

/// Default checked Unicode backend. Target restrictions never fall back to byte Text.
pub fn transpile_unicode_program_to_c_with_options(
    program: &crate::ast_nodes::Program,
    options: CodegenOptions,
) -> Result<CodegenOutput, String> {
    unicode_lowering::transpile_unicode_with_map(program, options)
}

/// Internal entry for the Canvas batch verification and benchmark harness.
#[doc(hidden)]
pub fn transpile_canvas_batch_probe_to_c(
    program: &crate::ast_nodes::Program,
    probe_prelude: &str,
) -> Result<CodegenOutput, String> {
    unicode_lowering::transpile_unicode_with_canvas_probe(
        program,
        CodegenOptions::default(),
        Some(probe_prelude),
    )
}

/// Temporary compiler entry for projects exercising the Canvas batch contract.
#[doc(hidden)]
pub fn transpile_experimental_canvas_batch_to_c(
    program: &crate::ast_nodes::Program,
    options: CodegenOptions,
) -> Result<CodegenOutput, String> {
    if options.target != CTarget::Desktop {
        return Err("experimental Canvas batch requires a desktop target".into());
    }
    unicode_lowering::transpile_unicode_with_canvas_probe(program, options, Some(""))
}
