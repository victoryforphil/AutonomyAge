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
pub struct HelloArgs {
    /// Name to greet.
    #[gdac::field(default = "world")]
    name: String,
}

fn main() {
    let args: HelloArgs = gdac::parse();
    println!("Hello, {}!", args.name);
}
```

Add `gdac` and `conf` to your own app. The upstream derive needs `conf` as a direct dependency.

```toml
[dependencies]
gdac = { path = "../gdac/gdac" }
conf = "0.4.5"
```

GDAC adds `long, env` to fields without custom `conf` options. Doc comments become CLI help, and a `bool` becomes a switch such as `--tls`. Use `#[gdac::field(conf(...), serde(...), lua(...))]` to pass options to the underlying derives. For example, `#[gdac::field(conf(repeat, long, env))]` makes a repeatable list flag. `#[gdac::field(serde(rename = "port"))]` sets the file key in both Serde and `conf`. An explicit `conf(serde(...))` controls the `conf` mapping when supplied. [conf field options](https://docs.rs/conf/0.4.5/conf/trait.Conf.html#field-level-attributes)

Use `#[gdac::field(default = "world")]` for a text default parsed by `conf`, or `#[gdac::field(default = 8000)]` for a typed Rust value. Both keep the automatic flag and env names. Use struct-level `#[gdac::config(defaults)]` to take defaults from the struct's `Default` implementation.

## Nested settings, defaults, and ranges

The server demo defines `ListenConfig` and `WorkersConfig` inside one `ServerConfig`. The files group fields under `listen` and `workers`. With `#[gdac::field(conf(flatten, prefix = "listen"))]`, `listen.port` is also available as `--listen-port` and `APP_LISTEN_PORT`. [Server args.rs](examples/server/src/args.rs)

```sh
cargo run -p gdac-example-server
APP_WORKERS_MIN=3 cargo run -p gdac-example-server -- --listen-port 9000 --workers-max 20
cargo run -p gdac-example-server -- --help
```

The first command prints `127.0.0.1:8000 workers=1..=8`. The second prints `127.0.0.1:9000 workers=3..=20`. A `#[conf(validation_predicate = WorkersConfig::validate)]` check enforces `1 <= min <= max <= 64` after GDAC resolves the settings. Try passing `--workers-min 9 --workers-max 3` to see the error.

## Load a config file

Enable each format you want in your app's GDAC dependency. The filename suffix dispatches to the parser.

| Feature | Suffix | Server demo |
| --- | --- | --- |
| `lua` | `.lua` | [config.lua](examples/server/config.lua) |
| `yaml` | `.yaml`, `.yml` | [config.yaml](examples/server/config.yaml) |
| `json` | `.json` | [config.json](examples/server/config.json) |

```sh
cargo run -p gdac-example-server --features yaml -- --config common/gdac/examples/server/config.yaml
cargo run -p gdac-example-server --features json -- --config common/gdac/examples/server/config.json
cargo run -p gdac-example-server --features lua -- --config common/gdac/examples/server/config.lua
```

