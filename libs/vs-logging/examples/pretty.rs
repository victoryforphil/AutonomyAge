use anyhow::Result;
use tracing::{debug, error, info, info_span};
use vs_logging::{init_logging, InitOptions};

fn main() -> Result<()> {
    let logging = init_logging(InitOptions::new("pretty-example"))?;
    info!(path = %logging.path().display(), "Logging to file");

    let session = info_span!("session", id = 42);
    let _session = session.enter();
    info!(peer = "127.0.0.1", "Client connected");
    debug!(queue_depth = 3, "Queued a status update");
    error!(
        hint = "Check the service address",
        "No response from the service\nThe request timed out"
    );

    #[cfg(feature = "log")]
    log::info!("Message from a dependency using log");

    Ok(())
}
