---
title: GDAC
type: design
status: active
---

# GDAC

Use one typed Rust struct for startup settings. Field definitions carry defaults,
help, and input naming so applications can accept flags, environment variables,
and structured files without maintaining separate schemas.

## Application API

```rust
#[gdac::config(env_prefix = "SERVER_")]
pub struct ServerArgs {
    /// TCP port to listen on.
    #[gdac::field(conf(short, long, env), default = 3000)]
    port: u16,
}

let args: ServerArgs = gdac::parse();
```

The macro implements `Config` and adds Serde deserialization. A struct name
sets the environment prefix by convention. The explicit prefix above gives
the field `-p`, `--port`, and `SERVER_PORT`. Consumer crates declare `conf`
alongside GDAC to support the generated derive.

| Entry point | Source selection |
| --- | --- |
| `parse()` | Process argv and env, with `--config` when a parser feature is enabled. |
| `parse_with_file(Some(path))` | Same, with the path as the fallback when `--config` is absent. |
| `parse_with_file(None)` | Same, with `<PREFIX>CONFIG` or optional discovery as a fallback. |
| `from_files(paths)` | Explicit file layers deserialized with Serde. |
| `ServerArgs::builder().files(paths).try_parse()` | Explicit layers with process or injected argv and env. `--config` replaces the file list. |

## Requirements

- Make CLI and environment input the default. Expose a typed parse call and keep
  built-in help available before reading files or running Lua.
- Give ordinary fields a long flag and an environment variable by convention.
  Allow short flags, explicit names, nested groups, and validation when needed.
- Use ordinary Rust field types and preserve direct Serde loading for
  applications that only need configuration files.
- Keep parsers and `vs-dir` behind feature flags so a CLI-only binary needs
  neither file formats nor filesystem discovery.
- Retain existing CLI spellings and defaults when migrating AutonomyAge
  programs.

## Input layers

| Highest priority first | Behavior |
| --- | --- |
| CLI flags | Apply explicitly supplied values. |
| Environment | Apply variables named by the field or the application prefix. |
| Files | Load explicit paths in caller order. Later files override earlier files. |
| Rust defaults | Use typed fallbacks for fields omitted from every source. |

Multiple files can use different enabled formats. Nested maps merge by key.
Lists and scalar values replace the earlier value. Applications choose their
global-to-project file order explicitly so every deployment can see which
files participate.

Single-file selection can use a command-line override, an application path, an
environment override, or optional `vs-dir` discovery. Missing explicit paths are
errors. An absent discovered file leaves CLI and environment input available.
Use JSON or YAML for data-only files. Lua accepts executable configuration and
is intended for trusted scripts.

## Implementation

`conf` provides typed CLI and environment parsing. GDAC checks help and file
selection first, merges file input over any Rust default document, and passes
the document to `conf` for precedence and validation. JSON, YAML, Lua, and
directory discovery are independent Cargo features. The discovery feature uses
the workspace's `vs-dir` and leaves missing directories alone.

## Protobuf schemas

Applications with a shared schema can add `gdac-build` as a build
dependency and call `gdac_build::compile_proto("proto/broker.proto")`.
It reads comments, defaults, and typed options from the schema and emits
ordinary Rust structs with GDAC attributes. The compiler is bundled
through `protox`, and the generated types use Prost. CLI and env remain the default
for the example, and the Lua demo enables its parser explicitly.
See the [Protobuf guide](../../common/gdac/docs/proto-config-experiment.md).

## Integration

The broker TCP binaries preserve `-a`, `-p`, `--address`, `--port`, and their
defaults. The Zenoh broker demos also use GDAC and retain their flags
and positive timeout requirement. The Zenoh lab loads its shared settings
through the same path and adds `send` and `recv` routing to the generated CLI.
These programs retain their environment variable names. Directory and logging
policy stay with their owning crates.

The [examples](../../common/gdac/README.md) cover a hello app, nested settings,
ordered file overlays, Lua userdata, and Protobuf generation.

## Reference

The [Gen 2 notes](../../common/gdac/docs/gen2-notes.md) record the configuration
workflow, parser integration, and precedence decisions from the standalone project.