Each prints `127.0.0.1:8080 workers=3..=12`. A disabled format reports the feature to enable. A path without a suffix uses Lua if that feature is enabled. YAML needs Rust 1.89 or newer, and vendored Lua needs a C compiler. [serde-saphyr](https://docs.rs/serde-saphyr/3.1.0/serde_saphyr/)

### Test environment overrides

Source the tracked `.test.env` fixture in a subshell to export sample values for the port and minimum workers. The server reads them from its process environment. Local `.env` files are ignored by Git. [Sample environment](examples/server/.test.env)

```sh
(
  set -a
  . ./common/gdac/examples/server/.test.env
  set +a

  cargo run -p gdac-example-server --features yaml -- --config common/gdac/examples/server/config.yaml
  cargo run -p gdac-example-server --features yaml -- \
    --config common/gdac/examples/server/config.yaml --listen-port 8400
)
```

The first run prints `127.0.0.1:8200 workers=4..=12`. The second prints `127.0.0.1:8400 workers=4..=12`. Flags override the process environment, which overrides file values and defaults.

### Select one file

`gdac::parse()` uses `--config FILE` when supplied. Use `gdac::parse_with_file` to pick a fallback.

| Call | File selection |
| --- | --- |
| `gdac::parse_with_file(Some(path))` | `--config FILE`, then `path` |
| `gdac::parse_with_file(None)` | `--config FILE`, then the config env var, then optional discovery |

The config env var follows the struct's env prefix, such as `APP_CONFIG`. Without an explicit prefix, a type named `ServerConfig` would use `SERVER_CONFIG_`. The config env var and `--config` are reserved for selecting a file. An explicit path must exist and resolves relative to the working directory.

Enable `discovery` alongside a parser to look for `.vs/config.*` automatically. It uses `vs-dir` to find `.vs` under `VS_DIR_BASE`, the working directory, the Git root, the Cargo crate root, or home. GDAC takes the first available file in the order `config.lua`, `config.yaml`, `config.yml`, `config.json`, skipping disabled formats. If there's no match, GDAC uses args and env.

Both parse helpers print errors and exit. To handle errors in Rust, import `gdac::Config` and use `ServerConfig::builder().discover_file().try_parse()` or set a fallback with `.file(path)`.

### Merge global and project files

Pass paths from lowest to highest priority to `gdac::from_files`. The files can use different enabled formats and names such as `server.config.yaml` or `project.config.json`.

```rust
use std::path::{Path, PathBuf};

fn load(home: &Path) -> gdac::Result<ServerConfig> {
    gdac::from_files([
        home.join("server.config.yaml"),
        PathBuf::from("project.config.json"),
    ])
}
```

Nested maps merge by key. A later scalar, list, or explicit null replaces the earlier value. A project file that sets only `listen.port` keeps `listen.host` from the global file. Blank or comment-only YAML files contribute no overrides. In a merge, duplicate JSON keys within a single file produce an error. GDAC deserializes the merged result once. The app supplies paths in the order it wants and can check whether an optional file exists before adding it. The merge supports integers up to 64 bits.

To layer CLI flags and env on top, use `ServerConfig::builder().files(files).try_parse()` with `gdac::Config` in scope. A `--config FILE` flag selects that file in place of the builder's list. The server demo reads the list from `APP_CONFIG_FILES`, using `:` between paths on Unix and `;` on Windows.

```sh
APP_CONFIG_FILES=common/gdac/examples/server/config.yaml:common/gdac/examples/server/project.config.json \
  cargo run -p gdac-example-server --features yaml,json
```

This prints `127.0.0.1:8180 workers=3..=12`. The [project file](examples/server/project.config.json) changes the port and inherits the worker range from the YAML file.

### Start with Rust defaults

Add `defaults` to `#[gdac::config]` and implement `Default` once. GDAC serializes that value as the base document, merges any files over it, then applies env and CLI. Missing fields keep their Rust values, including inside nested maps. Lists are replaced as a unit. This also works with CLI and env alone.

The macro adds `Serialize` and `#[serde(default)]` for this mode. Nested types also need `Serialize`. The Rust defaults take precedence over `conf` field defaults and are evaluated after `--help` handling. When passing raw Serde or `conf` attributes, keep the serialized keys and file keys aligned. Typed configs that already derive `Serialize` can opt in on the builder with `.defaults()`.

## Load a Serde struct directly

Use `gdac::from_file` for a single document. For Lua in a Rust string, see the [`from_str` example](src/lib.rs). Lua structs and maps use string keys, and lists use consecutive indices starting at 1.

Standard `#[serde(...)]` attributes control direct loading, including on a `#[gdac::config]` struct. The CLI/env builder also supports per-field `#[conf(default_value = "...")]` and `#[conf(validation_predicate = validate)]` for checks.

## Call Rust from Lua

The Lua userdata demo uses one `#[gdac::config]` struct. The script returns only `port`. GDAC fills `host` and `health_port` from `ServiceConfig::default()`. The builder also registers a default config as `defaults` to demonstrate calling Rust from Lua. The script calls `defaults:port_with_offset(80)` to compute the port. [Service args.rs](examples/lua-userdata/src/args.rs) · [defaults.lua](examples/lua-userdata/defaults.lua)

```sh
cargo run -p gdac-example-lua-userdata --features lua -- --config common/gdac/examples/lua-userdata/defaults.lua
SERVICE_PORT=8200 cargo run -p gdac-example-lua-userdata --features lua -- \
  --config common/gdac/examples/lua-userdata/defaults.lua --health-port 8201
```

The first command prints service port `8080` from Lua and health port `8001` from Rust. The second uses the env and CLI overrides. `#[gdac::config(defaults)]` supplies the fallback for omitted fields. The setup hook provides the userdata for scripts that want to call Rust.

The [Protobuf experiment](docs/proto-config-experiment.md) generates a GDAC
config struct from a `.proto` schema and runs it with flags, env, and Lua.

Use `from_file_with`, `from_str_with`, or a config builder's `.setup(...)` to register userdata or functions. The builder's setup hook supports one Lua file in a merge. The userdata macros need `mlua` as a direct dependency with its `macros` feature. Apps can also implement `gdac::mlua::UserData` directly.

**Load trusted Lua only.** GDAC executes scripts that can perform I/O, run processes, and call registered Rust functions. Each load starts with a fresh interpreter.

## Editor completion

The workspace's Zed settings enable the Lua userdata example's Cargo feature for rust-analyzer. Use **editor: expand macro recursively** on `#[gdac::config]` to inspect the generated Rust. [Zed settings](.zed/settings.json)

LuaLS reads the `.d.lua` stub for the injected `defaults` global. The `---@type ServiceConfig` annotation on the result table enables completion for config keys. Update the stub when the Lua-facing fields or methods change. [Lua definitions](examples/lua-userdata/types/service.d.lua) · [LuaLS definition files](https://luals.github.io/wiki/definition-files/)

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
