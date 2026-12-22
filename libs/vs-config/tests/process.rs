//! Runs this binary again as an application to cover the process-level entry points.

use std::env;
use std::path::Path;
use std::process::{Command, Output};

use libtest_mimic::{Arguments, Trial};

/// Selects the entry point in the child.
const ENTRY: &str = "VS_CONFIG_TEST_ENTRY";

#[vs_config::config(env_prefix = "APP_")]
struct Args {
    #[vs_config::field(short, default = 3000)]
    port: u16,
}

fn main() {
    if let Ok(entry) = env::var(ENTRY) {
        let args: Args = match entry.as_str() {
            "parse" => vs_config::parse(),
            "discover" => vs_config::parse_with_file(None),
            path => vs_config::parse_with_file(Some(Path::new(path))),
        };
        println!("port={}", args.port);
        return;
    }

    let test = Trial::test("process_entry_points", || {
        flags_env_and_exit_codes();
        #[cfg(feature = "json")]
        file_selection();
        Ok(())
    });
    libtest_mimic::run(&Arguments::from_args(), vec![test]).exit();
}

fn run(entry: &str, args: &[&str], vars: &[(&str, &str)]) -> Output {
    Command::new(env::current_exe().unwrap())
        .args(args)
        .env_remove("APP_PORT")
        .env_remove("APP_CONFIG")
        .env(ENTRY, entry)
        // Keeps discovery away from the developer's own `.vs`.
        .env("VS_DIR_BASE", env!("CARGO_TARGET_TMPDIR"))
        .envs(vars.iter().copied())
        .output()
        .unwrap()
}

#[track_caller]
fn assert_port(output: Output, port: u16) {
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(stdout, format!("port={port}\n"), "{stderr}");
}

fn flags_env_and_exit_codes() {
    assert_port(run("parse", &[], &[]), 3000);
    assert_port(run("parse", &[], &[("APP_PORT", "1")]), 1);
    assert_port(run("parse", &["-p2"], &[("APP_PORT", "bad")]), 2);

    let help = run("missing.json", &["--help"], &[("APP_PORT", "bad")]);
    assert_eq!(help.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&help.stdout).contains("--port <PORT>"));

    let invalid = run("parse", &[], &[("APP_PORT", "bad")]);
    assert_eq!(invalid.status.code(), Some(2));
    assert!(invalid.stdout.is_empty());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("'bad' for APP_PORT"));
}

#[cfg(feature = "json")]
fn file_selection() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let write = |name: &str, port: u16| {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, format!("{{\"port\": {port}}}")).unwrap();
        path.to_str().unwrap().to_owned()
    };
    let app = write("app.json", 10);
    let flag = write("flag.json", 11);
    let named = write("env.json", 12);
    write(".vs/config.json", 13);
    let env = [("APP_CONFIG", named.as_str())];

    assert_port(run(&app, &[], &env), 10);
    assert_port(run(&app, &["--config", &flag], &env), 11);
    assert_port(run("discover", &[], &env), 12);
    let discovered = if cfg!(feature = "discovery") {
        13
    } else {
        3000
    };
    assert_port(run("discover", &[], &[]), discovered);
    let empty_base = dir.join("absent-discovery");
    assert_port(
        run(
            "discover",
            &[],
            &[("VS_DIR_BASE", empty_base.to_str().unwrap())],
        ),
        3000,
    );
    assert!(!empty_base.exists());
    // Without a file entry point, only the flag selects a file.
    assert_port(run("parse", &[], &env), 3000);
    assert_port(run("parse", &["--config", &flag], &[]), 11);

    let missing = run("missing.json", &[], &[]);
    assert_eq!(missing.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&missing.stderr).contains("cannot read missing.json"));
}
