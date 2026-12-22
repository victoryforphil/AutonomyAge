use std::{env, path::PathBuf};

use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Server {
    host: String,
    port: u16,
    #[serde(default)]
    tls: bool,
}

fn main() -> gdac::Result<()> {
    let path = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/server.lua"));
    let server: Server = gdac::from_file(path)?;
    let scheme = if server.tls { "https" } else { "http" };
    println!("{scheme}://{}:{}", server.host, server.port);
    Ok(())
}
