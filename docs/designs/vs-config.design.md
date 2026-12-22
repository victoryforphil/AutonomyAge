---
title: vs-config
type: design
status: active
---

# vs-config

Use one typed Rust struct for startup settings. Field definitions carry defaults,
help, and input naming so applications can accept flags, environment variables,
and structured files without maintaining separate schemas.

## Application API

```rust
#[vs_config::config]
struct ServerArgs {
    /// TCP port to listen on.
    #[vs_config::field(short, default = 3000)]
    port: u16,
}

let args: ServerArgs = vs_config::parse();
```

The macro implements `Config` and adds Serde deserialization. The binary name
sets the environment prefix unless the struct sets `env_prefix`. The field
above accepts `-p`, `--port`, and `SERVER_PORT` in a binary named `server`.
The same definition supplies help and fallback values.

| Entry point | Source selection |
| --- | --- |
| `parse()` | Process argv and env, with `--config` when a parser feature is enabled. |
| `parse_with_file(Some(path))` | Same, with the path as the fallback when `--config` is absent. |
| `parse_with_file(None)` | Same, with `<PREFIX>CONFIG` or optional discovery as a fallback. |
| `from_files(paths)` | Explicit file layers plus defaults and validation. |
| `Loader::new().files(paths).try_load()` | Explicit layers with process or injected argv and env. `--config` replaces the file list. |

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

Clap's public builder parses flags and handles help before any file work.
The macro records input names and Serde keys on the authored struct. The loader
merges file, environment, and CLI values, fills defaults, then deserializes and
validates the result. JSON, YAML, Lua, and directory discovery are independent
Cargo features.

The public builder lets applications depend on `vs-config` alone. GDAC's
`conf` integration requires a direct `conf` dependency and a hidden parser
API to inspect file selection. `vs-config` takes the startup interface and
precedence lessons from GDAC while keeping those implementation choices local.

## Protobuf schemas

Applications with a shared schema can add `vs-config-build` as a build
dependency and call `vs_config_build::compile_proto("proto/broker.proto")`.
It reads comments, defaults, and typed options from the schema and emits
ordinary Rust structs with `vs-config` attributes. The compiler is bundled
through `protox`; the generated types use Prost. CLI and env remain the default
for the example, and the Lua demo enables its parser explicitly.
See the [build helper](../../libs/vs-config/build/README.md) and
[GDAC experiment](https://github.com/victoryforphil/gdac/pull/4).

## Integration

The broker TCP binaries preserve `-a`, `-p`, `--address`, `--port`, and their
defaults. The Zenoh broker demos also use `vs-config` and retain their flags
and positive timeout requirement. The Zenoh lab loads its shared settings
through the same path and uses the loader's Clap matches to route `send` and
`recv`. These programs gain environment overrides. Directory and logging
policy stay with their owning crates.

The [hello example](../../libs/vs-config/examples/hello.rs) shows the minimal
parser. The [layered example](../../libs/vs-config/examples/layered/main.rs)
combines nested settings from YAML, JSON, and a Lua file backed by Rust userdata.
Environment overrides come from the process environment.

## Reference

GDAC's notes record the working user experience, parser integration pitfalls,
and precedence decisions. `vs-config` is an independent implementation with
AutonomyAge's workspace layout and existing programs as its first consumers.
[GDAC Gen 2 notes](https://github.com/victoryforphil/gdac/blob/main/docs/gen2-notes.md)
