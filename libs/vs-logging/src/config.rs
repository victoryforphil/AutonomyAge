use std::env;

use tracing_subscriber::EnvFilter;

pub(crate) const DEFAULT_FILTER: &str = "info";

/// Settings for one application's process-wide logger.
#[derive(Clone, Copy, Debug)]
pub struct InitOptions<'a> {
    /// Log filename prefix. Use ASCII letters, digits, hyphens, or underscores.
    pub app_name: &'a str,
    /// A tracing filter used when neither environment override is valid.
    pub default_filter: &'a str,
    /// Disable console logging when the application owns the terminal screen.
    pub stdout_enabled: bool,
}

impl<'a> InitOptions<'a> {
    /// Log to both the console and a file at `info` level by default.
    pub fn new(app_name: &'a str) -> Self {
        Self {
            app_name,
            default_filter: DEFAULT_FILTER,
            stdout_enabled: true,
        }
    }
}

pub(crate) fn env_filter(default_filter: &str) -> EnvFilter {
    [EnvFilter::DEFAULT_ENV, "VS_LOG_LEVEL"]
        .into_iter()
        .filter_map(|name| env::var(name).ok())
        .find_map(|filter| parse_filter(&filter))
        .or_else(|| parse_filter(default_filter))
        .unwrap_or_else(|| EnvFilter::new(DEFAULT_FILTER))
}

fn parse_filter(filter: &str) -> Option<EnvFilter> {
    let filter = filter.trim();
    if filter.is_empty() {
        return None;
    }
    EnvFilter::try_new(filter).ok()
}
