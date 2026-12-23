use std::{
    net::{IpAddr, SocketAddr},
    path::PathBuf,
};

use anyhow::{Context, Result};
use broker_insight::{capture::Capture, decode::Format, tcp, web_app, zenoh, Defaults};
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(about = "Inspect live payloads from vs-broker adapters")]
struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Serve the web app and its bridge to Zenoh.
    Serve {
        /// Address to listen on. The bridge only answers local requests.
        #[arg(long, env = "HOST", default_value = "127.0.0.1")]
        host: IpAddr,

        #[arg(long, env = "PORT", default_value_t = 3030)]
        port: u16,

        /// Directory containing the built frontend.
        #[arg(long, default_value = "dist")]
        dist: PathBuf,

        #[command(flatten)]
        defaults: Defaults,
    },
    /// Subscribe to Zenoh publications and print them as JSON Lines.
    Zenoh {
        /// Zenoh key expression to subscribe to.
        #[arg(long, default_value = "vs-broker/v1/dev/nodes/*/*")]
        key_expr: String,

        /// Peer endpoint to connect to (repeatable). Omit for multicast discovery.
        #[arg(long)]
        endpoint: Vec<String>,

        #[command(flatten)]
        output: Output,
    },
    /// Relay a vs-broker TCP connection and print both directions as JSON Lines.
    Tcp {
        /// Local address to listen on for the broker node.
        #[arg(long, default_value = "127.0.0.1:3001")]
        listen: SocketAddr,

        /// Address of the broker TCP server.
        #[arg(long, default_value = "127.0.0.1:3000")]
        upstream: SocketAddr,

        #[command(flatten)]
        output: Output,
    },
}

#[derive(clap::Args)]
struct Output {
    /// Payload view. Every record includes the original bytes in base64.
    #[arg(long, value_enum, default_value = "broker")]
    format: Format,
}

#[tokio::main]
async fn main() -> Result<()> {
    match Args::parse().command {
        Command::Serve {
            host,
            port,
            dist,
            defaults,
        } => {
            let listener = tokio::net::TcpListener::bind((host, port))
                .await
                .with_context(|| format!("listen on {host}:{port}"))?;
            println!(
                "Broker Insight listening on http://{}",
                listener.local_addr()?
            );
            if !dist.join("index.html").exists() {
                eprintln!("No frontend in {}. Serving the API only.", dist.display());
            }
            axum::serve(listener, web_app(dist, defaults)).await?;
            Ok(())
        }
        Command::Zenoh {
            key_expr,
            endpoint,
            output,
        } => zenoh::capture(&key_expr, &endpoint, &Capture::new(output.format)).await,
        Command::Tcp {
            listen,
            upstream,
            output,
        } => tcp::relay(listen, upstream, &Capture::new(output.format)).await,
    }
}
