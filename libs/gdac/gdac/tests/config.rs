#![cfg(feature = "config")]

use std::path::Path;

use gdac::{Config, ConfigError, Error};
use serde::Deserialize;

#[derive(Debug)]
#[gdac::config(env_prefix = "APP_")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Server {
    host: String,
    #[serde(alias = "port")]
    listen_port: u16,
    #[serde(default)]
    tls: bool,
    #[serde(default)]
    peers: Vec<String>,
}

fn server_file() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/server.lua")
}

#[test]
fn applies_cli_over_env_over_lua_over_serde_defaults() -> Result<(), ConfigError> {
    let config = Server::builder()
        .lua_file(server_file())
        .args(["server"])
        .env([] as [(&str, &str); 0])
        .try_parse()?;
    assert_eq!(config.host, "127.0.0.1");
    assert_eq!(config.listen_port, 8080);
    assert!(!config.tls);

    let config = Server::builder()
        .lua_file(server_file())
        .args(["server"])
        .env([("APP_LISTEN_PORT", "9000"), ("APP_TLS", "true")])
        .try_parse()?;
    assert_eq!(config.listen_port, 9000);
    assert!(config.tls);

    let config = Server::builder()
        .lua_file("missing.lua")
        .args([
            "server",
            "--config",
            server_file().to_str().unwrap(),
            "--listen-port",
            "9100",
            "--tls=false",
            "--peers",
            "first",
            "--peers",
            "second",
        ])
        .env([
            ("APP_LISTEN_PORT", "invalid"),
            ("APP_TLS", "true"),
            ("APP_PEERS", "other,hosts"),
        ])
        .try_parse()?;
    assert_eq!(config.listen_port, 9100);
    assert!(!config.tls);
    assert_eq!(config.peers, ["first", "second"]);
    Ok(())
}

#[test]
fn parses_without_lua_and_names_invalid_sources() -> Result<(), ConfigError> {
    let config = Server::builder()
        .args(["server", "--host", "localhost", "--tls"])
        .env([("APP_LISTEN_PORT", "8080"), ("APP_PEERS", "a,b")])
        .try_parse()?;
    assert!(config.tls);
    assert_eq!(config.peers, ["a", "b"]);

    let error = Server::builder()
        .args(["server"])
        .env([("APP_LISTEN_PORT", "65536")])
        .try_parse()
        .unwrap_err();
    assert!(
        matches!(error, ConfigError::InvalidValue { ref input, .. } if input == "APP_LISTEN_PORT")
    );
    Ok(())
}

#[test]
fn shows_help_before_reading_lua_or_running_setup() {
    let error = Server::builder()
        .discover_lua_file()
        .args(["server", "--help"])
        .env([("APP_CONFIG", "missing.lua")])
        .setup(|_| panic!("help must not run setup"))
        .try_parse()
        .unwrap_err();
    let ConfigError::Arguments(help) = error else {
        panic!("{error}")
    };
    assert_eq!(help.kind(), clap::error::ErrorKind::DisplayHelp);
    assert!(help.to_string().contains("APP_LISTEN_PORT"));
}

#[test]
fn discovers_config_from_the_app_environment() -> Result<(), ConfigError> {
    let config = Server::builder()
        .discover_lua_file()
        .args(["server"])
        .env([("APP_CONFIG", server_file())])
        .try_parse()?;
    assert_eq!(config.listen_port, 8080);

    let config = Server::builder()
        .lua_file(server_file())
        .args(["server"])
        .env([("APP_CONFIG", "missing.lua")])
        .try_parse()?;
    assert_eq!(config.listen_port, 8080);
    Ok(())
}

#[derive(Config, Deserialize, Debug)]
#[serde(try_from = "Bounds")]
struct Window {
    start: u16,
    end: u16,
}

#[derive(Deserialize)]
struct Bounds {
    start: u16,
    end: u16,
}

impl TryFrom<Bounds> for Window {
    type Error = &'static str;

    fn try_from(bounds: Bounds) -> Result<Self, Self::Error> {
        if bounds.start >= bounds.end {
            return Err("start must precede end");
        }
        Ok(Self {
            start: bounds.start,
            end: bounds.end,
        })
    }
}

#[test]
fn validates_once_after_sources_are_combined() -> Result<(), ConfigError> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/validation_invalid.lua");
    let window = Window::builder()
        .lua_file(&path)
        .args(["window", "--start", "1"])
        .env([] as [(&str, &str); 0])
        .try_parse()?;
    assert_eq!((window.start, window.end), (1, 3));

    let error = Window::builder()
        .lua_file(path)
        .args(["window"])
        .env([] as [(&str, &str); 0])
        .try_parse()
        .unwrap_err();
    assert!(matches!(
        error,
        ConfigError::Load(Error::Deserialize { .. })
    ));
    assert!(error.to_string().contains("start must precede end"));
    Ok(())
}
