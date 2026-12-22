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

## Lua to Serde

- Use an explicit `return`. Assigning a global named `config`, returning `nil`, returning a scalar, or returning multiple values does not supply one table.
- Use string keys for structs and maps. Only stored entries count, not fields supplied by `__index`. Serde ignores unknown fields by default; use `#[serde(deny_unknown_fields)]` to catch typos.
- Use consecutive integer keys starting at 1 for sequences and tuples. Mixed keys, holes, and zero-based indices are errors. An empty table works for either a directly requested map or sequence; when Serde asks to infer the shape, it is a map.
- `nil` removes a key. Missing `Option` fields become `None`; use `#[serde(default)]` for other optional settings. A trailing `nil` in an array leaves no entry to deserialize.
- Lua integers, floats, booleans and UTF-8 strings keep their types. For `u16`, use `80`, not `80.0` or `"80"`. Serde checks the integer range.
- Unit enum variants can use strings; payload variants can use a single-key table. Serde attributes such as `tag`, `rename_all` and `try_from` work on the Rust side.
- Functions and threads are not configuration data. Tables may be shared, but cycles and nesting beyond 64 tables are rejected.

## Rust-backed values in Lua

Use `from_file_with` or `from_str_with` to register Rust userdata before a script runs. Implement `gdac::mlua::UserData` on the Rust type and pass a setup closure. GDAC calls the closure once on the same fresh interpreter that runs the script.

```rust
let service: Service = gdac::from_file_with("defaults.lua", |lua| {
    lua.globals().set("defaults", defaults)
})?;
```

In the runnable example, `defaults.host` reads a Rust field and `defaults:port(80)` calls a Rust method to compute a port. Return their Lua values inside the config table so Serde can build the Rust struct. A userdata value in a config field produces a deserialization error. [Rust registration](gdac/examples/defaults.rs) · [Lua script](gdac/examples/defaults.lua)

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
cargo run --example validation
cargo run --example diagnostics
cargo run --example embedded
```

- `server` defaults TLS to false and rejects unknown fields. Pass your own file path to try another configuration. [server.lua](gdac/examples/server.lua)
- `cluster` generates a worker list and a label map in Lua. [cluster.lua](gdac/examples/cluster.lua)
- `outputs` selects tagged enum variants with optional rotation settings. [outputs.lua](gdac/examples/outputs.lua)
- `defaults` calls a Rust-backed object to set a service host and compute two ports. [defaults.lua](gdac/examples/defaults.lua)
- `validation` checks a cross-field constraint with `TryFrom`. [Valid config](gdac/examples/validation.lua) · [Invalid config](gdac/examples/validation_invalid.lua)
- `diagnostics` loads intentionally invalid scripts and reports syntax, runtime, return-value, and field errors. [Lua fixtures](gdac/examples/diagnostics/)
- `embedded` passes an inline Lua string to `from_str`. [embedded.rs](gdac/examples/embedded.rs)

## Development

```sh
cargo fmt --all -- --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

## License

The workspace manifest declares MIT, and [LICENSE](LICENSE) contains the GNU GPL v3 text. This discrepancy is unresolved.
