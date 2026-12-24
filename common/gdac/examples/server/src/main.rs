mod args;

use std::env;

use gdac::Config;

use args::ServerConfig;

fn main() {
    let config_files = env::var_os("APP_CONFIG_FILES").filter(|paths| !paths.is_empty());
    let files = config_files
        .as_deref()
        .into_iter()
        .flat_map(env::split_paths);
    let settings = ServerConfig::builder().files(files).parse();
    println!(
        "{}:{} workers={}..={}",
        settings.listen.host, settings.listen.port, settings.workers.min, settings.workers.max
    );
}
