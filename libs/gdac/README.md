# GDAC

Define one typed Rust struct and load it from CLI flags and environment variables. Add Lua, YAML, or JSON when the app needs config files.

## Hello world

Run [hello](examples/hello/src/main.rs) from the repository root.

```sh
cargo run -p gdac-example-hello
HELLO_NAME=Ada cargo run -p gdac-example-hello
cargo run -p gdac-example-hello -- --name Rust
```

```rust
#[gdac::config(env_prefix = "HELLO_")]
pub struct Args {
    /// Name to greet.
    #[conf(long, env, default_value = "world")]
    name: String,
}

fn main() {
    let args: Args = gdac::parse();
    println!("Hello, {}!", args.name);
}
```

Add `gdac` and `conf` to your own app. The upstream derive needs `conf` as a direct dependency.

```toml
[dependencies]
gdac = { path = "../gdac/gdac" }
conf = "0.4.5"
```

GDAC adds `long, env` to fields without a `#[conf(...)]` attribute. Include them when adding a default or another field option. Doc comments become CLI help. A `bool` becomes a switch such as `--tls`. Use `#[conf(repeat, long, env)]` for list flags. [conf field options](https://docs.rs/conf/0.4.5/conf/trait.Conf.html#field-level-attributes)

## Nested settings, defaults, and ranges

The [server demo](examples/server/src/main.rs) defines `Listen` and `Workers` inside one `Server` config. The files group fields under `listen` and `workers`. With `#[conf(flatten, prefix = "listen")]`, `listen.port` is also available as `--listen-port` and `APP_LISTEN_PORT`.

```sh
cargo run -p gdac-example-server
APP_WORKERS_MIN=3 cargo run -p gdac-example-server -- --listen-port 9000 --workers-max 20
cargo run -p gdac-example-server -- --help
```

The first command prints `127.0.0.1:8000 workers=1..=8`. The second prints `127.0.0.1:9000 workers=3..=20`. A `#[conf(validation_predicate = Workers::validate)]` check enforces `1 <= min <= max <= 64` after GDAC resolves the settings. Try passing `--workers-min 9 --workers-max 3` to see the error.

## Load a config file

Enable each format you want in your app's GDAC dependency. The filename suffix dispatches to the parser.

| Feature | Suffix | Server demo |
| --- | --- | --- |
| `lua` | `.lua` | [config.lua](examples/server/config.lua) |
| `yaml` | `.yaml`, `.yml` | [config.yaml](examples/server/config.yaml) |
| `json` | `.json` | [config.json](examples/server/config.json) |

```sh
cargo run -p gdac-example-server --features yaml -- --config examples/server/config.yaml
cargo run -p gdac-example-server --features json -- --config examples/server/config.json
cargo run -p gdac-example-server --features lua -- --config examples/server/config.lua
```

Each prints `127.0.0.1:8080 workers=3..=12`. A disabled format reports the feature to enable. A path without a suffix uses Lua if that feature is enabled. YAML needs Rust 1.89 or newer, and vendored Lua needs a C compiler. [serde-saphyr](https://docs.rs/serde-saphyr/3.1.0/serde_saphyr/)

### Override with dotenv and shell variables

The server demo loads the optional file named by `APP_ENV_FILE` with `dotenvy`. It passes the resulting environment to GDAC without changing the process environment. The tracked [.test.env](examples/server/.test.env) contains sample values for the port and minimum workers. Local `.env` files are ignored by Git.

```sh
APP_ENV_FILE=examples/server/.test.env \
  cargo run -p gdac-example-server --features yaml -- --config examples/server/config.yaml

APP_ENV_FILE=examples/server/.test.env APP_LISTEN_PORT=8300 \
  cargo run -p gdac-example-server --features yaml -- \
  --config examples/server/config.yaml --listen-port 8400
```

The first command prints `127.0.0.1:8200 workers=4..=12`. The second prints `127.0.0.1:8400 workers=4..=12`. The precedence is CLI flags, shell environment, dotenv file, config file, then `conf` defaults.

### Select one file

`gdac::parse()` uses `--config FILE` when supplied. Use `gdac::parse_with_file` to pick a fallback.

| Call | File selection |
| --- | --- |
| `gdac::parse_with_file(Some(path))` | `--config FILE`, then `path` |
| `gdac::parse_with_file(None)` | `--config FILE`, then the config env var, then optional discovery |

The config env var follows the struct's env prefix, such as `APP_CONFIG`. Without an explicit prefix, `Server` uses `SERVER_`. That variable and `--config` are reserved for selecting a file. An explicit path must exist and resolves relative to the working directory.

Enable `discovery` alongside a parser to look for `.vs/config.*` automatically. It uses `vs-dir` to find `.vs` under `VS_DIR_BASE`, the working directory, the Git root, the Cargo crate root, or home. GDAC takes the first available file in the order `config.lua`, `config.yaml`, `config.yml`, `config.json`, skipping disabled formats. If there's no match, GDAC uses args and env.

Both parse helpers print errors and exit. To handle errors in Rust, import `gdac::Config` and use `Server::builder().discover_file().try_parse()` or set a fallback with `.file(path)`.

### Merge global and project files

Pass paths from lowest to highest priority to `gdac::from_files`. The files can use different enabled formats and names such as `server.config.yaml` or `project.config.json`.

```rust
use std::path::{Path, PathBuf};

fn load(home: &Path) -> gdac::Result<Server> {
    gdac::from_files([
        home.join("server.config.yaml"),
        PathBuf::from("project.config.json"),
    ])
}
```

Nested maps merge by key. A later scalar, list, or explicit null replaces the earlier value. A project file that sets only `listen.port` keeps `listen.host` from the global file. GDAC deserializes the merged result once. The app supplies the paths in the order it wants and can check whether an optional file exists before adding it. The merge supports integers up to 64 bits.

To layer CLI flags and env on top, use `Server::builder().files(files).try_parse()` with `gdac::Config` in scope. A `--config FILE` flag selects that file in place of the builder's list. The server demo reads the list from `APP_CONFIG_FILES`, using `:` between paths on Unix and `;` on Windows.

```sh
APP_CONFIG_FILES=examples/server/config.yaml:examples/server/project.config.json \
  cargo run -p gdac-example-server --features yaml,json
```

This prints `127.0.0.1:8180 workers=3..=12`. The [project file](examples/server/project.config.json) changes the port and inherits the worker range from the YAML file.

## Load a Serde struct directly

Use `gdac::from_file` for a single document. For Lua in a Rust string, see the [`from_str` example](gdac/src/lib.rs). Lua structs and maps use string keys, and lists use consecutive indices starting at 1.

Standard `#[serde(...)]` attributes control direct loading, including on a `#[gdac::config]` struct. Values loaded through the CLI/env builder use `#[conf(default_value = "...")]` for defaults and `#[conf(validation_predicate = validate)]` for checks.

## Call Rust from Lua

The [Lua userdata demo](examples/lua-userdata/src/main.rs) registers a Rust defaults object before evaluating [defaults.lua](examples/lua-userdata/defaults.lua). Lua reads `defaults.host`, calls `defaults:port(80)`, and returns a config table.

```sh
cargo run -p gdac-example-lua-userdata --features lua -- examples/lua-userdata/defaults.lua
```

Use `from_file_with`, `from_str_with`, or a config builder's `.setup(...)` to register userdata or functions. The builder's setup hook supports one Lua file in a merge. The userdata macros need `mlua` as a direct dependency with its `macros` feature. Apps can also implement `gdac::mlua::UserData` directly.

**Load trusted Lua only.** GDAC executes scripts that can perform I/O, run processes, and call registered Rust functions. Each load starts with a fresh interpreter.

## Development

```sh
cargo fmt --all -- --check
cargo test --workspace
cargo test --workspace --all-features
cargo clippy --workspace --all-features --all-targets -- -D warnings
```

The default `config` feature enables the wrapper macro, CLI, and env. Disable it to use the direct Serde loaders with just a parser feature. [Gen 2 notes](docs/gen2-notes.md)

## License

The workspace manifest declares MIT, and [LICENSE](LICENSE) contains the GNU GPL v3 text. This discrepancy is unresolved.
