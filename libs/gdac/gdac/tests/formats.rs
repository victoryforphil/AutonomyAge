use std::{
    fs,
    path::{Path, PathBuf},
};

use gdac::Error;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct Server {
    // Some feature combinations only check errors.
    #[allow(dead_code)]
    port: u16,
}

#[test]
fn names_the_missing_feature_or_unsupported_suffix() {
    for (path, feature, enabled) in [
        ("missing.lua", "lua", cfg!(feature = "lua")),
        ("missing.yaml", "yaml", cfg!(feature = "yaml")),
        ("missing.yml", "yaml", cfg!(feature = "yaml")),
        ("missing.json", "json", cfg!(feature = "json")),
    ] {
        let error = gdac::from_file::<Server>(path).unwrap_err();
        if enabled {
            assert!(matches!(error, Error::Read { .. }), "{error}");
        } else {
            assert!(matches!(error, Error::DisabledFormat { .. }), "{error}");
            assert!(error.to_string().contains(&format!("`{feature}` feature")));
        }
    }
    let path = write("unknown.conf", "return { port = 8080 }");
    let error = gdac::from_file::<Server>(&path).unwrap_err();
    assert!(matches!(error, Error::UnsupportedFormat { .. }), "{error}");
    #[cfg(feature = "lua")]
    assert_eq!(
        gdac::from_file_with::<Server>(&path, |_| Ok(()))
            .unwrap()
            .port,
        8080
    );
}

#[allow(dead_code)]
fn write(name: &str, text: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    fs::write(&path, text).unwrap();
    path
}

/// Load invalid text directly and return the message after checking its variant.
#[allow(dead_code)]
fn invalid<T: serde::de::DeserializeOwned>(name: &str, text: &str) -> String {
    let path = write(name, text);
    let Err(error) = gdac::from_file::<T>(&path) else {
        panic!("{name} loaded: {text}")
    };
    assert!(matches!(error, Error::Deserialize { .. }), "{error}");
    let message = error.to_string();
    assert!(message.starts_with(&*path.to_string_lossy()), "{message}");
    message
}

#[cfg(any(feature = "yaml", feature = "json"))]
type Nested = std::collections::BTreeMap<String, Vec<Server>>;

#[cfg(feature = "yaml")]
#[test]
fn loads_native_yaml_and_locates_errors() -> gdac::Result<()> {
    use std::collections::BTreeMap;

    // Neither anchors nor composite keys have a JSON equivalent.
    let path = write(
        "native.yaml",
        "? [1, 2]\n: &port { port: 80 }\n? [3, 4]\n: *port\n",
    );
    let servers: BTreeMap<(u8, u8), Server> = gdac::from_file(path)?;
    assert_eq!(servers[&(1, 2)].port, 80);
    assert_eq!(servers[&(3, 4)].port, 80);

    let message = invalid::<Nested>("range.yaml", "api:\n  - port: 80\n  - port: 65536\n");
    assert!(message.contains("api[1].port"), "{message}");
    assert!(message.contains("line 3"), "{message}");
    invalid::<Server>("syntax.yaml", "port: [80");
    invalid::<Server>("duplicate.yaml", "port: 80\nport: 81");
    invalid::<Server>("documents.yaml", "port: 80\n---\nport: 81");
    Ok(())
}

