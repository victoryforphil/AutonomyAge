use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{self, Command};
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
            ("VS_LOG", ""),
            ("VS_LOG_LEVEL", "error"),
            ("RUST_LOG", "warn,probe=debug,legacy=info"),
        ],
    );
    assert_output(
        &stdout,
        &[
            "[INFO ] request // connected (peer=loopback)",
            "│ render details\n        │ timeout",
            "│ hint: check connection",
        ],
        &[],
    );
    let logs = root.join("runtime/.vs/logs");
    let path = fs::read_dir(logs).unwrap().next().unwrap().unwrap().path();
    let name = path.file_name().unwrap().to_str().unwrap();
    assert!(
        name.starts_with("probe-") && name.ends_with(".log"),
        "{name}"
    );
    let file = fs::read_to_string(path).unwrap();
    assert_output(&file, &["probe", "outputs.rs:"], &[]);
    for output in [&stdout, &file] {
        assert_output(
            output,
            &["debug visible", "last event"],
            &["trace hidden", "unmatched info", "\x1b"],
        );
        #[cfg(feature = "log")]
        assert_output(output, &["legacy", "bridged event"], &[]);
    }

    let path = root.join("exact.log");
    fs::write(&path, "existing content\n").unwrap();
    run(
        root,
        "file-only",
        &[
            ("VS_LOG", "exact.log"),
            ("RUST_LOG", "  "),
            ("VS_LOG_LEVEL", "error"),
        ],
    );
    let file = fs::read_to_string(path).unwrap();
    assert!(file.starts_with("existing content\n"), "{file}");
    assert_output(&file, &["last event"], &["debug visible"]);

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
    assert_output(&file, &["debug visible"], &[]);

    let output = run(root, "test-capture", &[("VS_LOG", "unwanted/test.log")]);
    let (_, captured) = output
        .split_once("console_and_file_outputs stdout")
        .unwrap_or_else(|| panic!("missing libtest capture in {output:?}"));
    assert_output(captured, &["test event"], &[]);
    assert!(!root.join("unwanted").exists());

    let error = run(root, "fail-open", &[("VS_LOG", "runtime")]);
    assert_output(&error, &["opening log file", "runtime"], &[]);
}

fn assert_output(output: &str, expected: &[&str], excluded: &[&str]) {
    for text in expected {
        assert!(output.contains(text), "missing {text:?} in {output:?}");
    }
    for text in excluded {
        assert!(!output.contains(text), "unexpected {text:?} in {output:?}");
    }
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
        let _span = info_span!(target: "probe", "request").entered();
        info!(target: "probe", peer = "loopback", "connected");
        error!(target: "probe", hint = "check connection", "render details\ntimeout");
    }
    debug!(target: "probe", "debug visible \x1b[31m");
    trace!(target: "probe", "trace hidden");
    info!(target: "outside", "unmatched info");
    #[cfg(feature = "log")]
    log::info!(target: "legacy", "bridged event");
    error!(target: "probe", "last event");
}

fn run(cwd: &Path, scenario: &str, vars: &[(&str, &str)]) -> String {
    let output = Command::new(env::current_exe().unwrap())
        .args(["--exact", "console_and_file_outputs", "--show-output"])
        .current_dir(cwd)
        .env_remove("RUST_TEST_NOCAPTURE")
        .env_remove("RUST_LOG")
        .env_remove("VS_LOG")
        .env_remove("VS_LOG_LEVEL")
        .env("VS_DIR_BASE", "runtime")
        .env("NO_COLOR", "1")
        .env(SCENARIO, scenario)
        .envs(vars.iter().copied())
        .output()
        .unwrap();
    assert!(
        output.status.success() && output.stderr.is_empty(),
        "{scenario}: {output:?}"
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    if scenario == "file-only" {
        assert_output(&stdout, &[], &["last event", "debug visible"]);
    }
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
