use std::path::Path;

use crate::{Error, Result};

/// A configuration syntax compiled into this build.
#[derive(Clone, Copy)]
pub(crate) enum Format {
    #[cfg(feature = "lua")]
    Lua,
    #[cfg(feature = "yaml")]
    Yaml,
    #[cfg(feature = "json")]
    Json,
}

impl Format {
    /// Enabled file suffixes, in the order used for default file discovery.
    pub(crate) const EXTENSIONS: &'static [&'static str] = &[
        #[cfg(feature = "lua")]
        "lua",
        #[cfg(feature = "yaml")]
        "yaml",
        #[cfg(feature = "yaml")]
        "yml",
        #[cfg(feature = "json")]
        "json",
    ];

    /// Select a format by suffix, ignoring ASCII case. A path without a suffix
    /// is Lua when enabled, which keeps inputs such as `/dev/stdin` working.
    pub(crate) fn from_path(path: &Path) -> Result<Self> {
        let extension = path
            .extension()
            .map(|extension| extension.to_string_lossy().to_ascii_lowercase());
        match extension.as_deref() {
            #[cfg(feature = "lua")]
            None | Some("lua") => Ok(Self::Lua),
            #[cfg(feature = "yaml")]
            Some("yaml" | "yml") => Ok(Self::Yaml),
            #[cfg(feature = "json")]
            Some("json") => Ok(Self::Json),
            other => Err(unavailable(path, other)),
        }
    }

    /// Describe the enabled suffixes for help and errors.
    pub(crate) fn supported() -> String {
        if Self::EXTENSIONS.is_empty() {
            return "none; enable GDAC's `lua`, `yaml`, or `json` feature".to_owned();
        }
        format!(".{}", Self::EXTENSIONS.join(", ."))
    }
}

fn unavailable(path: &Path, extension: Option<&str>) -> Error {
    let path = path.to_owned();
    let feature = match extension {
        Some("lua") => "lua",
        Some("yaml" | "yml") => "yaml",
        Some("json") => "json",
        _ => {
            return Error::UnsupportedFormat {
                path,
                supported: Format::supported(),
            }
        }
    };
    Error::DisabledFormat { path, feature }
}
