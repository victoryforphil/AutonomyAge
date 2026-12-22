use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(version, about)]
pub(crate) struct Args {
    /// TCP endpoint to listen on (recv) or connect to (send). Omit for multicast discovery.
    #[arg(long, global = true)]
    pub endpoint: Option<String>,

    /// Zenoh key that carries the broker message.
    #[arg(
        long,
        global = true,
        default_value = "vs-broker/v1/dev/broker/from/node-a"
    )]
    pub key: String,

    /// Maximum wait in seconds to open the session and exchange the message.
    #[arg(long, global = true, default_value_t = 30)]
    pub timeout_secs: u64,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Publish one TaskTicker output batch.
    Send {
        /// Broker datastore topic written by TaskTicker.
        #[arg(long, default_value = "test/topic/a")]
        topic: String,
    },
    /// Receive and decode one broker message.
    Recv,
}
