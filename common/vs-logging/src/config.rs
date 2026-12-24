use std::env;

use tracing_subscriber::EnvFilter;

pub(crate) const DEFAULT_FILTER: &str = "info";

#[cfg(feature = "file")]
/// Settings for one application's process-wide logger.
#[derive(Clone, Copy, Debug)]
pub struct LogArgs<'a> {
    /// Log filename prefix. Use ASCII letters, digits, hyphens, or underscores.
    pub app_name: &'a str,
    /// A tracing filter used when neither environment override is valid.
    pub default_filter: &'a str,
    /// Disable console logging when the application owns the terminal screen.
    pub stdout_enabled: bool,
}

#[cfg(feature = "file")]
impl<'a> LogArgs<'a> {
    /// Log to both the console and a file at `info` level by default.
    pub fn new(app_name: &'a str) -> Self {
        Self {
            app_name,
            default_filter: DEFAULT_FILTER,
            stdout_enabled: true,
        }
    }
}

/// Process-wide console destination.
#[derive(Clone, Copy, Debug, Default)]
pub enum Console {
    /// Write to standard output.
    #[default]
    Stdout,
    /// Write to standard error, leaving stdout available for program output.
    Stderr,
    /// Omit the console layer when writing to a file.
    Disabled,
}

/// Where to read tracing filter directives.
#[derive(Clone, Copy, Debug)]
pub enum LogFilter<'a> {
    /// Use `RUST_LOG`, then `VS_LOG_LEVEL`, then the supplied default.
    Environment(&'a str),
    /// Use `RUST_LOG`, then the supplied default.
    RustLog(&'a str),
    /// Use caller-provided directives without reading environment overrides.
    Explicit(&'a str),
}

impl LogFilter<'_> {
    pub(crate) fn resolve(self) -> EnvFilter {
        let (variables, fallback): (&[&str], _) = match self {
            Self::Environment(fallback) => (&[EnvFilter::DEFAULT_ENV, "VS_LOG_LEVEL"], fallback),
            Self::RustLog(fallback) => (&[EnvFilter::DEFAULT_ENV], fallback),
            Self::Explicit(fallback) => (&[], fallback),
        };

        variables
            .iter()
            .filter_map(|name| env::var(name).ok())
            .find_map(|filter| parse_filter(&filter))
            .or_else(|| parse_filter(fallback))
            .unwrap_or_else(|| EnvFilter::new(DEFAULT_FILTER))
    }
}

/// Event layout for the configured output layers.
#[derive(Clone, Copy, Debug, Default)]
pub enum LogFormat {
    /// Human-readable console events and detailed file records.
    #[default]
    Standard,
    /// Compact tracing output with a timestamp and no target.
    Compact,
    /// Compact tracing output with no timestamp or target.
    CompactWithoutTime,
}

/// Shared configuration for console-only and console-plus-file logging.
#[derive(Clone, Copy, Debug)]
pub struct LogSettings<'a> {
    /// Which console stream to use, if any.
    pub console: Console,
    /// Filter sources, in priority order.
    pub filter: LogFilter<'a>,
    /// Event layout for the active outputs.
    pub format: LogFormat,
}

impl Default for LogSettings<'_> {
    fn default() -> Self {
        Self {
            console: Console::Stdout,
            filter: LogFilter::Environment(DEFAULT_FILTER),
            format: LogFormat::Standard,
        }
    }
}

fn parse_filter(filter: &str) -> Option<EnvFilter> {
    let filter = filter.trim();
    if filter.is_empty() {
        return None;
    }
    EnvFilter::try_new(filter).ok()
}
