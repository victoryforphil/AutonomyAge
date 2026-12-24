//! Capture and decode `vs-broker` traffic for the CLI, web app, and desktop app.
//!
//! The HTTP bridge and frame records are adapted from ZMQ Insight.

pub mod capture;
pub mod decode;
pub mod message;
mod server;
pub mod tcp;
mod workspace;
pub mod zenoh;

pub use server::{router, web_app};
pub use workspace::Defaults;
