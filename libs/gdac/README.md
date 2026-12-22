# gdac

Configure Rust structs with Lua 5.4. Write the schema with Serde, compute values in Lua, and return one table. `gdac` runs the script in a fresh interpreter and returns an owned `T: DeserializeOwned`.

**Only load trusted scripts.** This is executable code, not a sandbox. Scripts can access files, run processes, or loop indefinitely. A fresh interpreter isolates Lua globals, not external side effects.

## Quick start

Use a current stable Rust toolchain and a C compiler. `mlua` builds Lua from vendored source. For an application beside this checkout, add the dependencies below.

```toml
[dependencies]
gdac = { path = "../gdac/gdac" }
serde = { version = "1", features = ["derive"] }
```

Save this script as `config.lua`.

```lua
local base = 8000
return { port = base + 80 }
```

```rust
use serde::Deserialize;

#[derive(Deserialize)]
struct Server {
    port: u16,
}

fn main() -> gdac::Result<()> {
    let server: Server = gdac::from_file("config.lua")?;
    assert_eq!(server.port, 8080);
    Ok(())
}
```

Run the application from the directory containing `config.lua`. Files must be UTF-8. Relative paths resolve from the process working directory. For Lua source embedded in Rust, use `gdac::from_str`. [Embedded string example](gdac/examples/embedded.rs)

## One struct for Lua, args, and env

`#[gdac::config]` adds Serde deserialization and GDAC's Clap-backed flags. For a struct that already derives `serde::Deserialize`, add `gdac::Config` to its derive list and put `#[gdac(env_prefix = "APP_")]` on the struct.

```rust
#[gdac::config(env_prefix = "APP_")]
struct Server {
    host: String,
    /// TCP port to listen on.
    port: u16,
    #[serde(default)]
    tls: bool,
}

fn main() {
    let server: Server = gdac::parse_with_file(None);
    println!("{}:{}, tls: {}", server.host, server.port, server.tls);
}
```

`parse_with_file` picks `--config FILE` first, then a supplied `Some(&Path)`. With `None`, it checks `APP_CONFIG`, using the same prefix as the field env vars, and then looks for `config.lua` under the `vs-dir` application directory. `vs-dir` uses `.vs` under `VS_DIR_BASE`, the launch directory, the Git or Cargo crate root, or home. `gdac::parse::<Server>()` reads Lua only when you pass `--config`. Both functions handle `--help` before reading Lua and exit on errors.

For more control, import `gdac::Config` and use `Server::builder()`. Set a fallback file with `.lua_file(path)` or `.discover_lua_file()`, register userdata with `.setup(...)`, and call `.try_parse()` to handle errors yourself.

The layered example takes the host from the CLI, the port from the environment, and TLS from Lua in one run. It prints `https://0.0.0.0:8200`.

```sh
APP_PORT=8200 cargo run --example layered -- --config gdac/examples/layered.lua --host 0.0.0.0
```

- A CLI flag wins over its environment variable, then Lua, then Serde defaults. Missing required fields and Serde validation are checked after the sources are combined.
- `port` can come from `--port 9000`, `APP_PORT=9000`, or `port = 9000` in Lua. With no explicit env prefix, GDAC uses the struct name in `SCREAMING_SNAKE_CASE` followed by `_`.
- Scalar overrides support booleans, strings, paths, integers in Lua's signed 64-bit range, floats, and `Option` of those types. Use `--tls` or `--tls=false` for a scalar boolean. `Vec` of scalar types accepts repeated flags or comma-delimited env values. A list override replaces the whole list.
- Nested structs and other complex fields can come from Lua. `#[gdac(skip)]` leaves a supported field available to Serde without exposing an arg or env var. `#[serde(rename)]`, `rename_all`, and aliases affect the Lua keys. Flag and env names come from Rust field names.
- Use `.args(...)` and `.env(...)` on the builder for explicit inputs in tests. The default `config` feature includes this API. Lua-only clients can disable default features.

## Lua to Serde

- Use an explicit `return`. Assigning a global named `config`, returning `nil`, returning a scalar, or returning multiple values does not supply one table.
- Use string keys for structs and maps. Only stored entries count, not fields supplied by `__index`. Serde ignores unknown fields by default; use `#[serde(deny_unknown_fields)]` to catch typos.
- Use consecutive integer keys starting at 1 for sequences and tuples. Mixed keys, holes, and zero-based indices are errors. An empty table works for either a directly requested map or sequence; when Serde asks to infer the shape, it is a map.
- `nil` removes a key. Missing `Option` fields become `None`; use `#[serde(default)]` for other optional settings. A trailing `nil` in an array leaves no entry to deserialize.
- Lua integers, floats, booleans and UTF-8 strings keep their types. For `u16`, use `80`, not `80.0` or `"80"`. Serde checks the integer range.
- Unit enum variants can use strings; payload variants can use a single-key table. Serde attributes such as `tag`, `rename_all` and `try_from` work on the Rust side.
- Functions and threads are not configuration data. Tables may be shared, but cycles and nesting beyond 64 tables are rejected.

