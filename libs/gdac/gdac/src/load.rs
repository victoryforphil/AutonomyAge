use std::{fs, path::Path};

use serde::de::{value, DeserializeOwned};

use crate::{format::Format, Error, Result};

/// Read a UTF-8 file and deserialize it using the format named by its suffix:
/// `.lua`, `.yaml`, `.yml`, or `.json`, each with its Cargo feature enabled.
///
/// With the `lua` feature, a file without a suffix is executed as trusted Lua
/// source. Use `from_file_with` to explicitly load Lua with a custom
/// suffix. Relative paths used by Lua resolve from the process working directory.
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
        Ok(Format::Lua) => crate::from_file_with(path, |_| Ok(())),
        #[cfg(feature = "yaml")]
        Ok(Format::Yaml) => crate::text::yaml(path, crate::text::Typed::default()),
        #[cfg(feature = "json")]
        Ok(Format::Json) => crate::text::json(path, crate::text::Typed::default()),
        Err(error) => Err(error),
    }
}

/// Read explicit paths in order, then deserialize the merged configuration.
/// Matching maps merge recursively. All other values, including lists and
/// explicit nulls, replace earlier values. No paths means an empty map.
/// A single path uses [`from_file`] directly.
///
/// Each path is required. No directory search, globbing, or home expansion
/// occurs. For example, pass `[global_path, project_path]` for project overrides.
/// Only load trusted Lua files. In a merge, an empty Lua table is a map unless
/// it overrides a sequence, in which case it clears that sequence.
///
/// # Errors
/// Returns the first file error as in [`from_file`], or [`Error::Deserialize`]
/// if the merged values do not match `T`. Multiple files use buffered Serde
/// values, so integer precision is limited to 64-bit integers.
pub fn from_files<T: DeserializeOwned>(
    paths: impl IntoIterator<Item = impl AsRef<Path>>,
) -> Result<T> {
    let paths: Vec<_> = paths.into_iter().collect();
    match paths.as_slice() {
        [] => {
            let empty = std::iter::empty::<(String, String)>();
            serde_path_to_error::deserialize(value::MapDeserializer::new(empty)).map_err(|source| {
                Error::Deserialize {
                    input: "<no files>".into(),
                    source,
                }
            })
        }
        #[cfg(any(feature = "lua", feature = "yaml", feature = "json"))]
        [_, _, ..] => crate::merge::read(
            &paths,
            None,
            crate::text::Typed::default(),
            #[cfg(feature = "lua")]
            |_| Ok(()),
        ),
        [path, ..] => from_file(path),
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
