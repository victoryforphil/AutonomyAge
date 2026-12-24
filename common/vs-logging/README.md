# vs-logging

Install one process-wide `tracing` subscriber with console output and a file log.

```sh
cargo add vs-logging tracing
```

```rust,no_run
use vs_logging::{init_logging, LogArgs};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let logging = init_logging(LogArgs::new("my-app"))?;
    tracing::info!(path = %logging.path().display(), "started");
    Ok(())
}
```

Initialize logging once, before installing another global subscriber or logger.
Keep `LoggingGuard` in the entrypoint until logging is finished. Dropping it
flushes pending file events. Use `LogArgs::stdout_enabled = false` for file-only
logging and `init_logging_test()` for console-only output captured by Rust tests.

## Environment

| Setting | Behavior |
| --- | --- |
| `RUST_LOG` | First choice for the tracing filter. |
| `VS_LOG_LEVEL` | Used when `RUST_LOG` is empty or invalid. |
| `VS_LOG` | Exact file to append to. Relative paths resolve against the process working directory. Parent directories are created on demand. |
| `VS_DIR_BASE` | Base override for the default `.vs/logs` directory resolved by `vs-dir`. |
| `NO_COLOR` | Disables console color when set. |

If both environment filters are empty or invalid, logging uses
`LogArgs::default_filter`, then falls back to `info`. By default each process
creates a timestamped log file under `.vs/logs`. Use ASCII letters, digits,
hyphens, or underscores for the application name.

The default `log` feature forwards events from the `log` facade to `tracing`.
Set `default-features = false` to build without that bridge.
