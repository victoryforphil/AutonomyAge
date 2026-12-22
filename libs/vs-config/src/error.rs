use std::fmt;
use std::io;
use std::path::PathBuf;

/// Result of loading settings.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Why settings could not be loaded.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// Clap rejected the command line, or `--help` was requested.
    #[error(transparent)]
    Cli(#[from] clap::Error),

    /// Two settings claim the same flag or variable, or one claims a reserved name.
    #[error("config definition: {name} is used by both {first} and {second}")]
    Conflict {
        name: String,
        first: String,
        second: String,
    },

    /// A config file could not be read as UTF-8 text.
    #[error("cannot read {}: {source}", path.display())]
    Read { path: PathBuf, source: io::Error },

    /// The file suffix is unknown, or its Cargo feature is off.
    #[error("cannot load {}: {message}", path.display())]
    Format { path: PathBuf, message: String },

    /// Invalid syntax, a failed Lua script, or a document that is not a map.
    #[error("{}: {message}", path.display())]
    Parse { path: PathBuf, message: String },

    /// The `.vs` directory could not be searched.
    #[error("cannot search for a config file: {0}")]
    Discovery(String),

    /// The Rust `Default` value could not be represented as a document.
    #[error("cannot serialize Rust defaults: {0}")]
    Defaults(String),

    /// A source supplied a value that does not fit the field.
    #[error("{}", describe(field, origin.as_ref(), value.as_deref(), message))]
    Value {
        /// Dotted path of file keys, such as `listen.port`. Empty for the root.
        field: String,
        /// `None` when several sources contributed to the rejected map.
        origin: Option<Origin>,
        /// Original text when the value came from a flag, variable, or text default.
        value: Option<String>,
        message: String,
    },

    /// No source supplied a required field.
    #[error("missing required setting {field}{hint}")]
    Missing {
        field: String,
        /// Lists the flag and variable that would supply the field.
        hint: String,
    },

    /// A `validate` hook rejected the merged settings.
    #[error("invalid settings{}: {message}", scope(field))]
    Validation { field: String, message: String },
}

/// The source of one setting.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Origin {
    Flag(String),
    Env(String),
    File(PathBuf),
    Default,
}

impl Error {
    /// Print the error, or requested help, and exit as Clap does: status 0 for
    /// help and 2 for errors.
    pub fn exit(&self) -> ! {
        match self {
            Self::Cli(error) => error.exit(),
            error => {
                eprintln!("error: {error}\n\nFor more information, try '--help'.");
                std::process::exit(2)
            }
        }
    }
}

impl fmt::Display for Origin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Flag(name) | Self::Env(name) => f.write_str(name),
            Self::File(path) => path.display().fmt(f),
            Self::Default => f.write_str("Rust default"),
        }
    }
}

fn describe(field: &str, origin: Option<&Origin>, value: Option<&str>, message: &str) -> String {
    match (origin, value) {
        (Some(Origin::Default), Some(value)) => {
            format!("invalid default '{value}' for {field}: {message}")
        }
        (Some(origin), Some(value)) => format!("invalid value '{value}' for {origin}: {message}"),
        (Some(origin), None) => format!("{origin}{}: {message}", scope(field)),
        (None, _) => format!("invalid settings{}: {message}", scope(field)),
    }
}

fn scope(field: &str) -> String {
    match field {
        "" => String::new(),
        field => format!(": {field}"),
    }
}
