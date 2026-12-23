//! Load typed configuration from CLI flags and environment variables, with
//! optional Lua 5.4, YAML, or JSON files.
//!
//! The default `config` feature adds CLI flags and environment variables.
//! The `lua`, `yaml`, and `json` features each add a parser, and [`from_file`]
//! selects the format by file suffix. [`from_files`] merges files in caller order.
//! `discovery` enables automatic `.vs` file lookup.
//!
//! Each Lua script runs in a fresh interpreter and must return exactly one table.
//! This is not a sandbox: load trusted scripts only, because they can perform I/O
//! or run indefinitely.
#![cfg_attr(feature = "lua", doc = "```")]
#![cfg_attr(not(feature = "lua"), doc = "```ignore")]
//! use serde::Deserialize;
//!
//! #[derive(Deserialize)]
//! struct ServerConfig {
//!     port: u16,
//! }
//!
//! let server: ServerConfig = gdac::from_str("local base = 8000; return { port = base + 80 }")?;
//! assert_eq!(server.port, 8080);
//! # Ok::<(), gdac::Error>(())
//! ```

extern crate self as gdac;

#[cfg(feature = "config")]
mod config;
pub mod error;
mod format;
mod load;
#[cfg(feature = "lua")]
mod lua;
#[cfg(any(
    feature = "config",
    feature = "lua",
    feature = "yaml",
    feature = "json"
))]
mod merge;
pub mod prelude;
#[cfg(any(
    feature = "config",
    feature = "lua",
    feature = "yaml",
    feature = "json"
))]
mod text;

#[cfg(feature = "config")]
pub use clap;
#[cfg(feature = "config")]
pub use config::{cli_command, parse, parse_with_file, Config, ConfigBuilder, ConfigError};
pub use error::{Error, Result};
#[cfg(feature = "config")]
pub use gdac_derive::config;
pub use load::{from_file, from_files};
#[cfg(feature = "lua")]
pub use lua::{from_file_with, from_str, from_str_with};
#[cfg(feature = "lua")]
pub use mlua;
pub use serde;
