# Protobuf-defined GDAC configuration

Test whether a single `.proto` schema can define an application's configuration
fields and the metadata GDAC needs for CLI, environment, and file input.

The build reads comments, native proto2 defaults, nesting, and custom options
from [broker.proto](../examples/proto-config/proto/broker.proto). It asks Prost
to generate Rust with `#[gdac::config]` and `#[gdac::field]`. The app uses
`gdac::parse()` with the generated `BrokerConfig`. The `gdac-build` companion
crate owns the generator and bundled options schema. It uses `protox` to compile
the schema without an external `protoc`.

## Build setup

Add `gdac-build` under `[build-dependencies]` and put `import "gdac.proto";` in the
schema. The helper resolves the import from its bundled schema. The example's
entire `build.rs` is:

```rust
fn main() -> gdac_build::Result<()> {
    gdac_build::compile_proto("proto/broker.proto")
}
```

Include the generated module with `include!(concat!(env!("OUT_DIR"), "/broker.rs"));`.
The generated types use `gdac`, `conf`, and `prost` as runtime dependencies.
See the [example manifest](../examples/proto-config/Cargo.toml).

## Try it

```sh
cargo run -p gdac-example-proto-config -- --help
BROKER_LISTEN_PORT=7200 cargo run -p gdac-example-proto-config --features lua -- \
  --config examples/proto-config/config.lua --name bench -a 0.0.0.0
```

The second command gets the name and address from flags, port from the
environment, topics and queue size from Lua, and flush interval from the
schema default. Help uses the schema comments and lists the flags, environment
variables, and defaults.

| Schema input | Generated Rust |
| --- | --- |
| Leading comment | Rust doc comment and CLI help |
| `[default = 7000]` | `#[gdac::field(..., default = 7000)]` |
| `required ListenConfig listen` | Nested settings such as `--listen-port` with a `listen` file key |
| `option (gdac.config).env_prefix = "BROKER_"` | `#[gdac::config(env_prefix = "BROKER_")]` |
| `(gdac.field).short = "p"` | A short CLI flag alongside the generated long flag |
| `option (gdac.config).validate = "ListenConfig::validate"` | A validation hook implemented in Rust |

## Findings

- Proto2 `required` fields generate a plain Rust value. GDAC checks whether
  a value is supplied by any layer or a schema default. Proto2 `optional`
  generates `Option<T>`, and repeated scalars become vectors. Nested messages
  use `required` so their own defaults are available when the group is absent.
- The example's defaults apply through GDAC's layered parser. Prost also
  generates its own `Default`, which uses zero values for required scalars
  that lack explicit defaults.
- The port is a `u32` with a Rust range check because Protobuf has no
  `u16`. The experiment supports strings, booleans, numbers, repeated scalars,
  and required message fields. It rejects proto3, enums, bytes, maps, oneofs,
  and nested type declarations.
- Conf 0.4.5 recognizes bare `Option` and `Vec` names. The build normalizes
  those type paths in Prost's generated Rust syntax.

The experiment works as an optional build-time adapter for apps that share a
schema across languages. A typed Rust struct remains the smaller authoring
surface for Rust-only apps. Porting the adapter to `vs-config` can wait for a
consumer that benefits from the shared schema.
See [Prost attribute generation](https://docs.rs/prost-build/latest/prost_build/struct.Config.html)
and [the example](../examples/proto-config/).
