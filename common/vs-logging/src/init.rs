use std::env;
use std::io::{self, IsTerminal};
use std::sync::LazyLock;

use anyhow::{anyhow, Context, Result};
use tracing::Subscriber;
use tracing_subscriber::fmt::writer::BoxMakeWriter;
use tracing_subscriber::{fmt, layer::SubscriberExt, registry, Layer, Registry};

#[cfg(feature = "file")]
use crate::config::LogArgs;
use crate::config::{Console, LogFilter, LogFormat, LogSettings, DEFAULT_FILTER};
#[cfg(feature = "file")]
use crate::file::{file_layer, open_log, FileOutput, LoggingGuard};
use crate::pretty::PrettyFormat;

pub(crate) type OutputLayer = Box<dyn Layer<Registry> + Send + Sync>;

/// Install process-wide logging with the standard console and file behavior.
/// Hold the returned guard in the entrypoint until all logging is finished.
#[cfg(feature = "file")]
pub fn init_logging(options: LogArgs<'_>) -> Result<LoggingGuard> {
    let settings = LogSettings {
        console: if options.stdout_enabled {
            Console::Stdout
        } else {
            Console::Disabled
        },
        filter: LogFilter::Environment(options.default_filter),
        format: LogFormat::Standard,
    };
    init_logging_with(settings, FileOutput::Default(options.app_name))
}

/// Install process-wide logging on the selected console stream without opening a file.
pub fn init_console(settings: LogSettings<'_>) -> Result<()> {
    let console = console_layer(settings)
        .ok_or_else(|| anyhow!("console-only logging requires stdout or stderr"))?;
    install(registry().with(console).with(settings.filter.resolve()))
}

/// Install process-wide logging with a file and optional console output.
/// Call once and hold the guard until all logging is finished.
#[cfg(feature = "file")]
pub fn init_logging_with(
    settings: LogSettings<'_>,
    output: FileOutput<'_>,
) -> Result<LoggingGuard> {
    let (writer, guard) = open_log(output)?;
    let mut layers = vec![file_layer(writer, settings.format)];
    layers.extend(console_layer(settings));
    install(registry().with(layers).with(settings.filter.resolve()))?;
    Ok(guard)
}

fn console_layer(settings: LogSettings<'_>) -> Option<OutputLayer> {
    let (writer, is_terminal) = match settings.console {
        Console::Stdout => (BoxMakeWriter::new(io::stdout), io::stdout().is_terminal()),
        Console::Stderr => (BoxMakeWriter::new(io::stderr), io::stderr().is_terminal()),
        Console::Disabled => return None,
    };
    let layer = fmt::layer()
        .with_writer(writer)
        .with_ansi(is_terminal && env::var_os("NO_COLOR").is_none());
    Some(match settings.format {
        LogFormat::Standard => layer.event_format(PrettyFormat).boxed(),
        LogFormat::Compact => layer.with_target(false).compact().boxed(),
        LogFormat::CompactWithoutTime => layer.with_target(false).without_time().compact().boxed(),
    })
}

/// Install console-only logging with libtest capture. Safe to call repeatedly
/// or concurrently from tests, but not alongside another global initializer.
pub fn init_logging_test() -> Result<()> {
    static INIT: LazyLock<Result<()>> = LazyLock::new(|| {
        let subscriber = registry()
            .with(LogFilter::Environment(DEFAULT_FILTER).resolve())
            .with(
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
