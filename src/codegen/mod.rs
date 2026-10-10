pub mod c;
mod channel_payloads;
mod lists;
mod names;
mod structs;
mod symbols;
mod temporaries;
mod texts;
mod unicode_lowering;
mod unicode_records;
mod unicode_texts;

// Development-only source seam; no CLI switch until the complete Text rollout.
#[doc(hidden)]
pub use unicode_lowering::transpile_unicode_carrier_slice;

pub use c::{
    CTarget, CodegenOptions, CodegenOutput, CodegenSourceMapEntry, EmbeddedCodegenOptions,
    IntWidth, RuntimeAllocation, ensure_codegen_supported, ensure_codegen_supported_with_options,
    transpile_program_to_c, transpile_program_to_c_with_map, transpile_program_to_c_with_options,
};
