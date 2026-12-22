# vs-config-build

Define `vs-config` settings in one Protobuf schema and use them as ordinary Rust
structs. The [example](../examples/proto) is a complete application.

```toml
[dependencies]
prost = "0.14"
vs-config = { path = "../vs-config" }

[build-dependencies]
vs-config-build = { path = "../vs-config/build" }
```

```rust,ignore
// build.rs
fn main() -> vs_config_build::Result<()> {
    vs_config_build::compile_proto("proto/broker.proto")
}

// src/main.rs, named after the schema's package
include!(concat!(env!("OUT_DIR"), "/broker.rs"));
```

`protoc` is not needed. Only the build script depends on the Protobuf compiler.

Run the example with the schema defaults and a Lua overlay:

```sh
cargo run -p vs-config-proto-example -- --help
cargo run -p vs-config-proto-example --features lua -- \
  --config libs/vs-config/examples/proto/config.lua -p 9000
```

## Schema

| proto2 | Setting |
| --- | --- |
| Comment | Help text |
| `required` | Plain field that some source must supply |
| `required` with `[default = 7000]` | Plain field with a fallback |
| `optional` | `Option` |
| `repeated` | `Vec`, empty when absent |
| `required` message | Nested group |

As in any `vs-config` struct, an absent `required bool` is `false`. A switch with
`[default = true]` turns off with `--name=false`.

Import `vs_config.proto`, which is bundled, for the remaining options:

| Option | Effect |
| --- | --- |
| `option (vs_config.config).env_prefix = "APP_"` | Replace the prefix derived from the binary name |
| `option (vs_config.config).validate = "Args::check"` | Check merged settings with a Rust function |
| `[(vs_config.field).short = "p"]` | Add a short flag |

Define all messages at the top level of one file. Imported messages, cycles, maps,
oneofs, enums, bytes, and optional or repeated groups fail the build.

Prost also derives `Default`, which uses zero values for required fields without
a default. Loading still reports those fields as missing.
