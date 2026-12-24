use std::collections::VecDeque;
use std::error::Error;
use std::fmt;

use super::{Lookup, LookupError, LookupTime, TfBuffer};

/// Lookups waiting for transforms, without threads or a clock.
///
/// Push a request with any payload, then call [`LookupQueue::poll`] after
/// inserting samples.
#[derive(Debug)]
pub struct LookupQueue<T> {
    capacity: usize,
    pending: VecDeque<Pending<T>>,
}

#[derive(Debug)]
struct Pending<T> {
    target: String,
    source: String,
    time: LookupTime,
    resets: u64,
    item: T,
}

/// A request that left the queue.
#[derive(Debug, PartialEq)]
pub struct Resolved<T> {
    pub item: T,
    pub result: Result<Lookup, QueueError>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QueueError {
    /// No later sample can satisfy the request.
    Lookup(LookupError),
    /// The buffer history was cleared after the request was made.
    TimeReset,
}

impl fmt::Display for QueueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Lookup(error) => error.fmt(f),
            Self::TimeReset => write!(f, "transform history was reset while waiting"),
        }
    }
}

impl Error for QueueError {}

impl<T> LookupQueue<T> {
    /// Holds at most `capacity` requests, and at least one.
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            pending: VecDeque::new(),
        }
    }

    /// Queues a request. A full queue gives back the payload of its oldest one.
    #[must_use = "a returned payload was dropped from the queue"]
    pub fn push(
        &mut self,
        buffer: &TfBuffer,
        target: &str,
        source: &str,
        time: LookupTime,
        item: T,
    ) -> Option<T> {
        let dropped = if self.pending.len() == self.capacity {
            self.pending.pop_front().map(|p| p.item)
        } else {
            None
        };
        self.pending.push_back(Pending {
            target: target.to_owned(),
            source: source.to_owned(),
            time,
            resets: buffer.resets(),
            item,
        });
        dropped
    }

    /// Removes and returns every request that now has a final answer, oldest first.
    pub fn poll(&mut self, buffer: &TfBuffer) -> Vec<Resolved<T>> {
        let mut resolved = Vec::new();
        let mut waiting = VecDeque::new();
        for pending in self.pending.drain(..) {
            let old_time = match pending.time {
                LookupTime::Latest => false,
                LookupTime::At(stamp) => buffer.reset_cutoff().is_none_or(|c| stamp > c),
            };
            let result = if old_time && pending.resets != buffer.resets() {
                Err(QueueError::TimeReset)
            } else {
                match buffer.lookup(&pending.target, &pending.source, pending.time) {
                    Ok(lookup) => Ok(lookup),
                    Err(error)
                        if pending.time == LookupTime::Latest || error.may_resolve_later() =>
                    {
                        waiting.push_back(pending);
                        continue;
                    }
                    Err(error) => Err(QueueError::Lookup(error)),
                }
            };
            resolved.push(Resolved {
                item: pending.item,
                result,
            });
        }
        self.pending = waiting;
        resolved
    }

    pub fn len(&self) -> usize {
        self.pending.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }
}
