//! Failures at the file, format, interpreter setup, script, and schema boundaries.

use std::{io, path::PathBuf};

use thiserror::Error;

/// Result of loading a configuration.
pub type Result<T> = std::result::Result<T, Error>;

/// A configuration failure with its input name and underlying cause.
/// The Lua variants exist only with the `lua` feature.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum Error {
    /// The file could not be read as UTF-8.
    #[error("cannot read {}: {source}", path.display())]
    Read { path: PathBuf, source: io::Error },

    /// The file suffix names a format whose Cargo feature is off.
    #[error("cannot load {}: enable GDAC's `{feature}` feature", path.display())]
    DisabledFormat {
        path: PathBuf,
        feature: &'static str,
    },

    /// The file suffix does not name a known format.
    #[error("cannot load {}: unsupported file suffix (supported: {supported})", path.display())]
    UnsupportedFormat { path: PathBuf, supported: String },

    /// The caller failed to configure the interpreter.
    #[cfg(feature = "lua")]
    #[error("{input}: Lua setup failed: {source}")]
    Setup { input: String, source: mlua::Error },

    /// Lua failed to compile or execute the script.
    #[cfg(feature = "lua")]
    #[error("{input}: {source}")]
    Lua { input: String, source: mlua::Error },

    /// The script did not return exactly one table.
    #[cfg(feature = "lua")]
    #[error("{input}: expected exactly one returned Lua table, got {actual}")]
    Return { input: String, actual: String },

    /// Rust defaults could not be represented as a configuration document.
    #[cfg(feature = "config")]
    #[error("cannot serialize Rust defaults: {0}")]
    Defaults(#[source] Box<dyn std::error::Error + Send + Sync>),

    /// Invalid YAML or JSON syntax, invalid configuration data, or a mismatch
    /// with the requested type. The source has the field path when it is known.
    #[error("{input}: {source}")]
    Deserialize {
        input: String,
        source: serde_path_to_error::Error<serde::de::value::Error>,
    },
}
