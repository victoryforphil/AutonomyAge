use std::{
    io::{self, ErrorKind},
    sync::{Arc, OnceLock},
};

use anyhow::{Context, Error};
use tokio::{
    sync::{
        mpsc::{self, error::TryRecvError},
        Semaphore,
    },
    task::JoinHandle,
    time::{sleep, timeout},
};
use tracing::{debug, warn};
use zenoh::{qos::CongestionControl, sample::SampleKind};

use crate::adapters::BrokerAdapterError;

use super::{adapter_error, config::ZenohBrokerConfig, message::ZenohBrokerMessage};

pub(super) struct ZenohBrokerConnection {
    send_tx: mpsc::Sender<ZenohBrokerMessage>,
    recv_rx: mpsc::Receiver<ZenohBrokerMessage>,
    worker: JoinHandle<()>,
    failure: Arc<OnceLock<String>>,
}

impl ZenohBrokerConnection {
    pub async fn open(config: &ZenohBrokerConfig) -> Result<Self, BrokerAdapterError> {
        if config.key_prefix.is_empty() || config.key_prefix.contains('*') {
            return Err(adapter_error(
                ErrorKind::InvalidInput,
                "Zenoh key prefix must be concrete",
            ));
        }
        if !(1..=Semaphore::MAX_PERMITS).contains(&config.queue_capacity) {
            return Err(adapter_error(
                ErrorKind::InvalidInput,
                "invalid Zenoh queue capacity",
            ));
        }
        if config.match_timeout.is_zero() {
            return Err(adapter_error(
                ErrorKind::InvalidInput,
                "Zenoh match timeout must be positive",
            ));
        }
        if config.match_poll_interval.is_zero() {
            return Err(adapter_error(
                ErrorKind::InvalidInput,
                "Zenoh match poll interval must be positive",
            ));
        }
        let session = zenoh::open(config.session_config()?).await?;
        let (inbound_key, outbound_key) = config.keys();
        let subscriber = session.declare_subscriber(inbound_key.clone()).await?;
        let publisher = session
            .declare_publisher(outbound_key.clone())
            .congestion_control(CongestionControl::Block)
            .await?;
        let (send_tx, mut transmit) = mpsc::channel(config.queue_capacity);
        let (receive, recv_rx) = mpsc::channel(config.queue_capacity);
        let match_timeout = config.match_timeout;
        let match_poll_interval = config.match_poll_interval;
        let failure = Arc::new(OnceLock::new());
        let worker_failure = Arc::clone(&failure);

        debug!(%inbound_key, %outbound_key, "Opened Zenoh broker peer");
        let worker = tokio::spawn(async move {
            let publish = async {
                while let Some(message) = transmit.recv().await {
                    timeout(match_timeout, async {
                        while !publisher
                            .matching_status()
                            .await
                            .map_err(Error::from_boxed)?
                            .matching()
                        {
                            sleep(match_poll_interval).await;
                        }
                        Ok::<_, Error>(())
                    })
                    .await
                    .with_context(|| {
                        format!("waiting for a matching subscriber on {outbound_key}")
                    })??;
                    let payload = rmp_serde::to_vec_named(&message)?;
                    publisher.put(payload).await.map_err(Error::from_boxed)?;
                }
                Ok::<_, Error>(())
            };
            let subscribe = async {
                loop {
                    let sample = subscriber.recv_async().await.map_err(Error::from_boxed)?;
                    if sample.kind() != SampleKind::Put {
                        continue;
                    }
                    let payload = sample.payload().to_bytes();
                    match rmp_serde::from_slice(payload.as_ref()) {
                        Ok(message) => {
                            if receive.send(message).await.is_err() {
                                return Ok::<_, Error>(());
                            }
                        }
                        Err(error) => warn!(%inbound_key, %error, "Invalid Zenoh broker message"),
                    }
                }
            };

            if let Err(error) = tokio::try_join!(publish, subscribe) {
                warn!(%inbound_key, %outbound_key, %error, "Zenoh broker peer stopped");
                let _ = worker_failure.set(format!("{error:#}"));
            }
            drop(session);
        });
        Ok(Self {
            send_tx,
            recv_rx,
            worker,
            failure,
        })
    }

    pub fn send(&self, message: ZenohBrokerMessage) -> Result<(), BrokerAdapterError> {
        self.reserve()?.send(message);
        Ok(())
    }

    pub fn reserve(&self) -> Result<mpsc::Permit<'_, ZenohBrokerMessage>, BrokerAdapterError> {
        self.send_tx.try_reserve().map_err(|err| match err {
            mpsc::error::TrySendError::Full(_) => {
                adapter_error(ErrorKind::WouldBlock, "Zenoh broker send queue is full")
            }
            mpsc::error::TrySendError::Closed(_) => self.closed_error(),
        })
    }

    pub fn recv(&mut self) -> Result<Option<ZenohBrokerMessage>, BrokerAdapterError> {
        match self.recv_rx.try_recv() {
            Ok(message) => Ok(Some(message)),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err(self.closed_error()),
        }
    }

    pub fn pending(&self) -> usize {
        self.recv_rx.len()
    }

    fn closed_error(&self) -> BrokerAdapterError {
        let message = match self.failure.get() {
            Some(cause) => format!("Zenoh broker peer stopped: {cause}"),
            None => "Zenoh broker peer stopped".to_owned(),
        };
        BrokerAdapterError::Generic(Box::new(io::Error::new(ErrorKind::BrokenPipe, message)))
    }
}

impl Drop for ZenohBrokerConnection {
    fn drop(&mut self) {
        self.worker.abort();
    }
}
