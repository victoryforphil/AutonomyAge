# vs-logging

Install one process-wide `tracing` subscriber with console output and a file log.

```sh
cargo add vs-logging tracing
```

```rust,no_run
# #[cfg(not(feature = "file"))]
# fn main() {}
# #[cfg(feature = "file")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use vs_logging::{init_logging, LogArgs};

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

## Console-only and custom file output

Use `init_console` for services whose launcher captures logs, or when stdout
is reserved for machine-readable output.

```rust,no_run
use vs_logging::{init_console, Console, LogSettings};

fn main() -> anyhow::Result<()> {
    init_console(LogSettings {
        console: Console::Stderr,
        ..LogSettings::default()
    })?;
    tracing::info!("listening");
    Ok(())
}
```

With `file` enabled, `init_logging_with` accepts an explicit append or truncate
path, or a timestamped file in a caller-provided directory. Explicit locations
ignore `VS_LOG`.
Set `Console::Disabled` for file-only logging. `LogFormat::Compact` preserves
the conventional tracing layout without targets. `LogFilter::RustLog` skips
`VS_LOG_LEVEL`, while `LogFilter::Explicit` uses the app-supplied filter only.
Hold the returned guard until logging is finished.

## Cargo features

| Feature | Default | Behavior and dependencies |
| --- | --- | --- |
| `file` | Yes | Guarded file output and `.vs/logs` discovery via optional `tracing-appender` and `vs-dir`. |
| `log` | Yes | Forwards `log` facade events through optional `tracing-log`. |

Use `default-features = false` for console logging with the `tracing` facade.
List `features = ["file"]` to add file output without the bridge.
