use gdac::{Config, ConfigBuilder, ConfigError};

use super::*;

fn broker<'a>(args: &[&str], env: &[(&str, &str)]) -> ConfigBuilder<'a, BrokerConfig> {
    BrokerConfig::builder()
        .args(std::iter::once("broker").chain(args.iter().copied()))
        .env(env.iter().copied())
}

fn error(args: &[&str], env: &[(&str, &str)]) -> String {
    broker(args, env).try_parse().unwrap_err().to_string()
}

#[test]
fn schema_defaults_match_prost_and_yield_to_env_then_flags() {
    let config = broker(&[], &[]).try_parse().unwrap();
    assert_eq!(config, BrokerConfig::default());
    assert_eq!((config.name.as_str(), config.listen.port), ("local", 7000));
    assert_eq!(config.queue.max_bytes, 1_048_576);
    assert_eq!(config.queue.flush_secs, 0.5);
    assert_eq!((config.log_dir, config.verbose), (None, false));

    let env = [
        ("BROKER_LISTEN_PORT", "7200"),
        ("BROKER_QUEUE_MAX_BYTES", "18446744073709551615"),
        ("BROKER_TOPICS", "pose,battery"),
        ("BROKER_LOG_DIR", ""),
    ];
    let config = broker(&["-p", "7300", "--verbose"], &env)
        .try_parse()
        .unwrap();
    assert_eq!((config.listen.port, config.verbose), (7300, true));
    assert_eq!(config.queue.max_bytes, u64::MAX);
    assert_eq!(config.topics, ["pose", "battery"]);
    // An explicit empty string is distinct from an absent optional field.
    assert_eq!(config.log_dir.as_deref(), Some(""));
}

#[test]
fn help_uses_schema_comments_defaults_and_names() {
    let Err(ConfigError::Arguments(help)) = broker(&["--help"], &[]).try_parse() else {
        panic!("expected help");
    };
    let help = help.to_string();
    for expected in [
        "Run a message broker",
        "-p, --listen-port",
        "TCP port to listen on, between 1 and 65535.",
        "BROKER_LISTEN_PORT",
        "7000",
        "--queue-flush-secs",
    ] {
        assert!(help.contains(expected), "missing {expected:?} in:\n{help}");
    }
}

#[test]
fn numeric_limits_apply_to_flags_and_env() {
    assert!(error(&["-p", "65536"], &[]).contains("listen.port <= 65535"));
    assert!(error(&[], &[("BROKER_LISTEN_PORT", "0")]).contains("listen.port <= 65535"));
    assert!(error(&["-p", "4294967296"], &[]).contains("number too large"));
}

#[cfg(feature = "lua")]
#[test]
fn lua_file_sits_between_defaults_and_env() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/config.lua");
    let config = broker(&["-a", "0.0.0.0"], &[("BROKER_NAME", "bench")])
        .file(path)
        .try_parse()
        .unwrap();
    assert_eq!(config.name, "bench");
    assert_eq!(config.listen.address, "0.0.0.0");
    assert_eq!(config.listen.port, 7100);
    assert_eq!(config.queue.max_bytes, 8 * 1024 * 1024);
    assert_eq!(config.queue.flush_secs, 0.5);
    assert_eq!(config.topics, ["pose", "battery"]);
}
