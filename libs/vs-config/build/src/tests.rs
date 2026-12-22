use std::fs;

use anyhow::Result;

use crate::compile::generate;

fn compile(schema: &str) -> Result<String> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("app.proto");
    fs::write(&path, schema)?;
    fs::write(
        dir.path().join("other.proto"),
        "syntax = \"proto2\"; package other; message Other {}",
    )?;
    generate(&path, dir.path())?;
    Ok(fs::read_to_string(dir.path().join("app.rs"))?)
}

fn message(body: &str) -> String {
    format!(
        "syntax = \"proto2\"; package app; import \"vs_config.proto\";\n\
         message Group {{}}\n\
         message Args {{ {body} }}"
    )
}

#[test]
fn schemas_become_config_attributes() {
    let plain = "syntax = \"proto2\"; package app;
        // Settings
        message Args { required string name = 1; optional uint32 port = 2; }";
    let code = compile(plain).unwrap();
    assert!(code.contains("/// Settings"), "{code}");
    assert!(code.contains("#[::vs_config::config]"), "{code}");
    assert!(!code.contains("vs_config::field"), "{code}");

    let code = compile(&message(
        r#"option (vs_config.config) = { env_prefix: "", validate: "Self::check" };
        required Group group = 1;
        required string text = 2 [default = "a \"b\"\n", (vs_config.field).short = "t"];
        required bool on = 3 [default = true];
        required bool off = 4 [default = false];
        required sint64 low = 5 [default = -9223372036854775808];
        required float ratio = 6 [default = 2];"#,
    ))
    .unwrap();
    for expected in [
        r#"config(env_prefix = "", validate = Self::check)]"#,
        "field(nested)]",
        r#"field(short = 't', default = "a \"b\"\n")]"#,
        "field(default = true)]",
        "field(default = false)]",
        "field(default = -9223372036854775808)]",
        "field(default = 2.0)]",
    ] {
        assert!(code.contains(expected), "missing {expected} in:\n{code}");
    }
}

#[test]
fn unsupported_schemas_name_the_problem() {
    let cases = [
        ("map<string, string> x = 1;", "app.Args.x: maps"),
        ("oneof pick { string x = 1; }", "app.Args.x: oneofs"),
        ("required bytes x = 1;", "app.Args.x: bytes"),
        ("optional Group x = 1;", "must be `required`"),
        ("repeated Group x = 1;", "must be `required`"),
        ("required Args x = 1;", "cycle: app.Args -> app.Args"),
        ("message Inner {}", "app.Args: define nested types"),
        ("optional int32 x = 1 [default = 1];", "with a default"),
        ("required double x = 1 [default = inf];", "default inf"),
        (
            "required int32 x = 1 [(vs_config.field).short = \"xy\"];",
            "found \"xy\"",
        ),
        (
            "required Group x = 1 [(vs_config.field).short = \"x\"];",
            "short needs a scalar",
        ),
        (
            "option (vs_config.config).validate = \"a, defaults\";",
            "Rust function path",
        ),
        // Compiler errors keep their location.
        ("required Missing x = 1;", "app.proto:3:"),
    ]
    .map(|(body, expected)| (message(body), expected));
    let files = [
        ("syntax = \"proto3\"; package app;", "proto2"),
        ("syntax = \"proto2\";", "package name"),
        ("syntax = \"proto2\"; package app;", "needs messages"),
        (
            "syntax = \"proto2\"; package app; message Args {} enum Mode { FAST = 0; }",
            "cannot declare enums",
        ),
        (
            "syntax = \"proto2\"; package app; import \"vs_config.proto\";
             message Args { required vs_config.ConfigOptions options = 1; }",
            "message type must be in the same schema",
        ),
        (
            "syntax = \"proto2\"; package app; import \"other.proto\";
             message Args { required other.Other x = 1; }",
            "cannot import other.proto",
        ),
        (
            "syntax = \"proto2\"; package app;
             message A { required B b = 1; } message B { required A a = 1; }",
            "cycle: app.A -> app.B -> app.A",
        ),
    ]
    .map(|(schema, expected)| (schema.to_owned(), expected));

    for (schema, expected) in cases.into_iter().chain(files) {
        let error = format!("{:#}", compile(&schema).unwrap_err());
        assert!(error.contains(expected), "expected {expected} in: {error}");
    }
}
