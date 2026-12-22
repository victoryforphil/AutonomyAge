//! Generate `vs-config` structs from a Protobuf schema at build time.
//!
//! Call [`compile_proto`] from `build.rs`, then include the Rust file it writes
//! to `OUT_DIR`. See the crate README for the supported schema.

mod attributes;
mod compile;

pub use anyhow::Result;
pub use compile::compile_proto;

#[cfg(test)]
mod tests;