## Rust-backed values in Lua

Use `from_file_with` or `from_str_with` to register Rust userdata before a script runs. Implement `gdac::mlua::UserData` directly or derive it with `mlua`'s `macros` feature. GDAC calls the setup closure once on the same fresh interpreter that runs the script.

```rust
let service: Service = gdac::from_file_with("defaults.lua", |lua| {
    lua.globals().set("defaults", defaults)
})?;
```

The runnable example uses `#[derive(mlua::UserData)]` with `#[lua(get)]` to expose `defaults.host`. `#[mlua::userdata_impl]` registers `defaults:port(80)` as a Rust method. Return their Lua values inside the config table so Serde can build the Rust struct. A userdata value in a config field produces a deserialization error. [Rust registration](gdac/examples/defaults.rs) · [Lua script](gdac/examples/defaults.lua)

## Failures

Match `gdac::Error` to distinguish `Read` (path and I/O error), `Setup` (the setup closure failed), `Lua` (compilation or execution), `Return` (wrong count or type), and `Deserialize` (data or schema). The latter exposes `source.path()` and `source.inner()`. A path such as `ports[1]` points to the **second** element: Serde indices start at zero. Lua syntax and runtime errors can include script lines; schema errors refer to the resulting data, not Lua source lines.

## Run the examples

Run these commands from the workspace root.

```sh
cargo run --example server
cargo run --example server -- gdac/examples/server.lua
cargo run --example cluster
cargo run --example outputs
cargo run --example defaults
cargo run --example layered -- --config gdac/examples/layered.lua --port 9000 --tls=false
cargo run --example validation
cargo run --example diagnostics
cargo run --example embedded
```

- `server` defaults TLS to false and rejects unknown fields. Pass your own file path to try another configuration. [server.lua](gdac/examples/server.lua)
- `cluster` generates a worker list and a label map in Lua. [cluster.lua](gdac/examples/cluster.lua)
- `outputs` selects tagged enum variants with optional rotation settings. [outputs.lua](gdac/examples/outputs.lua)
- `defaults` calls a Rust-backed object to set a service host and compute two ports. [defaults.lua](gdac/examples/defaults.lua)
- `layered` combines CLI flags and environment variables with values computed in Lua. [layered.rs](gdac/examples/layered.rs) · [layered.lua](gdac/examples/layered.lua)
- `validation` checks a cross-field constraint with `TryFrom`. [Valid config](gdac/examples/validation.lua) · [Invalid config](gdac/examples/validation_invalid.lua)
- `diagnostics` loads intentionally invalid scripts and reports syntax, runtime, return-value, and field errors. [Lua fixtures](gdac/examples/diagnostics/)
- `embedded` passes an inline Lua string to `from_str`. [embedded.rs](gdac/examples/embedded.rs)

## Development

```sh
cargo fmt --all -- --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

## Experiment using `conf`

`LuaDocument` evaluates a file and presents its returned table as a Serde deserializer. This lets `conf` supply the CLI and env layers with `ConfBuilder::doc`. The same `layered.lua` used by GDAC's native example supplies TLS in the command below. The CLI supplies the host and the environment supplies the port. It prints `https://0.0.0.0:8200`.

```sh
APP_CONFIG=gdac/examples/layered.lua APP_PORT=8200 cargo run --example conf_adapter -- --host 0.0.0.0
```

Without `APP_CONFIG`, the example loads `config.lua` from the same `vs-dir` location as `gdac::parse_with_file(None)`. For scripts that call Rust userdata, register it with `LuaDocument::from_file_with(path, setup)`. `conf` uses its own field metadata and validation. A shared struct needs `conf` names and defaults defined in addition to any ordinary Serde attributes. The experiment tests that `#[serde(default)]` and struct-level `#[serde(try_from)]` are applied by the native Serde loader only. It also prepares the document before calling `conf` to parse arguments, so Lua runs before `conf` can handle `--help`.

`conf` is a development dependency for the example and integration tests. [Rust example](gdac/examples/conf_adapter.rs) · [Comparison tests](gdac/tests/conf_adapter.rs)

## License

The workspace manifest declares MIT, and [LICENSE](LICENSE) contains the GNU GPL v3 text. This discrepancy is unresolved.
