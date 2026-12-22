use std::net::IpAddr;
use std::path::PathBuf;
use std::time::Duration;

use vs_config::{serde, Config, Error, Loader, Origin};

#[derive(Debug, PartialEq, serde::Deserialize)]
#[serde(crate = "vs_config::serde", rename_all = "kebab-case")]
enum Mode {
    ReadOnly,
    ReadWrite,
}

#[vs_config::config(env_prefix = "APP_", validate = Self::check)]
#[derive(Debug)]
struct Args {
    /// Address to bind to.
    ///
    /// Accepts IPv4 and IPv6.
    #[vs_config::field(short, default = "127.0.0.1")]
    address: IpAddr,

    #[vs_config::field(short, default = 1_024 * 3)]
    port: u16,

    #[vs_config::field(default = -1.5)]
    offset: f64,

    #[vs_config::field(short)]
    verbose: bool,

    #[vs_config::field(short = 'q')]
    quiet: bool,

    tag: Vec<String>,

    #[vs_config::field(default = Mode::ReadWrite)]
    mode: Mode,

    limit: Option<u32>,

    /// Access token
    #[vs_config::field(long = false, env = "SHARED_TOKEN")]
    token: Option<String>,

    #[vs_config::field(default = Duration::from_secs(1))]
    #[serde(deserialize_with = "millis")]
    timeout: Duration,

    #[vs_config::field(long = false, env = false, arg = |arg| arg.index(1))]
    input: Option<PathBuf>,

    #[vs_config::field(nested)]
    retry: Retry,

    #[vs_config::field(nested, prefix = "tls")]
    tls_files: Option<TlsFiles>,

    #[serde(skip)]
    started: bool,
}

#[vs_config::config]
#[derive(Debug)]
struct Retry {
    #[vs_config::field(default = 3)]
    max_attempts: u32,
}

#[vs_config::config]
#[derive(Debug)]
struct TlsFiles {
    cert: PathBuf,
    key: PathBuf,
}

impl Args {
    fn check(&self) -> Result<(), String> {
        match self.verbose && self.quiet {
            true => Err("choose verbose or quiet".to_owned()),
            false => Ok(()),
        }
    }
}

fn millis<'de, D: serde::Deserializer<'de>>(value: D) -> Result<Duration, D::Error> {
    <u64 as serde::Deserialize>::deserialize(value).map(Duration::from_millis)
}

fn load<C: Config>(args: &[&str], env: &[(&str, &str)]) -> Result<C, Error> {
    Loader::new()
        .args([&["app"], args].concat())
        .env(env.iter().copied())
        .try_load()
}

fn message<C: Config>(args: &[&str], env: &[(&str, &str)]) -> String {
    match load::<C>(args, env) {
        Ok(_) => panic!("expected {args:?} {env:?} to fail"),
        Err(error) => error.to_string(),
    }
}

#[test]
fn flags_and_environment_fill_typed_fields() {
    let args: Args = load(&[], &[]).unwrap();
    assert_eq!(args.address.to_string(), "127.0.0.1");
    assert_eq!((args.port, args.offset), (3072, -1.5));
    assert!(!args.verbose && !args.quiet && !args.started);
    assert!(args.tag.is_empty() && args.limit.is_none() && args.token.is_none());
    assert_eq!(args.mode, Mode::ReadWrite);
    assert_eq!(args.timeout, Duration::from_secs(1));
    assert_eq!(args.retry.max_attempts, 3);
    assert!(args.tls_files.is_none() && args.input.is_none());

    let env = [
        ("APP_ADDRESS", "::1"),
        ("APP_PORT", "not a port"),
        ("APP_VERBOSE", "1"),
        ("APP_TAG", "x,y"),
        ("APP_LIMIT", "7"),
        ("APP_TIMEOUT", "250"),
        ("APP_RETRY_MAX_ATTEMPTS", "9"),
        ("APP_TLS_CERT", "cert.pem"),
        ("SHARED_TOKEN", "123"),
    ];
    // A flag replaces the invalid variable before anything is parsed.
    let flags = [
        "-p",
        "80",
        "--offset",
        "-4",
        "--mode",
        "read-only",
        "--tls-key=key.pem",
        "in.txt",
    ];
    let args: Args = load(&flags, &env).unwrap();
    assert_eq!((args.port, args.offset), (80, -4.0));
    assert!(args.address.is_ipv6() && args.verbose);
    assert_eq!(args.tag, ["x", "y"]);
    assert_eq!((args.limit, args.mode), (Some(7), Mode::ReadOnly));
    assert_eq!(args.token.as_deref(), Some("123"));
    assert_eq!(args.timeout, Duration::from_millis(250));
    assert_eq!(args.retry.max_attempts, 9);
    let tls = args.tls_files.unwrap();
    assert_eq!((tls.cert, tls.key), ("cert.pem".into(), "key.pem".into()));
    assert_eq!(args.input, Some("in.txt".into()));

    // Repeated flags replace the variable's list, commas included.
    let args: Args = load(&["--tag", "a,b", "--tag=c", "--verbose=false"], &env[2..4]).unwrap();
    assert_eq!(args.tag, ["a,b", "c"]);
    assert!(!args.verbose);
}

