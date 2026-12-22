#![cfg(feature = "config")]

use std::path::Path;

use gdac::{Config, ConfigError};
use serde::Deserialize;

#[derive(Debug)]
#[gdac::config(env_prefix = "APP_")]
pub struct Server {
    #[conf(long, env, allow_hyphen_values)]
    host: String,
    #[conf(long, env, serde(rename = "port"))]
    #[serde(rename = "port")]
    listen_port: u16,
    #[serde(default)]
    tls: bool,
    #[conf(repeat, long, env)]
    #[serde(default)]
    peers: Vec<String>,
}

fn server_file() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/server.lua")
}

#[test]
fn applies_cli_over_env_over_lua_over_conf_defaults() -> Result<(), ConfigError> {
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
            "--peers",
            "first",
            "--peers",
            "second",
        ])
        .env([
            ("APP_LISTEN_PORT", "invalid"),
            ("APP_TLS", "false"),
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
        .args(["server", "--host", "--config", "--tls"])
        .env([("APP_LISTEN_PORT", "8080"), ("APP_PEERS", "a,b")])
        .try_parse()?;
    assert!(config.tls);
    assert_eq!(config.host, "--config");
    assert_eq!(config.peers, ["a", "b"]);

    let error = Server::builder()
        .args(["server"])
        .env([("APP_LISTEN_PORT", "65536")])
        .try_parse()
        .unwrap_err();
    assert!(matches!(error, ConfigError::Arguments(_)));
    assert!(error.to_string().contains("APP_LISTEN_PORT"));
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
    assert_eq!(help.exit_code(), 0);
    assert!(help.to_string().contains("APP_LISTEN_PORT"));
    assert!(help.to_string().contains("--config <FILE>"));
}

#[test]
fn reports_reserved_or_empty_config_options() {
    #[derive(Debug)]
    #[gdac::config]
    pub struct Collision {
        #[conf(long = "config")]
        _value: String,
    }

    let error = Collision::builder()
        .args(["collision"])
        .try_parse()
        .unwrap_err();
    assert!(matches!(error, ConfigError::ReservedConfigOption(_)));

    let error = Server::builder()
        .args(["server", "--config="])
        .try_parse()
        .unwrap_err();
    assert!(matches!(error, ConfigError::EmptyConfigPath));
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

#[derive(Debug)]
#[gdac::config]
#[conf(validation_predicate = Window::validate)]
#[serde(try_from = "Bounds")]
pub struct Window {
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
        let window = Self {
            start: bounds.start,
            end: bounds.end,
        };
        window.validate()?;
        Ok(window)
    }
}

impl Window {
    fn validate(&self) -> Result<(), &'static str> {
        if self.start >= self.end {
            return Err("start must precede end");
        }
        Ok(())
    }
}

#[test]
fn validates_once_after_sources_are_combined() -> Result<(), ConfigError> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/invalid_bounds.lua");
    let window = Window::builder()
        .lua_file(&path)
        .args(["window", "--start", "1"])
        .env([] as [(&str, &str); 0])
        .try_parse()?;
    assert_eq!((window.start, window.end), (1, 3));

    let error = Window::builder()
        .lua_file(&path)
        .args(["window"])
        .env([] as [(&str, &str); 0])
        .try_parse()
        .unwrap_err();
    assert!(matches!(error, ConfigError::Arguments(_)));
    assert!(error.to_string().contains("start must precede end"));
    assert!(gdac::from_file::<Window>(path).is_err());
    Ok(())
}
