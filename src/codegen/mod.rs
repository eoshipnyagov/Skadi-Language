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

/// Default CLI backend during the Unicode rollout. Unsupported forms never fall back.
pub fn transpile_unicode_program_to_c_with_options(
    program: &crate::ast_nodes::Program,
    options: CodegenOptions,
) -> Result<CodegenOutput, String> {
    Ok(CodegenOutput {
        c_code: unicode_lowering::transpile_unicode_carrier_slice(program, options)?,
        source_map: Vec::new(),
    })
}
