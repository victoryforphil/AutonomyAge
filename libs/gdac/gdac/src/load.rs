use std::{fs, path::Path};

use serde::de::DeserializeOwned;

use crate::{format::Format, Error, Result};

/// Read a UTF-8 file and deserialize it using the format named by its suffix:
/// `.lua`, `.yaml`, `.yml`, or `.json`, each with its Cargo feature enabled.
///
/// With the `lua` feature, a file with any other suffix, or none, is executed as
/// trusted Lua source. Relative paths used by Lua resolve from the process
/// working directory.
///
/// # Errors
/// Returns [`Error::DisabledFormat`] or [`Error::UnsupportedFormat`] before
/// reading a file this build cannot load, [`Error::Read`] on file errors, or
/// [`Error::Deserialize`] for invalid data or schema mismatches. Lua files can
/// also fail while the script runs or returns.
pub fn from_file<T: DeserializeOwned>(path: impl AsRef<Path>) -> Result<T> {
    let path = path.as_ref();
    match Format::from_path(path) {
        #[cfg(feature = "lua")]
        Ok(Format::Lua) | Err(Error::UnsupportedFormat { .. }) => {
            crate::from_file_with(path, |_| Ok(()))
        }
        #[cfg(feature = "yaml")]
        Ok(Format::Yaml) => crate::text::yaml(path, crate::text::Typed::default()),
        #[cfg(feature = "json")]
        Ok(Format::Json) => crate::text::json(path, crate::text::Typed::default()),
        Err(error) => Err(error),
    }
}

#[cfg_attr(
    not(any(feature = "lua", feature = "yaml", feature = "json")),
    allow(dead_code)
)]
pub(crate) fn read_text(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|source| Error::Read {
        path: path.to_owned(),
        source,
    })
}
