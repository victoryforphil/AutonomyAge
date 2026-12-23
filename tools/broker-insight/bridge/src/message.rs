// Adapted from zmq-insight's bridge/src/sockets.rs.

use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Serialize;
use zenoh::sample::Sample;

use crate::decode::{self, Decoded};

pub const MAX_FRAME_BYTES: usize = 64 * 1024;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Serialize)]
pub struct Frame {
    text: Option<String>,
    base64: String,
    bytes: usize,
    /// Structured views of the original bytes, with the most specific one first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    decoded: Vec<Decoded>,
}

impl Frame {
    pub fn new(payload: &[u8]) -> Self {
        Self {
            text: std::str::from_utf8(payload).ok().map(str::to_owned),
            base64: STANDARD.encode(payload),
            bytes: payload.len(),
            decoded: Vec::new(),
        }
    }
}

/// A captured publication: its key, its payload, and an attachment if it has one.
#[derive(Serialize)]
pub struct Message {
    id: String,
    at: u128,
    frames: Vec<Frame>,
}

impl Message {
    pub fn from_sample(sample: &Sample) -> Self {
        let payload = sample.payload().to_bytes();
        let mut frames = vec![
            Frame::new(sample.key_expr().as_str().as_bytes()),
            Frame {
                decoded: decode::views(&payload),
                ..Frame::new(&payload)
            },
        ];
        if let Some(attachment) = sample.attachment() {
            frames.push(Frame::new(&attachment.to_bytes()));
        }
        Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed).to_string(),
            at: unix_millis(),
            frames,
        }
    }
}

pub fn unix_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}
