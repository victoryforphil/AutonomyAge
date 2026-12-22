---
title: vs-config
type: design
status: active
---

# vs-config

Use one typed Rust struct for startup settings. Field definitions carry defaults,
help, and input naming so applications can accept flags, environment variables,
and structured files without maintaining separate schemas.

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

## Integration

Migrate the broker TCP client and server on `main`, keeping `-a`, `-p`,
`--address`, `--port`, and their current defaults. Those programs gain
environment overrides. Library-specific settings such as `vs-dir`'s directory
policy stay with their owning crate.

Use the examples to show the minimal parser, nested file layering, and a Lua
file backed by Rust. Environment overrides come from the process environment.
Shell fixtures provide repeatable example runs.

## Reference

GDAC's notes record the working user experience, parser integration pitfalls,
and precedence decisions. `vs-config` is an independent implementation with
AutonomyAge's workspace layout and existing programs as its first consumers.
[GDAC Gen 2 notes](https://github.com/victoryforphil/gdac/blob/main/docs/gen2-notes.md)
