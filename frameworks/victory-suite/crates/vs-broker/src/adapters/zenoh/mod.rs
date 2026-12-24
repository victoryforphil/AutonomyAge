//! Broker transport between a broker and one known node over Zenoh.
//!
//! Both peers use the same key prefix and node ID. The broker publishes to
//! `<prefix>/nodes/<id>/inbox` and the node publishes to the corresponding
//! `outbox`. The connection owns the session and moves MessagePack messages
//! between Zenoh and bounded queues.
//!
//! The adapter combines the broker's input and execute calls into one wire
//! message. A node returns its outputs with the response, and the broker
//! drains those outputs before it observes completion.

mod adapter;
mod config;
mod connection;
mod message;

use std::io;

use super::BrokerAdapterError;

pub use adapter::ZenohBrokerAdapter;
pub use config::{ZenohBrokerConfig, ZenohBrokerRole};
pub use message::{Completion, Execution, ZenohBrokerMessage};

fn adapter_error(kind: io::ErrorKind, message: &'static str) -> BrokerAdapterError {
    BrokerAdapterError::Generic(Box::new(io::Error::new(kind, message)))
}

#[cfg(test)]
mod tests;
