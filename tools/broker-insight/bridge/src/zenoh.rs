use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Weak,
    },
    time::{Duration, Instant},
};

use anyhow::{Context, Error, Result};
use serde::Serialize;
use serde_json::json;
use tokio::{
    sync::{mpsc, Mutex},
    time::{sleep, timeout_at},
};
use vs_broker::adapters::zenoh::{Execution, ZenohBrokerMessage};
use zenoh::{
    pubsub::Subscriber,
    sample::{Locality, Sample, SampleKind},
    Session,
};

use crate::{
    capture::{Capture, Source},
    message::{Message, MAX_FRAME_BYTES},
};

const QUEUE_CAPACITY: usize = 1024;
const REQUEST_TIMEOUT: Duration = Duration::from_millis(2500);

/// Opens a peer session. An empty endpoint list uses multicast discovery.
pub async fn open(endpoints: &[String]) -> Result<Session> {
    let mut config = json!({ "mode": "peer" });
    if !endpoints.is_empty() {
        config["scouting"] = json!({ "multicast": { "enabled": false } });
        config["connect"] = json!({ "endpoints": endpoints });
    }
    let config = zenoh::Config::from_json5(&config.to_string()).map_err(Error::from_boxed)?;
    zenoh::open(config)
        .await
        .map_err(Error::from_boxed)
        .context("open Zenoh session")
}

/// Shares one session among the subscriptions and requests for each endpoint.
#[derive(Clone, Default)]
pub(crate) struct Sessions(Arc<Mutex<HashMap<String, Weak<Session>>>>);

impl Sessions {
    pub async fn get(&self, endpoint: &str) -> Result<Arc<Session>> {
        let mut sessions = self.0.lock().await;
        if let Some(session) = sessions.get(endpoint).and_then(Weak::upgrade) {
            return Ok(session);
        }
        let endpoints = match endpoint {
            "" => Vec::new(),
            endpoint => vec![endpoint.to_owned()],
        };
        let session = Arc::new(open(&endpoints).await?);
        sessions.retain(|_, session| session.strong_count() > 0);
        sessions.insert(endpoint.to_owned(), Arc::downgrade(&session));
        Ok(session)
    }
}

/// Live publications matching one key expression.
///
/// `vs-broker` publishes with blocking congestion control, so a subscriber that
/// stops reading can stall the broker. This one drops samples when its queue is full.
pub struct Traffic {
    samples: mpsc::Receiver<Sample>,
    dropped: Arc<AtomicU64>,
    _subscriber: Subscriber<()>,
}

impl Traffic {
    pub async fn subscribe(session: &Session, key_expr: &str) -> Result<Self> {
        let (sender, samples) = mpsc::channel(QUEUE_CAPACITY);
        let dropped = Arc::new(AtomicU64::new(0));
        let overflow = Arc::clone(&dropped);
        let subscriber = session
            .declare_subscriber(key_expr)
            .callback(move |sample| {
                if sample.kind() == SampleKind::Put && sender.try_send(sample).is_err() {
                    overflow.fetch_add(1, Ordering::Relaxed);
                }
            })
            .await
            .map_err(Error::from_boxed)
            .with_context(|| format!("subscribe to {key_expr}"))?;
        Ok(Self {
            samples,
            dropped,
            _subscriber: subscriber,
        })
    }

    /// Waits for the next publication. Returns `None` once the session closes.
    pub async fn recv(&mut self) -> Option<Sample> {
        self.samples.recv().await
    }

    /// Publications dropped because the reader fell behind.
    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }
}

/// Whether the session currently has a link to any peer or router.
pub(crate) async fn is_linked(session: &Session) -> bool {
    let info = session.info();
    info.peers_zid().await.next().is_some() || info.routers_zid().await.next().is_some()
}

pub(crate) fn sample_bytes(sample: &Sample) -> usize {
    sample.payload().len() + sample.attachment().map_or(0, |attachment| attachment.len())
}

/// Writes every matching publication to the capture until the session closes.
pub async fn capture(key_expr: &str, endpoints: &[String], capture: &Capture) -> Result<()> {
    let session = open(endpoints).await?;
    let mut traffic = Traffic::subscribe(&session, key_expr).await?;
    eprintln!("Subscribed to {key_expr}");

    let mut reported = 0;
    while let Some(sample) = traffic.recv().await {
        let dropped = traffic.dropped();
        if dropped > reported {
            eprintln!(
                "Dropped {} payloads: output is too slow",
                dropped - reported
            );
            reported = dropped;
        }
        let key = sample.key_expr().as_str();
        if sample.payload().len() > MAX_FRAME_BYTES {
            eprintln!("Skipped {key} payload of {} bytes", sample.payload().len());
            continue;
        }
        capture.write(Source::Zenoh { key }, &sample.payload().to_bytes())?;
    }
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Exchange {
    reply: Message,
    elapsed_ms: u128,
}

pub(crate) enum ExchangeError {
    NoNode,
    NoResponse,
    ReplyTooLarge,
    Transport(Error),
}

impl From<Error> for ExchangeError {
    fn from(error: Error) -> Self {
        Self::Transport(error)
    }
}

/// Runs a task on the node behind `node_key` and waits for its matching response.
///
/// `node_key` is the part of the node's keys before `/inbox` and `/outbox`.
pub(crate) async fn execute(
    session: &Session,
    node_key: &str,
    mut execution: Execution,
) -> Result<Exchange, ExchangeError> {
    // The adapter starts its IDs in the lower half of the range. Staying in the
    // upper half keeps the broker from taking this response for one of its own.
    execution.id = rand::random::<u64>() | 1 << 63;
    let id = execution.id;
    let payload = rmp_serde::to_vec_named(&ZenohBrokerMessage::ExecuteTask(execution))
        .context("encode execute request")?;

    let inbox = format!("{node_key}/inbox");
    let mut responses = Traffic::subscribe(session, &format!("{node_key}/outbox")).await?;
    // Match only remote subscribers, because a traffic pane may share this session.
    let node = session
        .declare_publisher(inbox.clone())
        .allowed_destination(Locality::Remote)
        .await
        .map_err(Error::from_boxed)?;
    let deadline = tokio::time::Instant::now() + REQUEST_TIMEOUT;
    timeout_at(deadline, async {
        while !node
            .matching_status()
            .await
            .map_err(Error::from_boxed)?
            .matching()
        {
            sleep(Duration::from_millis(10)).await;
        }
        Ok::<_, Error>(())
    })
    .await
    .map_err(|_| ExchangeError::NoNode)??;

    let start = Instant::now();
    session
        .put(inbox, payload)
        .await
        .map_err(Error::from_boxed)
        .context("publish execute request")?;
    let response = async {
        while let Some(sample) = responses.recv().await {
            let message = rmp_serde::from_slice(&sample.payload().to_bytes());
            if matches!(message, Ok(ZenohBrokerMessage::TaskResponse(completion)) if completion.id == id)
            {
                return Some(sample);
            }
        }
        None
    };
    let sample = timeout_at(tokio::time::Instant::now() + REQUEST_TIMEOUT, response)
        .await
        .ok()
        .flatten()
        .ok_or(ExchangeError::NoResponse)?;
    let elapsed_ms = start.elapsed().as_millis();
    if sample_bytes(&sample) > MAX_FRAME_BYTES {
        return Err(ExchangeError::ReplyTooLarge);
    }
    Ok(Exchange {
        reply: Message::from_sample(&sample),
        elapsed_ms,
    })
}
