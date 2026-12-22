use std::{env, fs, path::Path};

use gdac::{Config, ConfigError};

#[gdac::config]
pub struct App {
    #[conf(long, default_value = "none")]
    source: String,
}

fn discover() -> Result<String, ConfigError> {
    App::builder()
        .discover_file()
        .args(["app"])
        .env([] as [(&str, &str); 0])
        .try_parse()
        .map(|app| app.source)
}

// The only test in this binary, because `vs-dir` reads the process environment.
#[test]
fn prefers_enabled_formats_in_a_fixed_order() -> Result<(), ConfigError> {
    let base = Path::new(env!("CARGO_TARGET_TMPDIR")).join("discovery");
    let dir = base.join(".vs");
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&dir).unwrap();
    env::set_var("VS_DIR_BASE", &base);

    assert_eq!(discover()?, "none");

    // Add the lowest priority first: each enabled format shadows the previous one.
    let mut expected = "none";
    for (extension, enabled, text) in [
        ("json", cfg!(feature = "json"), r#"{ "source": "json" }"#),
        ("yml", cfg!(feature = "yaml"), "source: yml"),
        ("yaml", cfg!(feature = "yaml"), "source: yaml"),
        ("lua", cfg!(feature = "lua"), "return { source = 'lua' }"),
    ] {
        fs::write(dir.join("config").with_extension(extension), text).unwrap();
        if enabled {
            expected = extension;
        }
        assert_eq!(discover()?, expected);
    }
    Ok(())
}
