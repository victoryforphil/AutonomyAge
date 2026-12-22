use std::{env, path::PathBuf};

use conf::Conf;
use gdac::LuaDocument;

/// Start a service with `conf` handling the CLI and environment layers.
#[derive(Conf)]
#[conf(serde)]
pub struct Server {
    /// Address to listen on.
    #[conf(long, env = "APP_HOST")]
    host: String,
    /// TCP port to listen on.
    #[conf(long, env = "APP_PORT")]
    port: u16,
    /// Enable TLS.
    #[conf(long, env = "APP_TLS")]
    tls: bool,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = match env::var_os("APP_CONFIG").filter(|path| !path.is_empty()) {
        Some(path) => PathBuf::from(path),
        None => gdac::default_config_path()?,
    };
    let document = LuaDocument::from_file(path)?;
    let config = Server::conf_builder()
        .doc(document.name(), document.deserializer())
        .parse();
    let protocol = if config.tls { "https" } else { "http" };
    println!("{protocol}://{}:{}", config.host, config.port);
    Ok(())
}
