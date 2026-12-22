use std::path::{Path, PathBuf};

use conf::Conf;
use gdac::LuaDocument;
use serde::Deserialize;

#[derive(Conf, Deserialize, Debug)]
#[conf(serde)]
pub struct Server {
    #[conf(long, env = "APP_HOST")]
    host: String,
    #[conf(long, env = "APP_PORT", serde(rename = "port"))]
    #[serde(rename = "port")]
    listen_port: u16,
    #[conf(long, env = "APP_TLS")]
    #[serde(default = "default_tls")]
    tls: bool,
}

fn default_tls() -> bool {
    true
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("examples")
        .join(name)
}

#[test]
fn conf_resolves_cli_env_and_lua_with_its_own_defaults() -> Result<(), Box<dyn std::error::Error>> {
    let path = fixture("server.lua");
    let document = LuaDocument::from_file(&path)?;
    let native: Server = gdac::from_file(path)?;
    let from_lua = Server::conf_builder()
        .doc(document.name(), document.deserializer())
        .args(["server"])
        .env([] as [(&str, &str); 0])
        .try_parse()?;
    assert_eq!(from_lua.host, native.host);
    assert_eq!(from_lua.listen_port, 8080);
    assert!(native.tls);
    assert!(!from_lua.tls);

    let layered = Server::conf_builder()
        .doc(document.name(), document.deserializer())
        .args(["server", "--listen-port", "9100"])
        .env([("APP_PORT", "9000"), ("APP_HOST", "localhost")])
        .try_parse()?;
    assert_eq!(layered.listen_port, 9100);
    assert_eq!(layered.host, "localhost");
    Ok(())
}

#[derive(Conf, Deserialize, Debug)]
#[conf(serde)]
#[serde(try_from = "Bounds")]
pub struct Window {
    #[conf(long)]
    start: u16,
    #[conf(long)]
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
fn conf_seed_does_not_run_serde_struct_validation() -> Result<(), Box<dyn std::error::Error>> {
    let path = fixture("validation_invalid.lua");
    let document = LuaDocument::from_file(&path)?;
    let native = gdac::from_file::<Window>(path).unwrap_err();
    assert!(native.to_string().contains("start must precede end"));
    let config = Window::conf_builder()
        .doc(document.name(), document.deserializer())
        .args(["window"])
        .env([] as [(&str, &str); 0])
        .try_parse()?;
    assert_eq!((config.start, config.end), (12, 3));
    Ok(())
}
