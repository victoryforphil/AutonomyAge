mod args;

#[cfg(test)]
mod tests;

use std::time::Duration;

use anyhow::{Context, Error, Result};
use clap::Parser;
use tokio::time::{sleep, timeout};
use vs_broker::{
    adapters::tcp::message::TcpBrokerMessage,
    broker::time::BrokerTime,
    task::{example::task_ticker::TaskTicker, BrokerTask},
};
use vs_data_store::{database::view::DataView, topics::TopicKey};
use zenoh::{Config, Session};

use crate::args::{Args, Command};

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    let wait = Duration::from_secs(args.timeout_secs);
    timeout(wait, exchange(&args)).await.with_context(|| {
        format!(
            "timed out after {}s using {} with key {}",
            args.timeout_secs,
            args.endpoint.as_deref().unwrap_or("multicast discovery"),
            args.key
        )
    })?
}

async fn exchange(args: &Args) -> Result<()> {
    let mut config = serde_json::json!({ "mode": "peer" });
    if let Some(endpoint) = &args.endpoint {
        let endpoints = std::slice::from_ref(endpoint);
        let (listen, connect) = match &args.command {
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
    eprintln!(
        "Opening Zenoh peer using {connection} with key {}",
        args.key
    );

    let session = zenoh::open(config)
        .await
        .map_err(Error::from_boxed)
        .with_context(|| format!("could not open Zenoh peer using {connection}"))?;

    match &args.command {
        Command::Recv => {
            let message = receive_once(&session, &args.key).await?;
            println!("{message:?}");
        }
        Command::Send { topic } => {
            send_tick(&session, &args.key, topic).await?;
            println!("Published one TaskTicker output on {topic}");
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
    rmp_serde::from_slice(payload.as_ref())
        .with_context(|| format!("could not decode broker message on {}", sample.key_expr()))
}
