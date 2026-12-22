use std::{
    collections::HashMap,
    env,
    ffi::{OsStr, OsString},
};

use gdac::Config;

/// Read server settings from flags, environment variables, and config files.
#[gdac::config(env_prefix = "APP_")]
pub struct Server {
    #[conf(flatten, prefix = "listen")]
    listen: Listen,
    #[conf(flatten, prefix = "workers")]
    workers: Workers,
}

#[gdac::config(env_prefix = "")]
pub struct Listen {
    /// Address to listen on.
    #[conf(long, env, default_value = "127.0.0.1")]
    host: String,
    /// TCP port to listen on.
    #[conf(long, env, default_value = "8000")]
    port: u16,
}

#[gdac::config(env_prefix = "")]
#[conf(validation_predicate = Workers::validate)]
pub struct Workers {
    /// Minimum workers, between 1 and the configured maximum.
    #[conf(long, env, default_value = "1")]
    min: u8,
    /// Maximum workers, between 1 and 64.
    #[conf(long, env, default_value = "8")]
    max: u8,
}

impl Workers {
    fn validate(&self) -> Result<(), &'static str> {
        if !(1..=64).contains(&self.max) || !(1..=self.max).contains(&self.min) {
            return Err("expected 1 <= workers.min <= workers.max <= 64");
        }
        Ok(())
    }
}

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
    let settings = Server::builder().files(files).env(vars).parse();
    println!(
        "{}:{} workers={}..={}",
        settings.listen.host, settings.listen.port, settings.workers.min, settings.workers.max
    );
    Ok(())
}
