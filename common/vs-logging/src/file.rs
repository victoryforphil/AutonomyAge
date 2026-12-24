use std::env;
use std::fs::{self, OpenOptions};
use std::path::{self, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{ensure, Context, Result};
use tracing_appender::non_blocking::{NonBlocking, NonBlockingBuilder, WorkerGuard};
use tracing_subscriber::{fmt, Layer};
use vs_dir::{DirConfig, DirLocator};

use crate::config::LogFormat;
use crate::init::OutputLayer;

/// How to open an exact log file.
#[derive(Clone, Copy, Debug)]
pub enum FileMode {
    /// Preserve existing content and append new records.
    Append,
    /// Start with an empty file each time.
    Truncate,
}

/// Where to write log records.
#[derive(Clone, Copy, Debug)]
pub enum FileOutput<'a> {
    /// Use `VS_LOG` or create a per-process file under the standard `.vs/logs`.
    Default(&'a str),
    /// Write to an explicit path without reading `VS_LOG`.
    Exact {
        /// A file path, relative to the current directory if needed.
        path: &'a Path,
        /// How to handle an existing file.
        mode: FileMode,
    },
    /// Append to a file named `stem-seconds-millis.ext` in a caller-supplied directory.
    Timestamped {
        /// Directory for the log, created if missing.
        directory: &'a Path,
        /// Base filename, such as `worker.log`.
        file_name: &'a str,
    },
}

/// Keeps the file writer alive and flushes queued events on drop.
#[must_use = "hold the logging guard until the application exits"]
pub struct LoggingGuard {
    path: PathBuf,
    _worker: WorkerGuard,
}

impl LoggingGuard {
    /// The file written by this process.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

pub(crate) fn open_log(output: FileOutput<'_>) -> Result<(NonBlocking, LoggingGuard)> {
    let mut options = OpenOptions::new();
    let path = match output {
        FileOutput::Default(app_name) => default_path(app_name, &mut options)?,
        FileOutput::Exact { path, mode } => {
            match mode {
                FileMode::Append => options.create(true).append(true),
                FileMode::Truncate => options.create(true).write(true).truncate(true),
            };
            path.to_path_buf()
        }
        FileOutput::Timestamped {
            directory,
            file_name,
        } => {
            options.create(true).append(true);
            directory.join(timestamped_name(file_name)?)
        }
    };
    let path = path::absolute(path).context("resolving log file path")?;
    let parent = path.parent().context("log path must name a file")?;
    fs::create_dir_all(parent)
        .with_context(|| format!("creating log directory {}", parent.display()))?;
    let file = options
        .open(&path)
        .with_context(|| format!("opening log file {}", path.display()))?;
    let (writer, worker) = NonBlockingBuilder::default().lossy(false).finish(file);
    Ok((
        writer,
        LoggingGuard {
            path,
            _worker: worker,
        },
    ))
}

fn default_path(app_name: &str, options: &mut OpenOptions) -> Result<PathBuf> {
    options.append(true);
    if let Some(path) = env::var_os("VS_LOG").filter(|path| !path.is_empty()) {
        options.create(true);
        return Ok(PathBuf::from(path));
    }

    ensure!(
        !app_name.is_empty()
            && app_name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')),
        "invalid log filename prefix {app_name:?}"
    );
    let locator = DirLocator::new(
        DirConfig::new(".vs").with_env("VS_DIR_BASE"),
        Path::new("."),
    )?;
    let logs = locator.logs_dir()?;
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .context("timestamping log file")?
        .as_millis();
    options.create_new(true);
    Ok(logs.join(format!("{app_name}-{timestamp}-{}.log", std::process::id())))
}

fn timestamped_name(file_name: &str) -> Result<String> {
    let file_name = Path::new(file_name);
    let stem = file_name
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("app");
    let extension = file_name
        .extension()
        .and_then(|value| value.to_str())
        .filter(|value| !value.is_empty())
        .unwrap_or("log");
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .context("timestamping log file")?;
    Ok(format!(
        "{stem}-{}-{:03}.{extension}",
        now.as_secs(),
        now.subsec_millis()
    ))
}

pub(crate) fn file_layer(writer: NonBlocking, format: LogFormat) -> OutputLayer {
    let layer = fmt::layer().with_writer(writer).with_ansi(false);
    match format {
        LogFormat::Standard => layer
            .with_file(true)
            .with_line_number(true)
            .with_thread_ids(true)
            .with_thread_names(true)
            .boxed(),
        LogFormat::Compact => layer.with_target(false).compact().boxed(),
        LogFormat::CompactWithoutTime => layer.with_target(false).without_time().compact().boxed(),
    }
}
