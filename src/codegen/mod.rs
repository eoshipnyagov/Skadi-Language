pub mod c;
mod channel_payloads;
mod lists;
mod names;
mod structs;
mod symbols;
mod temporaries;
mod texts;
mod unicode_texts;

pub use c::{
    CTarget, CodegenOptions, CodegenOutput, CodegenSourceMapEntry, EmbeddedCodegenOptions,
    IntWidth, RuntimeAllocation, ensure_codegen_supported, ensure_codegen_supported_with_options,
    transpile_program_to_c, transpile_program_to_c_with_map, transpile_program_to_c_with_options,
};
