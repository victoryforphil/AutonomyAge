# GDAC

Define one Rust config struct. Set its fields in Lua, override them with environment variables or CLI flags, and get a typed Rust value back. GDAC embeds Lua 5.4 and uses `conf` for the CLI and env layers.

## Start with one struct

From the repository root, run the [layered example](gdac/examples/layered.rs). It reads TLS from Lua, the port from `APP_PORT`, and the host from `--host`.

```sh
APP_PORT=8200 cargo run --example layered -- --config gdac/examples/layered.lua --host 0.0.0.0
```

```text
https://0.0.0.0:8200
```

Try `cargo run --example layered -- --help` to see the generated flags. Help works without a Lua file.

For your own app, use a current stable Rust toolchain and a C compiler for vendored Lua. Add `gdac` and `conf` to your dependencies. The wrapper is GDAC's only required macro. The current upstream `Conf` derive resolves `conf` by crate name, so Cargo needs it as a direct dependency.

```toml
[dependencies]
gdac = { path = "../gdac/gdac" }
conf = "0.4.5"
```

```rust
#[gdac::config(env_prefix = "APP_")]
pub struct Server {
    /// Address to listen on.
    host: String,
    /// TCP port to listen on.
    port: u16,
    /// Enable TLS.
    tls: bool,
}

fn main() {
    let args: Server = gdac::parse_with_file(None);
    println!("{}:{}, tls={}", args.host, args.port, args.tls);
}
```

The corresponding [Lua file](gdac/examples/layered.lua) returns one table. Lua can compute values before returning it.

```lua
local base = 8000
return { host = "127.0.0.1", port = base + 80, tls = true }
```

## Choose where values come from

GDAC resolves each field in this order.

| Priority | Source | Example for `port` |
| --- | --- | --- |
| 1 | CLI flag | `--port 9200` |
| 2 | Environment | `APP_PORT=8200` |
| 3 | Lua table | `port = 8080` |
| 4 | `conf` default | `#[conf(long, env, default_value = "8000")]` |

GDAC adds `long, env` to fields without a `#[conf(...)]` attribute. Include them yourself when customizing a field. Field doc comments become CLI help. A `bool` is a switch such as `--tls`. Set `APP_TLS=false` to turn off a Lua `tls = true` through the environment. Use `#[conf(repeat, long, env)]` for repeatable list flags. [conf field options](https://docs.rs/conf/0.4.5/conf/trait.Conf.html#field-level-attributes)

`gdac::parse()` reads args and env, plus Lua when you pass `--config FILE`. Use `gdac::parse_with_file` to select a fallback file.

| Call | File selection |
| --- | --- |
| `gdac::parse_with_file(Some(path))` | `--config FILE`, then `path` |
| `gdac::parse_with_file(None)` | `--config FILE`, then `APP_CONFIG`, then the `vs-dir` location of `.vs/config.lua` |

`APP_CONFIG` follows the struct's env prefix. Without an explicit prefix, `Server` uses `SERVER_`. That variable and `--config` are reserved for selecting a file. `vs-dir` checks `.vs` under `VS_DIR_BASE`, the working directory, the Git root, the Cargo crate root, and finally home. It can create the selected directory. When the discovered file is absent, GDAC proceeds with args and env. An explicit path must exist and resolves relative to the working directory.

Both parse helpers print errors and exit. To handle errors in Rust, import `gdac::Config` and use `Server::builder().discover_lua_file().try_parse()` or set a fallback with `.lua_file(path)`.

## Load richer Lua values

The [service example](gdac/examples/service.rs) skips CLI layering and loads a regular Serde schema with `from_file`. Its [Lua file](gdac/examples/service.lua) generates workers, includes a map of labels, and selects logging outputs with a tagged enum. `TryFrom` checks that the port range starts before it ends.

```sh
cargo run --example service
```

Point it at the [invalid config](gdac/examples/service_invalid.lua) to see a schema error. This command exits with an error naming the `port_range` field.

```sh
cargo run --example service -- gdac/examples/service_invalid.lua
```

Use string keys for Rust structs and maps and consecutive indices starting at 1 for lists. Lua strings, integers, floats, and booleans keep their types. Use `8080` for a Rust integer. Missing values can use `Option` or Serde defaults. See the crate doctest for [inline Lua with `from_str`](gdac/src/lib.rs).

With `#[gdac::config]`, standard `#[serde(...)]` attributes apply to direct Serde loading. The layered loader uses `conf` rules. Put layered defaults in `#[conf(default_value = "...")]` and cross-field checks in `#[conf(validation_predicate = validate)]`. Both paths can call the same Rust validation function.

## Call Rust from Lua

The [defaults example](gdac/examples/defaults.rs) registers a Rust object before loading [defaults.lua](gdac/examples/defaults.lua). Lua reads `defaults.host` and calls `defaults:port(80)`, then returns the resulting values in its config table.

```sh
cargo run --example defaults
```

Use `from_file_with`, `from_str_with`, or a config builder's `.setup(...)` to install userdata or functions. The example uses `mlua`'s userdata macros. App code can also implement `UserData` directly.

**Load trusted Lua only.** GDAC executes scripts, and Lua code can perform I/O, run processes, and call the Rust functions you register. Each load starts with a fresh interpreter.

## Development

```sh
cargo fmt --all -- --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p gdac --no-default-features
```

The default `config` feature enables the wrapper macro, CLI, env, and file discovery. Lua-only users can disable it and use the direct Serde loaders. [Gen 2 design notes](docs/gen2-notes.md)

## License

The workspace manifest declares MIT, and [LICENSE](LICENSE) contains the GNU GPL v3 text. This discrepancy is unresolved.
