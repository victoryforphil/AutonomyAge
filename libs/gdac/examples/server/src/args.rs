/// Read server settings from flags, environment variables, and config files.
#[gdac::config(env_prefix = "APP_")]
pub struct ServerConfig {
    #[gdac::field(conf(flatten, prefix = "listen"))]
    pub listen: ListenConfig,
    #[gdac::field(conf(flatten, prefix = "workers"))]
    pub workers: WorkersConfig,
}

#[gdac::config(env_prefix = "")]
pub struct ListenConfig {
    /// Address to listen on.
    #[conf(long, env, default_value = "127.0.0.1")]
    pub host: String,
    /// TCP port to listen on.
    #[conf(long, env, default_value = "8000")]
    pub port: u16,
}

#[gdac::config(env_prefix = "")]
#[conf(validation_predicate = WorkersConfig::validate)]
pub struct WorkersConfig {
    /// Minimum workers, between 1 and the configured maximum.
    #[conf(long, env, default_value = "1")]
    pub min: u8,
    /// Maximum workers, between 1 and 64.
    #[conf(long, env, default_value = "8")]
    pub max: u8,
}

impl WorkersConfig {
    fn validate(&self) -> Result<(), &'static str> {
        if !(1..=64).contains(&self.max) || !(1..=self.max).contains(&self.min) {
            return Err("expected 1 <= workers.min <= workers.max <= 64");
        }
        Ok(())
    }
}
