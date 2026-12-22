mod args;

#[cfg(test)]
mod tests;

use std::time::Duration;

use anyhow::{Context, Error, Result};
use tokio::time::{sleep, timeout};
use tracing::{debug, info};
use vs_broker::{
    adapters::tcp::message::TcpBrokerMessage,
    broker::time::BrokerTime,
    task::{example::task_ticker::TaskTicker, BrokerTask},
};
use vs_data_store::{database::view::DataView, topics::TopicKey};
use vs_logging::{init_logging, LogArgs};
use zenoh::{Config, Session};

use crate::args::{Args, Command};

#[tokio::main]
async fn main() -> Result<()> {
    let (args, command) = args::parse()?;
    let logging = init_logging(LogArgs::new("lab-zenoh-poc"))?;
    debug!(path = %logging.path().display(), "Writing lab logs");

    let wait = Duration::from_secs(args.timeout_secs);
    timeout(wait, exchange(&args, &command))
        .await
        .with_context(|| {
            format!(
                "timed out after {}s using {} with key {}",
                args.timeout_secs,
                args.endpoint.as_deref().unwrap_or("multicast discovery"),
                args.key
            )
        })?
}

async fn exchange(args: &Args, command: &Command) -> Result<()> {
    let mut config = serde_json::json!({ "mode": "peer" });
    if let Some(endpoint) = &args.endpoint {
        let endpoints = std::slice::from_ref(endpoint);
        let (listen, connect) = match command {
            Command::Recv => (endpoints, &[][..]),
            Command::Send { .. } => (&[][..], endpoints),
        };
        config["scouting"] = serde_json::json!({ "multicast": { "enabled": false } });
        config["listen"] = serde_json::json!({ "endpoints": listen });
        config["connect"] = serde_json::json!({ "endpoints": connect });
    }

    let config = Config::from_json5(&config.to_string())
        .map_err(Error::from_boxed)
        .context("invalid Zenoh peer configuration")?;
    let connection = args.endpoint.as_deref().unwrap_or("multicast discovery");
    info!(connection, key = %args.key, "Opening Zenoh peer");

    let session = zenoh::open(config)
        .await
        .map_err(Error::from_boxed)
        .with_context(|| format!("could not open Zenoh peer using {connection}"))?;
    debug!(peer = %session.zid(), "Zenoh session opened");

    match command {
        Command::Recv => {
            let message = receive_once(&session, &args.key).await?;
            info!(payload = ?message, "Received broker message");
        }
        Command::Send { topic } => {
            send_tick(&session, &args.key, topic).await?;
            info!(%topic, "Published one TaskTicker output");
        }
    }

    session
        .close()
        .await
        .map_err(Error::from_boxed)
        .context("could not close Zenoh session")
}

async fn send_tick(session: &Session, key: &str, topic: &str) -> Result<()> {
    let publisher = session
        .declare_publisher(key)
        .await
        .map_err(Error::from_boxed)
        .with_context(|| format!("could not declare publisher on {key}"))?;

    debug!(%key, "Waiting for a matching Zenoh subscriber");
    while !publisher
        .matching_status()
        .await
        .map_err(Error::from_boxed)?
        .matching()
    {
        sleep(Duration::from_millis(25)).await;
    }

    let mut ticker = TaskTicker::new(TopicKey::from_str(topic));
    let outputs = ticker.on_execute(&DataView::new(), &BrokerTime::default())?;
    let message = TcpBrokerMessage::Outputs(outputs.get_all_datapoints());
    let payload = rmp_serde::to_vec_named(&message).context("could not encode broker outputs")?;
    publisher
        .put(payload)
        .await
        .map_err(Error::from_boxed)
        .with_context(|| format!("could not publish broker outputs on {key}"))
}

async fn receive_once(session: &Session, key: &str) -> Result<TcpBrokerMessage> {
    let subscriber = session
        .declare_subscriber(key)
        .await
        .map_err(Error::from_boxed)
        .with_context(|| format!("could not declare subscriber on {key}"))?;
    let sample = subscriber
        .recv_async()
        .await
        .map_err(Error::from_boxed)
        .with_context(|| format!("could not receive a broker message on {key}"))?;
    let payload = sample.payload().to_bytes();
    let message = rmp_serde::from_slice(payload.as_ref())
        .with_context(|| format!("could not decode broker message on {}", sample.key_expr()))?;
    debug!(key = %sample.key_expr(), bytes = payload.len(), "Decoded broker message");
    Ok(message)
}
