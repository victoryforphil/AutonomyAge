mod args;

use std::{
    collections::HashMap,
    env,
    ffi::{OsStr, OsString},
};

use gdac::Config;

use args::ServerConfig;

fn environment() -> dotenvy::Result<HashMap<OsString, OsString>> {
    let mut vars = HashMap::new();
    if let Some(path) = env::var_os("APP_ENV_FILE") {
        for entry in dotenvy::from_path_iter(path)? {
            let (key, value) = entry?;
            vars.insert(key.into(), value.into());
        }
    }
    vars.extend(env::vars_os());
    Ok(vars)
}

fn main() -> dotenvy::Result<()> {
    let vars = environment()?;
    let files = vars
        .get(OsStr::new("APP_CONFIG_FILES"))
        .filter(|paths| !paths.is_empty())
        .into_iter()
        .flat_map(env::split_paths);
    let settings = ServerConfig::builder().files(files).env(vars).parse();
    println!(
        "{}:{} workers={}..={}",
        settings.listen.host, settings.listen.port, settings.workers.min, settings.workers.max
    );
    Ok(())
}
