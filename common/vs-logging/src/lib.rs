#![doc = include_str!("../README.md")]

mod config;
mod file;
mod init;
mod pretty;

pub use config::LogArgs;
pub use file::LoggingGuard;
pub use init::{init_logging, init_logging_test};
