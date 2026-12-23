use std::{
    io::{self, Write},
    sync::atomic::{AtomicU64, Ordering},
};

use anyhow::{Context, Result};
use serde::Serialize;
use serde_json::value::RawValue;

use crate::{
    decode::{self, Format},
    message::{unix_millis, Frame},
};

#[derive(Clone, Copy, Serialize)]
#[serde(tag = "transport", rename_all = "snake_case")]
pub enum Source<'a> {
    Zenoh { key: &'a str },
    Tcp { direction: &'static str },
}

#[derive(Serialize)]
struct Record<'a> {
    id: String,
    at: u128,
    source: Source<'a>,
    frames: [Frame; 1],
    #[serde(skip_serializing_if = "Option::is_none")]
    decoded: Option<Box<RawValue>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    decode_error: Option<String>,
}

/// Writes captured frames to stdout as JSON Lines.
pub struct Capture {
    next_id: AtomicU64,
    format: Format,
}

impl Capture {
    pub fn new(format: Format) -> Self {
        Self {
            next_id: AtomicU64::new(1),
            format,
        }
    }

    pub fn write(&self, source: Source<'_>, payload: &[u8]) -> Result<()> {
        let (decoded, decode_error) = match decode::payload(self.format, source, payload) {
            Ok(decoded) => (decoded, None),
            Err(error) => (None, Some(format!("{error:#}"))),
        };

        let mut stdout = io::stdout().lock();
        let record = Record {
            id: self.next_id.fetch_add(1, Ordering::Relaxed).to_string(),
            at: unix_millis(),
            source,
            frames: [Frame::new(payload)],
            decoded,
            decode_error,
        };
        serde_json::to_writer(&mut stdout, &record).context("write capture record")?;
        writeln!(stdout).context("finish capture record")?;
        Ok(())
    }
}
