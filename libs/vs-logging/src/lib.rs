//! Shared console and file logging for Victory Suite applications.

mod config;
mod file;
mod init;
mod pretty;

pub use config::InitOptions;
pub use file::LoggingGuard;
pub use init::{init_logging, init_logging_test};
