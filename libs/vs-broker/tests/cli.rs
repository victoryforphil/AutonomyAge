use std::process::Command;

#[test]
fn tcp_binaries_keep_cli_options_and_report_invalid_env_values() {
    for (binary, default_address, port_env) in [
        (
            env!("CARGO_BIN_EXE_broker_tcp_client"),
            "127.0.0.1",
            "BROKER_TCP_CLIENT_PORT",
        ),
        (
            env!("CARGO_BIN_EXE_broker_tcp_server"),
            "0.0.0.0",
            "BROKER_TCP_SERVER_PORT",
        ),
    ] {
        let help = Command::new(binary)
            .arg("-h")
            .env(port_env, "invalid-port")
            .output()
            .expect("run broker help");
        assert!(help.status.success());
        let output = String::from_utf8_lossy(&help.stdout);
        for option in ["-a", "--address", "-p", "--port", default_address, "3000"] {
            assert!(output.contains(option), "{option} missing from: {output}");
        }

        let invalid = Command::new(binary)
            .env(port_env, "invalid-port")
            .output()
            .expect("run broker with invalid environment");
        assert!(!invalid.status.success());
        let output = String::from_utf8_lossy(&invalid.stderr);
        assert!(output.contains(port_env), "{output}");
    }
}

#[test]
fn zenoh_binaries_keep_cli_options_and_validate_timeout_overrides() {
    for (binary, timeout_env) in [
        (
            env!("CARGO_BIN_EXE_broker_zenoh_client"),
            "BROKER_ZENOH_CLIENT_MATCH_TIMEOUT_SECS",
        ),
        (
            env!("CARGO_BIN_EXE_broker_zenoh_server"),
            "BROKER_ZENOH_SERVER_MATCH_TIMEOUT_SECS",
        ),
    ] {
        let help = Command::new(binary).arg("--help").output().unwrap();
        assert!(help.status.success());
        let output = String::from_utf8_lossy(&help.stdout);
        for option in [
            "--node-id",
            "--key-prefix",
            "--endpoint",
            "--match-timeout-secs",
        ] {
            assert!(output.contains(option), "{option} missing from: {output}");
        }

        let invalid = Command::new(binary).env(timeout_env, "0").output().unwrap();
        assert_eq!(invalid.status.code(), Some(2));
        let output = String::from_utf8_lossy(&invalid.stderr);
        assert!(output.contains(timeout_env), "{output}");
    }
}
