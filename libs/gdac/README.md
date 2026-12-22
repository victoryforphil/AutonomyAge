# gdac

Configure Rust structs with Lua 5.4. Write the schema with Serde, compute values in Lua, and return one table. `gdac` runs the script in a fresh interpreter and returns an owned `T: DeserializeOwned`.

**Only load trusted scripts.** This is executable code, not a sandbox. Scripts can access files, run processes, or loop indefinitely. A fresh interpreter isolates Lua globals, not external side effects.

## Quick start

Use a current stable Rust toolchain and a C compiler. `mlua` builds vendored Lua; no system Lua installation is needed. For an application beside this checkout, add:

```toml
[dependencies]
gdac = { path = "../gdac/gdac" }
serde = { version = "1", features = ["derive"] }
```

```rust
use serde::Deserialize;

#[derive(Deserialize)]
struct Server {
    port: u16,
}

fn main() -> gdac::Result<()> {
    let server: Server = gdac::from_str("local base = 8000; return { port = base + 80 }")?;
    assert_eq!(server.port, 8080);
    Ok(())
}
```

For files, use `gdac::from_file(path)` with the same type annotation. Files must be UTF-8. Lua resolves relative file paths from the process working directory, not the script directory. See [server.rs](gdac/examples/server.rs) and [server.lua](gdac/examples/server.lua).

## Lua to Serde

- Use an explicit `return`. Assigning a global named `config`, returning `nil`, returning a scalar, or returning multiple values does not supply one table.
- Use string keys for structs and maps. Only stored entries count, not fields supplied by `__index`. Serde ignores unknown fields by default; use `#[serde(deny_unknown_fields)]` to catch typos.
- Use consecutive integer keys starting at 1 for sequences and tuples. Mixed keys, holes, and zero-based indices are errors. An empty table works for either a directly requested map or sequence; when Serde asks to infer the shape, it is a map.
- `nil` removes a key. Missing `Option` fields become `None`; use `#[serde(default)]` for other optional settings. A trailing `nil` in an array leaves no entry to deserialize.
- Lua integers, floats, booleans and UTF-8 strings keep their types. For `u16`, use `80`, not `80.0` or `"80"`. Serde checks the integer range.
- Unit enum variants can use strings; payload variants can use a single-key table. Serde attributes such as `tag`, `rename_all` and `try_from` work on the Rust side.
- Functions and threads are not configuration data. Tables may be shared, but cycles and nesting beyond 64 tables are rejected.

## Failures

Match `gdac::Error` to distinguish `Read` (path and I/O error), `Lua` (compilation or execution), `Return` (wrong count or type), and `Deserialize` (data or schema). The latter exposes `source.path()` and `source.inner()`. A path such as `ports[1]` points to the **second** element: Serde indices start at zero. Lua syntax and runtime errors can include script lines; schema errors refer to the resulting data, not Lua source lines.

## Run the examples

From the workspace root:

```sh
cargo run --example server
cargo run --example server -- gdac/examples/server.lua
cargo run --example cluster
cargo run --example outputs
cargo run --example validation
cargo run --example diagnostics
```

- `server` loads a file, defaults TLS to false and rejects unknown fields. Replace the path with your own file to try another configuration.
- `cluster` generates nested worker lists and a label map in Lua.
- `outputs` selects tagged enum variants with optional rotation settings.
- `validation` checks a cross-field constraint with `TryFrom`.
- `diagnostics` handles intentionally invalid scripts and prints the failing field path.

## Development

```sh
cargo fmt --all -- --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

## License

The workspace manifest declares MIT, and [LICENSE](LICENSE) contains the GNU GPL v3 text. This discrepancy is unresolved.
