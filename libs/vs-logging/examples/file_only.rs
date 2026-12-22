use anyhow::Result;
use tracing::info;
use vs_logging::{init_logging, LogArgs};

fn main() -> Result<()> {
    let mut options = LogArgs::new("file-only-example");
    options.stdout_enabled = false;
    let logging = init_logging(options)?;

    // A TUI can show this path in its own UI without logging to the screen.
    eprintln!("Logging to {}", logging.path().display());
    info!("This event appears only in the file");
    Ok(())
}
