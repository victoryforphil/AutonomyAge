//! Load owned Serde values from trusted Lua 5.4 scripts.
//! Each script runs in a fresh interpreter and must return exactly one table.
//! This is not a sandbox: scripts can perform I/O or run indefinitely.
//!
//! ```
//! use serde::Deserialize;
//!
//! #[derive(Deserialize)]
//! struct Server {
//!     port: u16,
//! }
//!
//! let server: Server = gdac::from_str("local base = 8000; return { port = base + 80 }")?;
//! assert_eq!(server.port, 8080);
//! # Ok::<(), gdac::Error>(())
//! ```

extern crate self as gdac;

#[cfg(feature = "config")]
mod config;
mod de;
mod document;
pub mod error;
mod load;
pub mod prelude;

#[cfg(feature = "config")]
pub use config::{default_config_path, parse, parse_with_file, Config, ConfigBuilder, ConfigError};
#[cfg(feature = "config")]
#[doc(hidden)]
pub use config::{Field, ValueKind};
pub use document::LuaDocument;
pub use error::{Error, Result};
#[cfg(feature = "config")]
pub use gdac_derive::{config, Config};
pub use load::{from_file, from_file_with, from_str, from_str_with};
pub use mlua;
pub use serde;
