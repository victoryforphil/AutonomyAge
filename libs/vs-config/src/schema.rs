use std::fmt;

use clap::{Arg, Command};
use serde::de::DeserializeOwned;

use crate::node::Node;

/// Settings defined with [`macro@crate::config`]. The macro is the only supported implementor.
pub trait Config: DeserializeOwned {
    #[doc(hidden)]
    fn __schema() -> Schema;

    #[doc(hidden)]
    fn __validate(&self) -> Result<(), Invalid>;
}

/// Everything Serde cannot tell us about one config struct.
pub struct Schema {
    /// Binary or package name, used for help and the fallback `env_prefix`.
    pub program: &'static str,
    pub docs: &'static str,
    pub env_prefix: Option<&'static str>,
    /// Serializes the struct's `Default` value.
    pub defaults: Option<fn() -> Result<Node, String>>,
    pub command: Option<fn(Command) -> Command>,
    pub fields: Vec<Field>,
}

pub struct Field {
    /// Rust field name, the source of the generated flag and variable names.
    pub name: &'static str,
    /// Serde key in files.
    pub key: &'static str,
    pub aliases: &'static [&'static str],
    /// A string literal default, parsed like a flag value.
    pub default: Option<&'static str>,
    pub kind: Kind,
}

pub enum Kind {
    Setting(Setting),
    Nested(Nested),
    FileOnly,
}

pub struct Nested {
    pub schema: fn() -> Schema,
    pub prefix: Option<&'static str>,
    /// Leave the group out unless some source sets a value in it.
    pub optional: bool,
}

pub struct Setting {
    pub docs: &'static str,
    pub short: Option<char>,
    pub long: Name,
    pub env: Name,
    pub switch: bool,
    pub list: bool,
    /// How help displays the default.
    pub default_help: Option<&'static str>,
    pub arg: Option<fn(Arg) -> Arg>,
}

pub enum Name {
    Auto,
    Exact(&'static str),
    Off,
}

impl Schema {
    pub(crate) fn env_prefix(&self) -> String {
        match self.env_prefix {
            Some(prefix) => prefix.to_owned(),
            None => format!("{}_", shouty(self.program)),
        }
    }
}

pub(crate) fn shouty(name: &str) -> String {
    name.replace(|c: char| !c.is_ascii_alphanumeric(), "_")
        .to_ascii_uppercase()
}

/// A failed `validate` hook and the nested group it belongs to.
#[derive(Debug)]
pub struct Invalid {
    pub(crate) path: Vec<&'static str>,
    pub(crate) message: String,
}

impl Invalid {
    pub fn within(mut self, key: &'static str) -> Self {
        self.path.insert(0, key);
        self
    }
}

pub fn validate<C, E: fmt::Display>(
    config: &C,
    check: impl FnOnce(&C) -> Result<(), E>,
) -> Result<(), Invalid> {
    check(config).map_err(|error| Invalid {
        path: Vec::new(),
        // Alternate form keeps the context chain of `anyhow` errors.
        message: format!("{error:#}"),
    })
}
