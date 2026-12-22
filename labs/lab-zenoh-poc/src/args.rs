use anyhow::{Context, Result};
use vs_config::clap::{Arg, Command as Cli};

/// Exchange vs-broker messages between two Zenoh peers.
#[vs_config::config(command = cli)]
pub(crate) struct Args {
    /// TCP endpoint to listen on (recv) or connect to (send). Omit for multicast discovery.
    #[vs_config::field(arg = |arg| arg.global(true))]
    pub endpoint: Option<String>,

    /// Zenoh key that carries the broker message.
    #[vs_config::field(
        arg = |arg| arg.global(true),
        default = "vs-broker/v1/dev/broker/from/node-a"
    )]
    pub key: String,

    /// Maximum wait in seconds to open the session and exchange the message.
    #[vs_config::field(arg = |arg| arg.global(true), default = 30)]
    pub timeout_secs: u64,
}

pub(crate) enum Command {
    Send { topic: String },
    Recv,
}

pub(crate) fn parse() -> Result<(Args, Command)> {
    let (args, matched) = vs_config::Loader::new().load_with_matches();
    let command = match matched.subcommand() {
        Some(("send", send)) => Command::Send {
            topic: send
                .get_one::<String>("topic")
                .cloned()
                .context("send requires a topic")?,
        },
        Some(("recv", _)) => Command::Recv,
        _ => anyhow::bail!("choose send or recv"),
    };
    Ok((args, command))
}

fn cli(command: Cli) -> Cli {
    command
        .version(env!("CARGO_PKG_VERSION"))
        .subcommand_required(true)
        .arg_required_else_help(true)
        .subcommand(
            Cli::new("send")
                .about("Publish one TaskTicker output batch")
                .arg(
                    Arg::new("topic")
                        .long("topic")
                        .value_name("TOPIC")
                        .default_value("test/topic/a")
                        .help("Broker datastore topic written by TaskTicker"),
                ),
        )
        .subcommand(Cli::new("recv").about("Receive and decode one broker message"))
}