#[test]
fn errors_name_the_input() {
    assert_eq!(
        message::<Args>(&["--port", "99999"], &[]),
        "invalid value '99999' for --port: number too large to fit in target type"
    );
    let error = load::<Args>(&[], &[("APP_RETRY_MAX_ATTEMPTS", "many")]).unwrap_err();
    match &error {
        Error::Value { field, origin, .. } => {
            assert_eq!(field, "retry.max_attempts");
            let name = "APP_RETRY_MAX_ATTEMPTS".to_owned();
            assert_eq!(origin, &Some(Origin::Env(name)));
        }
        other => panic!("unexpected error: {other}"),
    }
    assert!(message::<Args>(&["--mode", "x"], &[]).contains("`read-only`"));
    assert_eq!(
        message::<Args>(&["--tls-cert", "cert.pem"], &[]),
        "missing required setting tls_files.key, set --tls-key or APP_TLS_KEY"
    );
    assert_eq!(
        message::<Args>(&["-vq"], &[]),
        "invalid settings: choose verbose or quiet"
    );
    assert!(message::<Args>(&["--started"], &[]).contains("--started"));
}

#[test]
fn help_shows_names_and_defaults() {
    let error = load::<Args>(&["-h"], &[("APP_PORT", "bad")]).unwrap_err();
    assert!(matches!(&error, Error::Cli(error) if !error.use_stderr()));
    let help = error.to_string();
    for text in [
        "-a, --address <ADDRESS>",
        "Address to bind to [env: APP_ADDRESS] [default: 127.0.0.1]",
        "[default: -1.5]",
        "Environment:\n  SHARED_TOKEN  Access token",
        "--retry-max-attempts",
        "[INPUT]",
    ] {
        assert!(help.contains(text), "{text} missing from:\n{help}");
    }
    assert!(!help.contains("IPv6") && !help.contains("started"));
    assert!(message::<Args>(&["--help"], &[]).contains("Accepts IPv4 and IPv6."));
}

/// The prefix falls back to the package name outside a binary.
#[vs_config::config(command = |command| command.version("1.2.3"))]
struct Unprefixed {
    #[vs_config::field(arg = |arg| arg.visible_alias("nickname").value_parser(["ada", "bob"]))]
    name: String,
}

#[vs_config::config(env_prefix = "")]
struct Clash {
    #[vs_config::field(short, default = 1)]
    #[allow(dead_code)]
    port: u16,
    #[vs_config::field(short, default = 1)]
    #[allow(dead_code)]
    pace: u16,
}

#[vs_config::config]
struct Reserved {
    #[allow(dead_code)]
    config: Option<String>,
}

#[vs_config::config]
#[derive(Debug)]
struct BadDefault {
    #[vs_config::field(file_only, default = "nope")]
    #[allow(dead_code)]
    port: u16,
}

