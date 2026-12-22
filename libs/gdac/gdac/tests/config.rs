#![cfg(feature = "config")]

use std::path::{Path, PathBuf};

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

/// The same settings in every format this build can load.
const FORMATS: &[&str] = &[
    #[cfg(feature = "lua")]
    "lua",
    #[cfg(feature = "yaml")]
    "yaml",
    #[cfg(feature = "json")]
    "json",
];

fn fixture(name: &str, format: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
        .with_extension(format)
}

#[test]
fn shorthand_defaults_work_on_a_config_type_named_args() -> Result<(), ConfigError> {
    #[gdac::config]
    pub struct Args {
        #[gdac::field(default = "world")]
        name: String,
        #[gdac::field(default = 8000)]
        port: u16,
    }

    let defaults = Args::builder()
        .args(["hello"])
        .env([] as [(&str, &str); 0])
        .try_parse()?;
    assert_eq!((defaults.name.as_str(), defaults.port), ("world", 8000));

    let overridden = Args::builder()
        .args(["hello", "--name", "Ada"])
        .env([("ARGS_PORT", "9000")])
        .try_parse()?;
    assert_eq!((overridden.name.as_str(), overridden.port), ("Ada", 9000));
    Ok(())
}

#[gdac::config(env_prefix = "DEMO_", defaults)]
#[serde(default)]
pub struct DemoConfig {
    #[gdac::field(conf(flatten, prefix = "listen"))]
    listen: ListenConfig,
    tls: bool,
    label: Option<String>,
    #[gdac::field(conf(repeat, long, env))]
    peers: Vec<u16>,
}

#[gdac::config(env_prefix = "")]
#[derive(gdac::serde::Serialize)]
pub struct ListenConfig {
    host: String,
    #[gdac::field(serde(rename = "tcp_port"))]
    port: u16,
}

impl Default for DemoConfig {
    fn default() -> Self {
        Self {
            listen: ListenConfig {
                host: "localhost".into(),
                port: 8000,
            },
            tls: true,
            label: Some("base".into()),
            peers: vec![1, 2],
        }
    }
}

#[test]
fn rust_defaults_supply_fields_beneath_args_and_environment() -> Result<(), ConfigError> {
    let defaults = DemoConfig::builder()
        .args(["demo"])
        .env([] as [(&str, &str); 0])
        .try_parse()?;
    assert_eq!(defaults.listen.host, "localhost");
    assert_eq!(defaults.listen.port, 8000);
    assert!(defaults.tls);
    assert_eq!(defaults.label.as_deref(), Some("base"));
    assert_eq!(defaults.peers, [1, 2]);

    let overridden = DemoConfig::builder()
        .args(["demo", "--listen-port", "8100"])
        .env([("DEMO_TLS", "false"), ("DEMO_LABEL", "env")])
        .try_parse()?;
    assert_eq!(overridden.listen.port, 8100);
    assert!(!overridden.tls);
    assert_eq!(overridden.label.as_deref(), Some("env"));
    Ok(())
}

#[cfg(feature = "lua")]
#[test]
fn partial_lua_inherits_rust_defaults() -> Result<(), ConfigError> {
    let script = Path::new(env!("CARGO_TARGET_TMPDIR")).join("rust_defaults.lua");
    std::fs::write(
        &script,
        "return { listen = { tcp_port = 8080 }, peers = {} }",
    )
    .unwrap();

    let config = DemoConfig::builder()
        .file(script)
        .args(["demo"])
        .env([] as [(&str, &str); 0])
        .try_parse()?;
    assert_eq!(config.listen.host, "localhost");
    assert_eq!(config.listen.port, 8080);
    assert!(config.peers.is_empty());

    let direct: DemoConfig = gdac::from_str("return { tls = false }")?;
    assert_eq!(direct.listen.port, 8000);
    assert!(!direct.tls);
    Ok(())
}

