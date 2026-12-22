use std::env;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{ensure, Context, Result};
use tracing_appender::non_blocking::{NonBlocking, NonBlockingBuilder, WorkerGuard};
use vs_dir::{DirConfig, DirLocator};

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

pub(crate) fn open_log(app_name: &str) -> Result<(NonBlocking, LoggingGuard)> {
    let override_path = env::var_os("VS_LOG").filter(|path| !path.is_empty());
    let mut options = OpenOptions::new();
    options.append(true);

    let path = if let Some(path) = override_path {
        let path = PathBuf::from(path);
        let path = if path.is_absolute() {
            path
        } else {
            env::current_dir()
                .context("resolving relative VS_LOG path")?
                .join(path)
        };
        let parent = path.parent().context("VS_LOG must name a file")?;
        fs::create_dir_all(parent)
            .with_context(|| format!("creating log directory {}", parent.display()))?;
        options.create(true);
        path
    } else {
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
        logs.join(format!("{app_name}-{timestamp}-{}.log", std::process::id()))
    };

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