#[test]
fn definitions_can_be_customized_and_are_checked() {
    let args: Unprefixed = load(&[], &[("VS_CONFIG_NAME", "ada")]).unwrap();
    assert_eq!(args.name, "ada");
    let args: Unprefixed = load(&["--nickname", "bob"], &[]).unwrap();
    assert_eq!(args.name, "bob");
    assert!(message::<Unprefixed>(&["--name", "eve"], &[]).contains("possible values"));
    assert!(message::<Unprefixed>(&["--version"], &[]).contains("1.2.3"));

    let clash = message::<Clash>(&[], &[]);
    assert_eq!(
        clash,
        "config definition: -p is used by both field port and field pace"
    );
    assert!(message::<Reserved>(&[], &[]).contains("config file selection"));
    assert!(message::<BadDefault>(&[], &[]).contains("invalid default 'nope' for port"));
}

#[cfg(unix)]
#[test]
fn non_utf8_input_is_an_error() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let error = Loader::<Args>::new()
        .args(["app"])
        .env([("APP_ADDRESS", OsStr::from_bytes(&[0xff]))])
        .try_load()
        .unwrap_err();
    assert!(error.to_string().contains("APP_ADDRESS: not valid UTF-8"));
}

#[cfg(not(any(feature = "json", feature = "yaml", feature = "lua")))]
#[test]
fn disabled_formats_name_their_feature() {
    let error = Loader::<Retry>::new()
        .files(["config.yaml"])
        .args(["app"])
        .try_load()
        .unwrap_err();
    assert!(error.to_string().contains("`yaml` feature"));
    assert!(message::<Retry>(&["--config", "x.yaml"], &[]).contains("--config"));
}

#[cfg(all(feature = "json", feature = "yaml", feature = "lua"))]
mod files {
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::Path;

    use vs_config::{from_files, serde, Config, Error, Loader, Origin};

    const NO_ENV: [(&str, &str); 0] = [];