#[test]
fn applies_cli_over_env_over_file_over_conf_defaults() -> Result<(), ConfigError> {
    for format in FORMATS {
        let file = fixture("server", format);
        let config = Server::builder()
            .file(&file)
            .args(["server"])
            .env([] as [(&str, &str); 0])
            .try_parse()?;
        assert_eq!(config.host, "127.0.0.1");
        assert_eq!(config.listen_port, 8080);
        assert!(!config.tls);

        let config = Server::builder()
            .file(&file)
            .args(["server"])
            .env([("APP_LISTEN_PORT", "9000"), ("APP_TLS", "true")])
            .try_parse()?;
        assert_eq!(config.listen_port, 9000);
        assert!(config.tls);

        let config = Server::builder()
            .files(["missing.toml", "also-missing.json"])
            .args([
                "server",
                "--config",
                file.to_str().unwrap(),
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
    }
    Ok(())
}

#[test]
fn parses_without_a_file_and_names_invalid_sources() -> Result<(), ConfigError> {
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
fn shows_help_before_selecting_or_reading_a_file() {
    for flag in ["-h", "--help"] {
        let error = Server::builder()
            .discover_file()
            .args(["server", "--config", "missing.toml", flag])
            .env([("APP_CONFIG", "missing.lua")])
            .try_parse()
            .unwrap_err();
        let ConfigError::Arguments(help) = error else {
            panic!("{error}")
        };
        assert_eq!(help.exit_code(), 0);
        let help = help.to_string();
        assert!(help.contains("APP_LISTEN_PORT"));
        assert_eq!(help.contains("--config <FILE>"), !FORMATS.is_empty());
        for format in ["lua", "yaml", "json"] {
            let listed = help.contains(&format!(".{format}"));
            assert_eq!(listed, FORMATS.contains(&format), "{help}");
        }
    }
}

#[cfg(feature = "lua")]
#[test]
fn runs_setup_only_for_a_selected_lua_file() -> Result<(), ConfigError> {
    let script = Path::new(env!("CARGO_TARGET_TMPDIR")).join("setup.lua");
    std::fs::write(&script, "return { host = host, port = 80 }").unwrap();
    let config = Server::builder()
        .file(&script)
        .args(["server"])
        .env([] as [(&str, &str); 0])
        .setup(|lua| lua.globals().set("host", "from-rust"))
        .try_parse()?;
    assert_eq!(config.host, "from-rust");

    let error = Server::builder()
        .files([&script, &script])
        .args(["server"])
        .env([] as [(&str, &str); 0])
        .setup(|_| Ok(()))
        .try_parse()
        .unwrap_err();
    assert!(matches!(
        error,
        ConfigError::Load(gdac::Error::Setup { .. })
    ));

    for args in [&["server", "--help"][..], &["server", "--config=x.toml"]] {
        let result = Server::builder()
            .file(fixture("server", "lua"))
            .args(args)
            .setup(|_| panic!("setup must not run"))
            .try_parse();
        assert!(result.is_err());
    }
    #[cfg(feature = "json")]
    Server::builder()
        .file(fixture("server", "json"))
        .args(["server"])
        .env([] as [(&str, &str); 0])
        .setup(|_| panic!("setup must not run"))
        .try_parse()?;
    Ok(())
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
fn selects_a_file_from_the_app_environment() -> Result<(), ConfigError> {
    for format in FORMATS {
        let file = fixture("server", format);
        let config = Server::builder()
            .discover_file()
            .args(["server"])
            .env([("APP_CONFIG", &file)])
            .try_parse()?;
        assert_eq!(config.listen_port, 8080);

        let config = Server::builder()
            .file(file)
            .args(["server"])
            .env([("APP_CONFIG", "missing.lua")])
            .try_parse()?;
        assert_eq!(config.listen_port, 8080);
    }
    Ok(())
}

#[test]
fn rejects_unavailable_formats_before_reading() {
    let load = |path: &str| {
        Server::builder()
            .args(["server", "--config", path])
            .try_parse()
            .unwrap_err()
    };
    for (path, feature) in [
        ("missing.lua", "lua"),
        ("missing.yaml", "yaml"),
        ("missing.YML", "yaml"),
        ("missing.json", "json"),
    ] {
        let error = load(path);
        let ConfigError::Load(error) = error else {
            panic!("{error}")
        };
        if FORMATS.contains(&feature) {
            assert!(matches!(error, gdac::Error::Read { .. }), "{error}");
        } else {
            assert!(matches!(error, gdac::Error::DisabledFormat { .. }));
            assert!(error.to_string().contains(&format!("`{feature}` feature")));
        }
    }
    let error = load("missing.toml");
    assert!(matches!(
        error,
        ConfigError::Load(gdac::Error::UnsupportedFormat { .. })
    ));
    assert!(error.to_string().contains("missing.toml"), "{error}");
    for format in FORMATS {
        assert!(error.to_string().contains(&format!(".{format}")));
    }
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
    for format in FORMATS {
        let path = fixture("invalid_bounds", format);
        let window = Window::builder()
            .file(&path)
            .args(["window", "--start", "1"])
            .env([] as [(&str, &str); 0])
            .try_parse()?;
        assert_eq!((window.start, window.end), (1, 3));

        let error = Window::builder()
            .file(&path)
            .args(["window"])
            .env([] as [(&str, &str); 0])
            .try_parse()
            .unwrap_err();
        assert!(matches!(error, ConfigError::Arguments(_)));
        assert!(error.to_string().contains("start must precede end"));
        assert!(gdac::from_file::<Window>(path).is_err());
    }
    Ok(())
}