#[cfg(feature = "json")]
#[test]
fn loads_native_json_and_locates_errors() -> gdac::Result<()> {
    // Larger than any number an intermediate `serde_json::Value` can hold.
    let path = write("native.json", &format!("[{}]", u128::MAX));
    assert_eq!(gdac::from_file::<Vec<u128>>(path)?, [u128::MAX]);

    let message = invalid::<Nested>(
        "range.json",
        "{\"api\": [{\"port\": 80},\n{\"port\": 65536}]}",
    );
    assert!(message.contains("api[1].port"), "{message}");
    assert!(message.contains("line 2"), "{message}");
    invalid::<Server>("syntax.json", r#"{"port": 80"#);
    invalid::<Server>("duplicate.json", r#"{"port": 80, "port": 81}"#);
    invalid::<Server>("trailing.json", r#"{"port": 80} {"port": 81}"#);
    Ok(())
}

#[cfg(all(feature = "config", any(feature = "yaml", feature = "json")))]
mod layered {
    use gdac::{Config, ConfigError};

    use super::write;

    #[derive(Debug)]
    #[gdac::config]
    pub struct App {
        port: u16,
        #[conf(repeat, long, env)]
        #[serde(default)]
        peers: Vec<u16>,
        #[conf(flatten)]
        tls: Tls,
    }

    #[derive(Debug, conf::Conf, serde::Deserialize)]
    #[conf(serde)]
    pub struct Tls {
        #[conf(long, default_value = "none")]
        cert: String,
        #[conf(repeat, long)]
        #[serde(default)]
        versions: Vec<u16>,
    }

    fn load(name: &str, text: &str) -> Result<App, ConfigError> {
        App::builder()
            .file(write(name, text))
            .args(["app"])
            .env([] as [(&str, &str); 0])
            .try_parse()
    }

    /// Each document fails at its first error, not at a later parser state.
    fn reports(name: &str, text: &str, expected: &[&str]) {
        let error = load(name, text).unwrap_err().to_string();
        for part in expected {
            assert!(error.contains(part), "missing {part:?} in: {error}");
        }
    }

    #[cfg(feature = "json")]
    #[test]
    fn json_errors_survive_the_config_layers() -> Result<(), ConfigError> {
        let app = load(
            "app.json",
            r#"{"port": 80, "peers": [1, 2], "tls": {"cert": "a", "versions": [12]}}"#,
        )?;
        assert_eq!((app.port, app.peers), (80, vec![1, 2]));
        assert_eq!((&*app.tls.cert, app.tls.versions), ("a", vec![12]));

        let name = "layered.json";
        reports(
            name,
            r#"{"peers": [1, "x", 3], "port": 80}"#,
            &[name, "peers[1]", "line 1"],
        );
        reports(
            name,
            r#"{"tls": {"versions": ["x", 1], "cert": "a"}, "port": 80}"#,
            &["tls.versions[0]", "invalid type"],
        );
        reports(
            name,
            r#"{"tls": [1, 2], "port": 80}"#,
            &["tls", "invalid type"],
        );
        reports(
            name,
            r#"{"port": 80, "port": [81]}"#,
            &["duplicate field `port`"],
        );
        reports(
            name,
            r#"{"typo": {"a": [1]}, "port": 80}"#,
            &["unknown field `typo`"],
        );
        reports(name, r#"{"port": 80} trailing"#, &["trailing characters"]);
        reports(name, r#"{"port": 80"#, &["EOF"]);
        reports(name, "[80]", &["invalid type: sequence"]);
        reports(name, r#"{"peers": []}"#, &["--port"]);
        Ok(())
    }

    #[cfg(feature = "yaml")]
    #[test]
    fn yaml_errors_survive_the_config_layers() -> Result<(), ConfigError> {
        let app = load(
            "app.yaml",
            "port: 80\npeers: [1, 2]\ntls:\n  cert: a\n  versions: [12]\n",
        )?;
        assert_eq!((app.port, app.peers), (80, vec![1, 2]));
        assert_eq!((&*app.tls.cert, app.tls.versions), ("a", vec![12]));

        let name = "layered.yaml";
        reports(
            name,
            "peers: [1, x, 3]\nport: 80",
            &[name, "peers[1]", "line 1"],
        );
        reports(
            name,
            "tls:\n  versions: [x, 1]\n  cert: a\nport: 80",
            &["tls.versions[0]", "line 2"],
        );
        reports(name, "tls: [1, 2]\nport: 80", &["tls"]);
        reports(name, "port: 80\nport: [81]", &["port", "line 2"]);
        reports(
            name,
            "typo: { a: [1] }\nport: 80",
            &["unknown field `typo`"],
        );
        reports(
            name,
            "port: 80\n---\nport: 81",
            &[name, "line 3", "multiple"],
        );
        reports(name, "port: [80", &["line 1"]);
        reports(name, "- 80", &["line 1"]);
        reports(name, "peers: []", &["--port"]);
        reports(name, "# comments only\n", &["--port"]);
        Ok(())
    }
}
