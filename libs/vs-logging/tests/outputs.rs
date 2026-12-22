use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{self, Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

use tracing::{debug, error, info, info_span, trace};
use vs_logging::{init_logging, init_logging_test, InitOptions};

const SCENARIO: &str = "VS_LOGGING_TEST_SCENARIO";

#[test]
fn console_and_file_outputs() {
    if let Ok(scenario) = env::var(SCENARIO) {
        run_in_child(&scenario);
        return;
    }

    let scratch = Scratch::new();
    let root = &scratch.0;
    let stdout = run(
        root,
        "console",
        &[
            ("VS_DIR_BASE", "runtime"),
            ("VS_LOG", ""),
            ("VS_LOG_LEVEL", "error"),
            ("RUST_LOG", "warn,probe=debug,legacy=info"),
        ],
    );
    assert!(stdout.contains("[INFO "), "{stdout}");
    assert!(
        stdout.contains("request") && stdout.contains("peer=loopback"),
        "{stdout}"
    );
    assert!(
        stdout.contains("render details") && stdout.contains("check connection"),
        "{stdout}"
    );
    let logs = root.join("runtime/.vs/logs");
    let path = fs::read_dir(logs).unwrap().next().unwrap().unwrap().path();
    let name = path.file_name().unwrap().to_str().unwrap();
    assert!(
        name.starts_with("probe-") && name.ends_with(".log"),
        "{name}"
    );
    let file = fs::read_to_string(path).unwrap();
    assert!(
        file.contains("probe") && file.contains("outputs.rs:"),
        "{file}"
    );
    for output in [&stdout, &file] {
        assert!(
            output.contains("debug visible") && output.contains("last event"),
            "{output}"
        );
        assert!(
            !output.contains("trace hidden") && !output.contains("unmatched info"),
            "{output}"
        );
        assert!(!output.contains('\x1b'), "{output:?}");
        #[cfg(feature = "log")]
        assert!(
            output.contains("legacy") && output.contains("bridged event"),
            "{output}"
        );
    }

    let path = root.join("exact.log");
    fs::write(&path, "existing content\n").unwrap();
    let stdout = run(
        root,
        "file-only",
        &[
            ("VS_LOG", "exact.log"),
            ("RUST_LOG", "  "),
            ("VS_LOG_LEVEL", "error"),
        ],
    );
    assert!(!stdout.contains("last event"), "{stdout}");
    let file = fs::read_to_string(path).unwrap();
    assert!(
        file.starts_with("existing content\n") && file.contains("last event"),
        "{file}"
    );
    assert!(!file.contains("debug visible"), "{file}");

    run(
        root,
        "file-only",
        &[
            ("VS_LOG", "nested/logs/override.log"),
            ("RUST_LOG", "probe=invalid-level"),
            ("VS_LOG_LEVEL", ""),
        ],
    );
    let file = fs::read_to_string(root.join("nested/logs/override.log")).unwrap();
    assert!(file.contains("debug visible"), "{file}");

    let output = run(root, "test-capture", &[("VS_LOG", "unwanted/test.log")]);
    assert!(output.contains("test event"), "{output}");
    assert!(!root.join("unwanted").exists());

    let error = run(root, "fail-open", &[("VS_LOG", "runtime")]);
    assert!(
        error.contains("opening log file") && error.contains("runtime"),
        "{error}"
    );
}

fn run_in_child(scenario: &str) {
    if scenario == "test-capture" {
        std::thread::scope(|scope| {
            scope.spawn(|| init_logging_test().unwrap());
            scope.spawn(|| init_logging_test().unwrap());
        });
        init_logging_test().unwrap();
        info!("test event");
        return;
    }

    let mut options = InitOptions::new("probe");
    options.stdout_enabled = scenario == "console";
    options.default_filter = "debug";
    let logging = init_logging(options);
    if scenario == "fail-open" {
        let Err(error) = logging else {
            panic!("opened a directory as a log file")
        };
        println!("{error:#}");
        return;
    }

    let _logging = logging.unwrap();
    {
        let request = info_span!(target: "probe", "request");
        let _span = request.enter();
        info!(target: "probe", peer = "loopback", "connected");
        error!(target: "probe", hint = "check connection", "render details\ntimeout");
    }
    debug!(target: "probe", "debug visible");
    trace!(target: "probe", "trace hidden");
    info!(target: "outside", "unmatched info");
    #[cfg(feature = "log")]
    log::info!(target: "legacy", "bridged event");
    error!(target: "probe", "last event");
}

fn run(cwd: &Path, scenario: &str, vars: &[(&str, &str)]) -> String {
    let Output {
        status,
        stdout,
        stderr,
    } = Command::new(env::current_exe().unwrap())
        .args(["--exact", "console_and_file_outputs", "--nocapture"])
        .current_dir(cwd)
        .env_remove("RUST_LOG")
        .env_remove("VS_LOG")
        .env_remove("VS_LOG_LEVEL")
        .env("VS_DIR_BASE", "runtime")
        .env("NO_COLOR", "1")
        .env(SCENARIO, scenario)
        .envs(vars.iter().copied())
        .output()
        .unwrap();
    let stdout = String::from_utf8(stdout).unwrap();
    assert!(
        status.success(),
        "{scenario}: {stdout}\n{}",
        String::from_utf8_lossy(&stderr)
    );
    stdout
}

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = env::temp_dir().join(format!("vs-logging-{}-{now}", process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
