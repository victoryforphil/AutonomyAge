use std::path::Path;

use gdac::{mlua::UserData, Config};

/// Start a service using a Lua file, environment variables, and CLI overrides.
#[gdac::config(env_prefix = "APP_")]
struct Server {
    /// Address to listen on.
    host: String,
    /// TCP port to listen on.
    port: u16,
    /// Enable TLS. Use --tls=false to override a Lua true value.
    #[serde(default)]
    tls: bool,
}

struct Defaults {
    port: u16,
}

impl UserData for Defaults {
    fn add_methods<M: gdac::mlua::UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("port", |_, defaults, ()| Ok(defaults.port));
    }
}

fn main() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/layered.lua");
    let config = Server::builder()
        .lua_file(path)
        .setup(|lua| lua.globals().set("defaults", Defaults { port: 8080 }))
        .parse();
    let protocol = if config.tls { "https" } else { "http" };
    println!("{protocol}://{}:{}", config.host, config.port);
}
