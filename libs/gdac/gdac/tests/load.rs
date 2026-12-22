use std::{collections::BTreeMap, error::Error as _, io, path::Path};

use gdac::{from_file, from_file_with, from_str, from_str_with, mlua, Error};
use serde::Deserialize;

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Server {
    port: u16,
    #[serde(default)]
    tls: bool,
    host: Option<String>,
}

#[test]
fn evaluates_scripts_in_isolated_states() -> gdac::Result<()> {
    let first: Server = from_str("base = 8000; return { port = base + 80, host = 'localhost' }")?;
    assert_eq!(first.port, 8080);
    assert_eq!(first.host.as_deref(), Some("localhost"));
    assert!(!first.tls);
    let second: Server = from_str("return { port = base or 443, tls = true, host = nil }")?;
    assert_eq!(
        second,
        Server {
            port: 443,
            tls: true,
            host: None
        }
    );
    Ok(())
}

#[test]
fn loads_values_from_rust_userdata() -> gdac::Result<()> {
    struct Defaults(u16);

    impl mlua::UserData for Defaults {
        fn add_methods<M: mlua::UserDataMethods<Self>>(methods: &mut M) {
            methods.add_method("port", |_, defaults, offset: u16| {
                defaults
                    .0
                    .checked_add(offset)
                    .ok_or_else(|| mlua::Error::runtime("port out of range"))
            });
        }
    }

    let setup = |lua: &mlua::Lua| lua.globals().set("defaults", Defaults(8000));
    let server: Server = from_str_with("return { port = defaults:port(80) }", setup)?;
    assert_eq!(server.port, 8080);

    let server: Server = from_str("return { port = defaults and defaults:port() or 443 }")?;
    assert_eq!(server.port, 443);

    let err = from_str_with::<Server>("return { port = defaults:port(60000) }", setup).unwrap_err();
    assert!(matches!(err, Error::Lua { .. }));
    assert!(err.to_string().contains("port out of range"));

    assert!(matches!(
        from_str_with::<Server>("return defaults", setup),
        Err(Error::Return { .. })
    ));
    let err = from_str_with::<Server>("return { port = defaults }", setup).unwrap_err();
    let Error::Deserialize { source, .. } = err else {
        panic!("{err}")
    };
    assert_eq!(source.path().to_string(), "port");
    assert!(source.inner().to_string().contains("userdata"));
    Ok(())
}

#[test]
fn reports_setup_failures_with_input_context() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/server.lua");
    let err =
        from_file_with::<Server>(&path, |_| Err(mlua::Error::runtime("defaults unavailable")))
            .unwrap_err();
    let Error::Setup { input, source } = err else {
        panic!("{err}")
    };
    assert_eq!(input, path.to_string_lossy());
    assert!(source.to_string().contains("defaults unavailable"));
}

#[test]
fn distinguishes_execution_from_invalid_returns() {
    for script in ["return {", "error('oops')", "{ port = 80 }"] {
        let err = from_str::<Server>(script).unwrap_err();
        assert!(matches!(err, Error::Lua { .. }));
        assert!(err.source().is_some());
        assert!(err.to_string().contains("<inline>"));
    }
    for script in [
        "config = { port = 80 }",
        "return nil",
        "return 1",
        "return {}, {}",
    ] {
        assert!(matches!(
            from_str::<Server>(script),
            Err(Error::Return { .. })
        ));
    }
}

#[test]
fn preserves_file_and_field_context() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/server.lua");
    let err = from_file::<BTreeMap<String, bool>>(&path).unwrap_err();
    assert!(err.to_string().contains(&*path.to_string_lossy()));
    let Error::Deserialize { source, .. } = err else {
        panic!("{err}")
    };
    assert!(["port", "host"].contains(&source.path().to_string().as_str()));
    let missing = path.with_file_name("missing.lua");
    let Error::Read { path, source } = from_file::<Server>(&missing).unwrap_err() else {
        panic!()
    };
    assert_eq!(path, missing);
    assert_eq!(source.kind(), io::ErrorKind::NotFound);
}

#[test]
fn reports_nested_type_and_range_errors_without_coercion() {
    for bad in [
        "'80'",
        "80.0",
        "1.5",
        "-1",
        "65536",
        "false",
        "function() end",
    ] {
        let script = format!("return {{ api = {{ {{port = 80}}, {{port = {bad}}} }} }}");
        let err = from_str::<BTreeMap<String, Vec<Server>>>(&script).unwrap_err();
        assert!(err.to_string().contains("api[1].port"), "{err}");
    }
    for (script, message) in [
        ("return {}", "missing field"),
        ("return { port=1, typo=true }", "unknown field"),
    ] {
        let err = from_str::<Server>(script).unwrap_err();
        assert!(err.to_string().contains(message), "{err}");
    }
}

#[test]
fn rejects_lossy_or_ambiguous_table_shapes() {
    for table in [
        "{x=1}",
        "{1, x=2}",
        "{[3]=3}",
        "{1,nil,3}",
        "{[0]=1}",
        "{[false]=1}",
        "{[1.5]=1}",
    ] {
        let err = from_str::<Vec<u8>>(&format!("return {table}")).unwrap_err();
        assert!(matches!(err, Error::Deserialize { .. }), "{err}");
    }
    assert!(from_str::<Server>("return {80,false,'x'}").is_err());
    assert!(from_str::<(i32, i32)>("return {1,2,3}").is_err());
    assert!(from_str::<Vec<String>>("return {string.char(255)}").is_err());
}

#[test]
fn handles_empty_collections_order_and_shared_tables() -> gdac::Result<()> {
    let empty: (Vec<bool>, BTreeMap<String, u8>) = from_str("return {{},{}}")?;
    assert!(empty.0.is_empty() && empty.1.is_empty());
    let groups: Vec<Vec<i32>> = from_str("local t = {[2]=4,[1]=7}; return {t,t}")?;
    assert_eq!(groups, [[7, 4], [7, 4]]);
    Ok(())
}

#[test]
fn bounds_recursive_and_deep_tables() {
    for (script, reason) in [
        ("local t={}; t.self=t; return t", "recursive"),
        ("local t={}; for i=1,64 do t={t} end; return t", "nesting"),
    ] {
        let err = from_str::<serde::de::IgnoredAny>(script).unwrap_err();
        assert!(err.to_string().contains(reason), "{err}");
    }
}

#[test]
fn decodes_externally_tagged_variants() -> gdac::Result<()> {
    #[derive(Debug, Deserialize, PartialEq)]
    enum Mode {
        Off,
        Retry(u8),
        Range(i32, i32),
        Listen { port: u16 },
    }
    let modes: Vec<Mode> =
        from_str("return {'Off', {Retry=3}, {Range={1,2}}, {Listen={port=80}}}")?;
    assert_eq!(
        modes,
        [
            Mode::Off,
            Mode::Retry(3),
            Mode::Range(1, 2),
            Mode::Listen { port: 80 }
        ]
    );
    assert!(from_str::<Mode>("return {Retry=1, Listen={port=2}}").is_err());
    Ok(())
}
