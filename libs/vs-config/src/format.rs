use std::ffi::OsStr;
use std::path::Path;
#[cfg(any(feature = "json", feature = "lua", feature = "yaml"))]
use std::{fs, rc::Rc};

use crate::error::{Error, Result};
use crate::node::Node;
#[cfg(any(feature = "json", feature = "lua", feature = "yaml"))]
use crate::{error::Origin, node::Value};

/// Suffixes of the enabled formats, in discovery order.
pub(crate) const SUFFIXES: &[&str] = &[
    #[cfg(feature = "lua")]
    "lua",
    #[cfg(feature = "yaml")]
    "yaml",
    #[cfg(feature = "yaml")]
    "yml",
    #[cfg(feature = "json")]
    "json",
];

#[cfg(feature = "lua")]
pub(crate) type LuaSetup<'a> = dyn Fn(&mlua::Lua) -> mlua::Result<()> + 'a;

/// Read one file as a document. The suffix selects the parser.
pub(crate) fn read(
    path: &Path,
    #[cfg(feature = "lua")] setup: Option<&LuaSetup<'_>>,
) -> Result<Node> {
    match path.extension().and_then(OsStr::to_str) {
        #[cfg(feature = "lua")]
        Some("lua") => load(path, |text| parse_lua(path, text, setup)),
        #[cfg(feature = "yaml")]
        Some("yaml" | "yml") => load(path, |text| {
            let blank = text
                .trim_start_matches('\u{feff}')
                .split(['\n', '\r'])
                .all(|line| {
                    let line = line.trim_start_matches([' ', '\t']);
                    line.is_empty() || line.starts_with('#')
                });
            if blank {
                Ok(Node::empty_map())
            } else {
                serde_saphyr::from_str(text).map_err(|error| error.to_string())
            }
        }),
        #[cfg(feature = "json")]
        Some("json") => load(path, |text| {
            serde_json::from_str(text).map_err(|error| error.to_string())
        }),
        suffix => Err(Error::Format {
            path: path.to_owned(),
            message: match suffix {
                Some("lua") => "enable the `lua` feature of vs-config".to_owned(),
                Some("yaml" | "yml") => "enable the `yaml` feature of vs-config".to_owned(),
                Some("json") => "enable the `json` feature of vs-config".to_owned(),
                _ => format!(
                    "unknown file suffix, expected one of: {}",
                    SUFFIXES.join(", ")
                ),
            },
        }),
    }
}

#[cfg(any(feature = "json", feature = "lua", feature = "yaml"))]
fn load(path: &Path, parse: impl FnOnce(&str) -> Result<Node, String>) -> Result<Node> {
    let text = fs::read_to_string(path).map_err(|source| Error::Read {
        path: path.to_owned(),
        source,
    })?;
    let fail = |message| Error::Parse {
        path: path.to_owned(),
        message,
    };
    let mut node = parse(&text).map_err(fail)?;
    if !matches!(node.value, Value::Map(_)) {
        return Err(fail("expected a map of settings".to_owned()));
    }
    node.stamp(&Rc::new(Origin::File(path.to_owned())));
    Ok(node)
}

#[cfg(feature = "lua")]
fn parse_lua(path: &Path, text: &str, setup: Option<&LuaSetup<'_>>) -> Result<Node, String> {
    use mlua::serde::de::{Deserializer, Options};
    use serde::Deserialize;

    let lua = mlua::Lua::new();
    if let Some(setup) = setup {
        setup(&lua).map_err(|error| format!("Lua setup failed: {error}"))?;
    }
    let value: mlua::Value = lua
        .load(text)
        .set_name(format!("@{}", path.display()))
        .set_mode(mlua::chunk::ChunkMode::Text)
        .call(())
        .map_err(|error| error.to_string())?;
    if !value.is_table() {
        return Err(format!(
            "expected the script to return a table, got {}",
            value.type_name()
        ));
    }
    // Without mixed-table detection, named keys beside list items are dropped.
    let options = Options::new().detect_mixed_tables(true);
    Node::deserialize(Deserializer::new_with_options(value, options))
        .map_err(|error| error.to_string())
}
