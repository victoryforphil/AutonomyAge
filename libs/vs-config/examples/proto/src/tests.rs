use vs_config::Loader;

use super::*;

fn loader(args: &[&str], env: &[(&str, &str)]) -> Loader<'static, BrokerConfig> {
    Loader::new()
        .args(["proto_broker"].iter().chain(args))
        .env(env.iter().copied())
}

#[test]
fn schema_defaults_yield_to_env_and_flags() {
    let config = loader(&["--name", "dev"], &[]).try_load().unwrap();
    let expected = BrokerConfig {
        name: "dev".to_owned(),
        ..BrokerConfig::default()
    };
    assert_eq!(config, expected);
    assert_eq!(config.listen.address, "127.0.0.1");
    assert_eq!((config.listen.port, config.flush_secs), (7000, 0.5));
    assert_eq!((config.retain, config.verbose), (true, false));
    assert_eq!(config.log_dir, None);

    // The prefix comes from the binary name.
    let env = [
        ("PROTO_BROKER_LISTEN_PORT", "7200"),
        ("PROTO_BROKER_LOG_DIR", "/tmp/broker"),
        ("PROTO_BROKER_VERBOSE", "true"),
    ];
    let config = loader(&["--name", "dev"], &env).try_load().unwrap();
    assert_eq!((config.listen.port, config.verbose), (7200, true));
    assert_eq!(config.log_dir.as_deref(), Some("/tmp/broker"));

    let config = loader(
        &[
            "--name=dev",
            "-p",
            "7300",
            "--retain=false",
            "--verbose=false",
        ],
        &env,
    )
    .try_load()
    .unwrap();
    assert_eq!(config.listen.port, 7300);
    assert_eq!((config.retain, config.verbose), (false, false));
}

#[cfg(feature = "lua")]
#[test]
fn lua_sits_between_schema_defaults_and_environment() {
    let config = loader(&["-p", "7300"], &[("PROTO_BROKER_LOG_DIR", "/tmp/broker")])
        .files([concat!(env!("CARGO_MANIFEST_DIR"), "/config.lua")])
        .try_load()
        .unwrap();
    assert_eq!(config.name, "field-robot");
    assert_eq!(config.topics, ["pose", "battery"]);
    assert_eq!((config.listen.port, config.retain), (7300, false));
    assert_eq!(config.log_dir.as_deref(), Some("/tmp/broker"));
    assert_eq!(config.flush_secs, 0.5);
}

#[test]
fn help_and_errors_use_the_schema() {
    let help = loader(&["--help"], &[]).try_load().unwrap_err().to_string();
    // Workspace-wide builds enable Clap's line wrapping.
    let help = help.split_whitespace().collect::<Vec<_>>().join(" ");
    for expected in [
        "Run a message broker",
        "-p, --listen-port <PORT>",
        "TCP port to listen on, from 1 to 65535",
        "[env: PROTO_BROKER_LISTEN_PORT] [default: 7000]",
        "[default: true]",
    ] {
        assert!(help.contains(expected), "missing {expected} in:\n{help}");
    }

    // Prost's `Default` has an empty name, but loading still requires one.
    let missing = loader(&[], &[]).try_load().unwrap_err().to_string();
    assert!(missing.contains("--name or PROTO_BROKER_NAME"), "{missing}");
    let range = loader(&["--name=dev", "-p", "65536"], &[])
        .try_load()
        .unwrap_err()
        .to_string();
    assert!(range.contains("port must be from 1 to 65535"), "{range}");
    let typed = loader(&["--name=dev", "-p", "many"], &[])
        .try_load()
        .unwrap_err()
        .to_string();
    assert!(typed.contains("'many' for --listen-port"), "{typed}");
}
