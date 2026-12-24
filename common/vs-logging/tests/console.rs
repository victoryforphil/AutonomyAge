use std::env;
use std::process::Command;

use tracing::{debug, info};
use vs_logging::{init_console, Console, LogFilter, LogFormat, LogSettings};

#[test]
fn console_stderr_without_file() {
    const CHILD: &str = "VS_LOGGING_CONSOLE_CHILD";
    if env::var_os(CHILD).is_some() {
        init_console(LogSettings {
            console: Console::Stderr,
            filter: LogFilter::Explicit("info"),
            format: LogFormat::CompactWithoutTime,
        })
        .unwrap();
        println!("program output");
        info!(target: "probe::target", port = 8787, "listening");
        debug!("filtered event");
        return;
    }

    let path = env::temp_dir()
        .join(format!("vs-logging-console-{}", std::process::id()))
        .join("log.txt");
    let output = Command::new(env::current_exe().unwrap())
        .args(["--exact", "console_stderr_without_file", "--nocapture"])
        .env(CHILD, "1")
        .env("RUST_LOG", "off")
        .env("VS_LOG", &path)
        .env("NO_COLOR", "1")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stdout.contains("program output") && !stdout.contains("listening"),
        "{stdout}"
    );
    assert_eq!(stderr, " INFO listening port=8787\n");
    assert!(!path.exists());
}
