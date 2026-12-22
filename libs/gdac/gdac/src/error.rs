//! Failures at the file, interpreter setup, script, and schema boundaries.

use std::{io, path::PathBuf};

use thiserror::Error;

/// Result of loading a configuration.
pub type Result<T> = std::result::Result<T, Error>;

/// A configuration failure with its input name and underlying cause.
#[derive(Debug, Error)]
pub enum Error {
    /// The file could not be read as UTF-8.
    #[error("cannot read {}: {source}", path.display())]
    Read { path: PathBuf, source: io::Error },

    /// The caller failed to configure the interpreter.
    #[error("{input}: Lua setup failed: {source}")]
    Setup { input: String, source: mlua::Error },

    /// Lua failed to compile or execute the script.
    #[error("{input}: {source}")]
    Lua { input: String, source: mlua::Error },

    /// The script did not return exactly one table.
    #[error("{input}: expected exactly one returned Lua table, got {actual}")]
    Return { input: String, actual: String },

    /// Invalid configuration data or a mismatch with the requested type.
    #[error("{input}: {source}")]
    Deserialize {
        input: String,
        source: serde_path_to_error::Error<serde::de::value::Error>,
    },
}