    #[vs_config::config(env_prefix = "APP_", defaults)]
    #[derive(Debug, PartialEq)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Settings {
        #[vs_config::field(nested)]
        listen: Listen,
        #[serde(alias = "labels")]
        event_tags: Vec<String>,
        #[vs_config::field(file_only)]
        ports: BTreeMap<u16, Service>,
        idle: Option<u64>,
    }

    #[vs_config::config(validate = |listen: &Listen| match listen.port {
        0 => Err("port must not be 0"),
        _ => Ok(()),
    })]
    #[derive(Debug, PartialEq, serde::Serialize)]
    #[serde(crate = "vs_config::serde")]
    struct Listen {
        #[vs_config::field(default = "localhost")]
        host: String,
        #[vs_config::field(default = 80)]
        port: u16,
    }

    #[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
    #[serde(crate = "vs_config::serde", rename_all = "lowercase")]
    enum Service {
        Http,
        Proxy { target: String },
    }

    impl Default for Settings {
        fn default() -> Self {
            Self {
                listen: Listen {
                    host: "default".to_owned(),
                    port: 8000,
                },
                event_tags: vec!["default".to_owned()],
                ports: BTreeMap::from([(1, Service::Http)]),
                idle: Some(30),
            }
        }
    }

    /// Writes fixtures to a directory that is removed on drop.
    struct Dir(std::path::PathBuf);

    impl Dir {
        fn new(name: &str) -> Self {
            let name = format!("vs-config-{name}-{}", std::process::id());
            let path = std::env::temp_dir().join(name);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn file(&self, name: &str, text: &str) -> std::path::PathBuf {
            let path = self.0.join(name);
            fs::write(&path, text).unwrap();
            path
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn failure<C: Config>(path: &Path) -> String {
        match from_files::<C>([path]) {
            Ok(_) => panic!("expected {} to fail", path.display()),
            Err(error) => error.to_string(),
        }
    }

    #[test]
    fn layers_merge_across_formats() {
        let dir = Dir::new("layers");
        let global = dir.file(
            "global.yaml",
            "listen:\n  host: global\nlabels: [a, b]\nports:\n  2: http\nidle: 5\n",
        );
        let project = dir.file(
            "project.json",
            r#"{"eventTags": ["c"], "ports": {"3": {"proxy": {"target": "up"}}}, "idle": null}"#,
        );
        let blank = dir.file("blank.yml", "# listen:\n");
        let group = dir.file("group.yaml", "listen: {}\n");
        let local = dir.file(
            "local.lua",
            "return { listen = { port = 9000 }, eventTags = {} }",
        );

        let settings: Settings = from_files([&global, &project, &blank, &group]).unwrap();
        // The parent's defaults fill the group, not `Listen`'s own fallbacks.
        assert_eq!(settings.listen.host, "global");
        assert_eq!(settings.listen.port, 8000);
        assert_eq!(settings.event_tags, ["c"]);
        assert_eq!(settings.idle, None);
        let proxy = Service::Proxy {
            target: "up".to_owned(),
        };
        let ports = [(1, Service::Http), (2, Service::Http), (3, proxy)];
        assert_eq!(settings.ports, BTreeMap::from(ports));

        let loader = || Loader::<Settings>::new().files([&global, &project, &local]);
        let settings = loader()
            .args(["app", "--listen-port", "1"])
            .env([("APP_LISTEN_PORT", "2"), ("APP_LISTEN_HOST", "env")])
            .try_load()
            .unwrap();
        assert_eq!(
            (settings.listen.host.as_str(), settings.listen.port),
            ("env", 1)
        );
        assert!(settings.event_tags.is_empty());

        // `--config` replaces the application's list.
        let settings = loader()
            .args(["app".as_ref(), "--config".as_ref(), group.as_os_str()])
            .env(NO_ENV)
            .try_load()
            .unwrap();
        assert_eq!(settings, Settings::default());

        // Help and bad flags come first, even with an unreadable file.
        let missing = Loader::<Settings>::new().files([dir.0.join("missing.json")]);
        let error = missing
            .args(["app", "-h"])
            .env(NO_ENV)
            .try_load()
            .unwrap_err();
        assert!(matches!(error, Error::Cli(_)));
    }

    #[test]
    fn file_errors_are_scoped() {
        let dir = Dir::new("errors");
        let path = dir.file("type.json", r#"{"listen": {"port": "80"}}"#);
        match from_files::<Settings>([&path]).unwrap_err() {
            Error::Value { field, origin, .. } => {
                assert_eq!(field, "listen.port");
                assert_eq!(origin, Some(Origin::File(path)));
            }
            other => panic!("unexpected error: {other}"),
        }
        for (name, text, expected) in [
            ("unknown.yaml", "eventTag: []", "unknown field `eventTag`"),
            ("alias.yaml", "eventTags: []\nlabels: []", "duplicate field"),
            (
                "twice.json",
                r#"{"idle": 1, "idle": 2}"#,
                "duplicate key `idle`",
            ),
            ("syntax.json", "{", "line 1"),
            ("null.json", "null", "expected a map"),
            ("null.yaml", "null", "expected a map"),
            ("group-null.yaml", "listen: null", "listen"),
            ("list-as-map.json", r#"{"eventTags": {}}"#, "eventTags"),
            ("list.yaml", "- 1", "expected a map"),
            (
                "invalid.yaml",
                "listen: {port: 0}",
                "listen: port must not be 0",
            ),
            ("throws.lua", "error('boom')", "boom"),
            ("returns.lua", "return 1", "return a table"),
            ("function.lua", "return { idle = print }", "function"),
            (
                "mixed.lua",
                "return { eventTags = { 'a', b = 1 } }",
                "eventTags",
            ),
            ("config.toml", "", "unknown file suffix"),
        ] {
            let message = failure::<Settings>(&dir.file(name, text));
            assert!(message.contains(expected), "{name}: {message}");
        }
        assert!(failure::<Settings>(&dir.0.join("gone.lua")).contains("cannot read"));
    }

    #[test]
    fn plain_serde_keeps_field_defaults() {
        let listen: Listen = serde_json::from_str(r#"{"port": 1}"#).unwrap();
        assert_eq!((listen.host.as_str(), listen.port), ("localhost", 1));
    }

    #[test]
    fn lua_setup_runs_for_every_file() {
        let dir = Dir::new("setup");
        let one = dir.file("one.lua", "return { idle = base + 1 }");
        let two = dir.file("two.lua", "return { listen = { port = base } }");
        let settings = Loader::<Settings>::new()
            .files([one, two])
            .lua_setup(|lua| lua.globals().set("base", 40))
            .args(["app"])
            .env(NO_ENV)
            .try_load()
            .unwrap();
        assert_eq!((settings.idle, settings.listen.port), (Some(41), 40));
    }
}
