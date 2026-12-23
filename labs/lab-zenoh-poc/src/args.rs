use std::ffi::OsString;

use anyhow::{Context, Result};
use gdac::clap::{parser::ValueSource, Arg, ArgMatches, Command as Cli};
use gdac::{Config, ConfigBuilder};

/// Exchange vs-broker messages between two Zenoh peers.
#[gdac::config(env_prefix = "LAB_ZENOH_POC_")]
pub struct Args {
    /// TCP endpoint to listen on (recv) or connect to (send). Omit for multicast discovery.
    pub endpoint: Option<String>,

    /// Zenoh key that carries the broker message.
    #[gdac::field(default = "vs-broker/v1/dev/broker/from/node-a")]
    pub key: String,

    /// Maximum wait in seconds to open the session and exchange the message.
    #[gdac::field(default = 30)]
    pub timeout_secs: u64,
}

pub(crate) enum Command {
    Send { topic: String },
    Recv,
}

pub(crate) fn parse() -> Result<(Args, Command)> {
    let cli = cli()?;
    let matched = cli.clone().get_matches();
    let args = settings(&cli, &matched).parse();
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

pub(crate) fn cli() -> Result<Cli> {
    let command = gdac::cli_command::<Args>()
        .map_err(|error| anyhow::anyhow!("{error}"))?
        .mut_args(|arg| {
            if matches!(arg.get_long(), Some("endpoint" | "key" | "timeout-secs")) {
                arg.global(true)
            } else {
                arg
            }
        });
    Ok(command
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
        .subcommand(Cli::new("recv").about("Receive and decode one broker message")))
}

pub(crate) fn settings(cli: &Cli, matched: &ArgMatches) -> ConfigBuilder<'static, Args> {
    let mut args = vec![OsString::from(cli.get_name())];
    for argument in cli.get_arguments() {
        let id = argument.get_id().as_str();
        if matched.value_source(id) != Some(ValueSource::CommandLine) {
            continue;
        }
        if let (Some(long), Some(values)) = (argument.get_long(), matched.get_raw(id)) {
            args.extend(values.map(|value| {
                let mut flag = OsString::from(format!("--{long}="));
                flag.push(value);
                flag
            }));
        }
    }
    Args::builder().args(args)
}
