#![doc = include_str!("../README.md")]

mod config;
mod path;

pub use config::DirConfig;
pub use path::{DirLocator, DirSource, ResolvedDir};
