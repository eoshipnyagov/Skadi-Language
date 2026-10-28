pub mod common_types;
pub mod lexer;

pub mod analysis;
pub mod ast_nodes;
pub mod builtins;
pub mod codegen;
pub mod diagnostics;
mod error_reasons;
pub mod formatter;
pub mod parser;
mod receiver_effects;
pub mod semantic_analysis;
// Staged foundation; current Text lowering remains byte-oriented.
#[allow(dead_code)]
mod unicode;
