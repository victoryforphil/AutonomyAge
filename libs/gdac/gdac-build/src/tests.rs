use std::fs;

use super::compile_proto;

#[test]
fn reports_unsupported_schema_layouts_before_generating_rust() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.proto");
    for (schema, expected) in [
        ("", "schema needs messages"),
        (
            "message Config { required Config next = 1; }",
            "recursive config messages",
        ),
        (
            "message Config { required gdac.ConfigOptions options = 1; }",
            "same schema",
        ),
        (
            r#"message Config {
                required Child first = 1;
                required Child second = 2;
            }
            message Child { required string value = 1 [(gdac.field).short = "x"]; }"#,
            "short flag -x",
        ),
    ] {
        fs::write(
            &path,
            format!("syntax = \"proto2\"; package test; import \"gdac.proto\"; {schema}"),
        )
        .unwrap();
        let error = compile_proto(&path).unwrap_err().to_string();
        assert!(error.contains(expected), "{schema}: {error}");
    }
}
