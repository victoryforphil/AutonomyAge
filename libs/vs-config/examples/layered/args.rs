use std::collections::BTreeMap;

use vs_config::mlua::{UserData, UserDataFields};

/// Run a demo server.
#[vs_config::config(env_prefix = "APP_", defaults, validate = Self::check)]
#[derive(Debug)]
#[serde(deny_unknown_fields)]
pub struct ServerConfig {
    #[vs_config::field(nested)]
    pub listen: ListenConfig,

    #[vs_config::field(nested)]
    pub workers: WorkersConfig,

    /// Labels attached to every event
    #[vs_config::field(long = "tag")]
    pub tags: Vec<String>,

    /// Upstream addresses by name
    #[vs_config::field(file_only)]
    pub upstreams: BTreeMap<String, String>,
}

#[vs_config::config(defaults)]
#[derive(Debug)]
#[serde(deny_unknown_fields)]
pub struct ListenConfig {
    /// Address to bind to
    pub host: String,

    /// Port to listen on
    #[vs_config::field(short)]
    pub port: u16,
}

#[vs_config::config(defaults, validate = Self::check)]
#[derive(Debug)]
#[serde(deny_unknown_fields)]
pub struct WorkersConfig {
    /// Workers kept running while idle
    pub min: u32,

    /// Workers allowed under load
    pub max: u32,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            listen: ListenConfig::default(),
            workers: WorkersConfig::default(),
            tags: vec!["demo".to_owned()],
            upstreams: BTreeMap::new(),
        }
    }
}

impl Default for ListenConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_owned(),
            port: 8000,
        }
    }
}

impl Default for WorkersConfig {
    fn default() -> Self {
        Self { min: 1, max: 8 }
    }
}

impl ServerConfig {
    fn check(&self) -> Result<(), String> {
        match self.tags.iter().any(|tag| tag.is_empty()) {
            true => Err("tags must not be empty".to_owned()),
            false => Ok(()),
        }
    }
}

impl WorkersConfig {
    fn check(&self) -> Result<(), String> {
        if (1..=self.max).contains(&self.min) {
            return Ok(());
        }
        Err(format!(
            "expected 1 <= min <= max, got min {} and max {}",
            self.min, self.max
        ))
    }
}

/// Lets a Lua file compute settings from the Rust defaults.
impl UserData for ListenConfig {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_field_method_get("host", |_, listen| Ok(listen.host.clone()));
        fields.add_field_method_get("port", |_, listen| Ok(listen.port));
    }
}
