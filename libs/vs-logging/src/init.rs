use std::env;
use std::io::{self, IsTerminal};
use std::sync::LazyLock;

use anyhow::{anyhow, Context, Result};
use tracing::Subscriber;
use tracing_subscriber::{fmt, layer::SubscriberExt, registry};

use crate::config::{env_filter, InitOptions};
use crate::file::{open_log, LoggingGuard};
use crate::pretty::PrettyFormat;

/// Install process-wide logging. Call once, before other subscriber or logger setup.
/// Hold the returned guard in the entrypoint until all logging is finished.
pub fn init_logging(options: InitOptions<'_>) -> Result<LoggingGuard> {
    let (writer, guard) = open_log(options.app_name)?;
    let stdout = options.stdout_enabled.then(|| {
        fmt::layer()
            .event_format(PrettyFormat)
            .with_ansi(io::stdout().is_terminal() && env::var_os("NO_COLOR").is_none())
    });
    let file = fmt::layer()
        .with_target(true)
        .with_file(true)
        .with_line_number(true)
        .with_thread_ids(true)
        .with_thread_names(true)
        .with_ansi(false)
        .with_writer(writer);

    install(
        registry()
            .with(env_filter(options.default_filter))
            .with(stdout)
            .with(file),
    )?;
    Ok(guard)
}

/// Install console-only logging with libtest capture. Safe to call repeatedly
/// or concurrently from tests, but not alongside another global initializer.
pub fn init_logging_test() -> Result<()> {
    static INIT: LazyLock<Result<()>> = LazyLock::new(|| {
        let subscriber = registry().with(env_filter("info")).with(
            fmt::layer()
                .event_format(PrettyFormat)
                .with_ansi(false)
                .with_test_writer(),
        );
        install(subscriber)
    });
    INIT.as_ref()
        .map(|_| ())
        .map_err(|error| anyhow!("{error:#}"))
}

fn install(subscriber: impl Subscriber + Send + Sync + 'static) -> Result<()> {
    // Install the bridge first so a conflict cannot leave a subscriber referencing
    // a file worker whose guard is about to be dropped.
    #[cfg(feature = "log")]
    tracing_log::LogTracer::init().context("installing the log-to-tracing bridge")?;

    tracing::subscriber::set_global_default(subscriber).context("installing the tracing subscriber")
}
