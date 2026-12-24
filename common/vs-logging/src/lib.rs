#![doc = include_str!("../README.md")]

mod config;
#[cfg(feature = "file")]
mod file;
mod init;
mod pretty;

#[cfg(feature = "file")]
pub use config::LogArgs;
pub use config::{Console, LogFilter, LogFormat, LogSettings};
#[cfg(feature = "file")]
pub use file::{FileMode, FileOutput, LoggingGuard};
pub use init::{init_console, init_logging_test};
#[cfg(feature = "file")]
pub use init::{init_logging, init_logging_with};
