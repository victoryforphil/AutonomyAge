//! Merge YAML, JSON, and Lua files, then environment variables and flags.
//!
//! cargo run -p vs-config --example layered --all-features -- --help
//! APP_WORKERS_MAX=20 cargo run -p vs-config --example layered --all-features -- -p 9000

mod args;

use std::path::Path;

use args::{ListenConfig, ServerConfig};
use vs_config::Loader;

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/layered");
    let config: ServerConfig = Loader::new()
        .files(["global.yaml", "project.json", "local.lua"].map(|name| dir.join(name)))
        .lua_setup(|lua| lua.globals().set("defaults", ListenConfig::default()))
        .load();

    println!("listen    {}:{}", config.listen.host, config.listen.port);
    println!("workers   {}..={}", config.workers.min, config.workers.max);
    println!("tags      {}", config.tags.join(", "));
    println!("upstreams {:?}", config.upstreams);
}
