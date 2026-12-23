---
title: GDAC Gen 2 notes
type: notes
status: active
---

# GDAC Gen 2 notes

Define one typed Rust config and load it from a Lua, YAML, or JSON file, CLI flags, and environment variables. Start with the `#[gdac::config]` macro and `let args: ServerConfig = gdac::parse_with_file(None);`. Keep direct Serde loading available for apps that only need a file.

## Product decisions

- Keep the main app example to one public config struct and one parse call. Use `gdac::parse()` for argv and env with an optional `--config` flag. Use `gdac::parse_with_file(Option<&Path>)` when the app expects a file.
- Resolve the file from `--config`, then an explicit `Some(path)`. With `None`, check the app's prefixed `CONFIG` env var, then look for `.vs/config.*` if `discovery` is enabled. Use the runtime locator when an app needs automatic file selection outside a Cargo checkout.
- Resolve values in the order CLI, env, files, the optional Rust default document, then `conf` field defaults. Keep `-h` and `--help` usable without reading files, evaluating `Default`, or running setup. Keep builder methods for explicit test inputs, error handling, and Rust userdata.
- Use three runnable crates under `examples/`. `hello` shows the shortest `gdac::parse()` setup. `server` adds nested settings, defaults, range validation, and optional file formats. Its `.test.env` is a shell fixture for testing environment overrides. `lua-userdata` shows Lua calling an object supplied by Rust. Inline Lua stays in the crate doctest.
- Name example types for the app or module they configure, such as `HelloArgs` or `ServerConfig`. Give the server and Lua userdata demos an `args.rs` file for the config type. Keep `HelloArgs` in `main.rs` so the smallest example fits in one file.
- Use GDAC's wrapper for CLI, env, and file input in the server and Lua userdata demos. In the userdata demo, `ServiceConfig` also derives `mlua::UserData` so the setup hook can give Lua `ServiceConfig::default()` directly. Use `#[gdac::field(...)]` to pass options to the underlying derives.

## Why `conf`

The first GDAC loader generated Clap flags and merged source values into a Lua table. [PR #3](https://github.com/victoryforphil/gdac/pull/3) tested using `conf`'s builder with GDAC's Lua table deserializer. It preserved CLI and env layering and showed where the libraries differ. PR #3 was merged into [PR #2](https://github.com/victoryforphil/gdac/pull/2), and the wrapper adopted `conf` as the default CLI frontend.

- `conf` builds on Clap for flags and help and provides its own configuration defaults and validation. Standard `#[serde(...)]` attributes still control `from_file` and `from_str`. Use `#[conf(validation_predicate = validate)]` for checks on layered settings, and call the same Rust validator from Serde if both paths need it.
- Upstream `Conf` code generation currently needs a public config struct and a direct `conf` dependency because it refers to `::conf`. The wrapper hides its generated CLI helper type and keeps the Lua document adapter internal.
- Reuse the generated argument parser to find `--config` before evaluating Lua. Reading the matched argument avoids treating a literal `--config` value passed to another option as a file instruction. `conf` is pinned to 0.4.5 because this preflight uses its hidden parser API.
- `conf` takes one Serde document per parse. Ordered file layering merges the files before handing the resulting document to `conf`.

## Review feedback

- Astra recommended keeping the wrapper type out of the module namespace, checking the parsed flag value, and using `conf` as a direct dependency until upstream supports crate-path overrides.
- Claude Opus confirmed the three-example sequence and found an option collision that could panic. File-selection flags and env names are now checked before building the parser. Help names the expected values, and service validation failures show the field path in a readable error.
- An absent discovered `config.lua` leaves args and env available. An explicitly named file still returns a read error if it is missing. `vs-dir` can create the selected directory and uses the real process environment during discovery, even when builder env inputs are injected for tests.

## Format source experiment

- Astra 6 built the JSON, TOML, and YAML prototype on `vfp/agent/gdac-formats` at `f62d3ff`. The example and `FORMAT_EXPERIMENT.md` are in that worktree.
- A `DocumentSource` lends each format's native Serde deserializer to a generic consumer. The same consumer works with Lua and can hand the document to `conf`. This avoids a shared JSON value tree and preserves format details such as TOML datetimes. The parser dependencies are opt-in.
- The consumer API adds boilerplate, and text documents reparse when consumed again. Try putting the consumer inside GDAC's builder before making the trait part of the default public API. Keep selection and precedence in the same place as the current Lua path.
- A separate UX question is whether upstream can support a crate-path override so apps can use `#[gdac::config]` with only the GDAC dependency.

## File formats

YAML and JSON shipped from the prototype above. TOML did not.

- `config` is the sole default feature and enables CLI and env. `lua`, `yaml`, and `json` opt in to their parsers independently. `discovery` adds `vs-dir` for automatic `.vs` lookup. Explicit file paths through `--config`, the builder, or the config env var work with a parser feature alone. The userdata example opts into `mlua`'s macros in its own manifest.
- The file suffix selects the format, so there is no public format or document type. The prototype's `DocumentSource` and `DocumentConsumer` traits became an internal `Consumer`.
- File selection rejects unknown suffixes, including in `from_file`. A path without a suffix is still Lua when enabled, for inputs such as `/dev/stdin`. Use `from_file_with` to load trusted Lua from a custom suffix. That function, `from_str`, and `from_str_with` are always Lua.
- The general builder methods are `file` and `discover_file`. The Lua-named methods remain as compatibility aliases. Automatic discovery uses a fixed order with Lua first and skips directory lookup entirely when no formats are enabled.
- `conf` expects a parsed value tree. After a bad value it keeps reading, and it leaves duplicate and unknown values unread. With a streaming parser that hides the real error behind a later syntax error. `config/overlay.rs` skips unread values and stops at the first document error, which also keeps the field path and line. Lua is a value tree and still lets `conf` report several errors at once.
- JSON and YAML failures reuse `Error::Deserialize` with the parser's message as text, so no parser types are in the public API. `Error` is now non-exhaustive because its Lua variants depend on a feature.
- Astra reviewed format dispatch, parser isolation, and legacy Lua behavior. The review caught the unknown-suffix fallback in `from_file`, directory lookup in a config-only build, and the missing Lua builder methods.

## Ordered files

- Pass paths to `gdac::from_files` for direct Serde loading or to `.files(...)` on the CLI/env builder. The caller orders the layers, for example home config first and project config second. Filename suffixes can differ when the corresponding formats are enabled.
- Merge nested maps by key and let the later value replace earlier scalars and sequences. Deserialize the final document so partial files can supply different pieces of the same config. CLI and environment values still have priority over the file layer. The server demo exposes the ordered list through `APP_CONFIG_FILES`.
- `#[gdac::config(defaults)]` seeds that merge with the serialized Rust `Default` before the files. A script can leave fields out and GDAC will fill them from the base. Lua userdata access to defaults is optional and uses the same Rust type in the example.

## Ideas to explore

- Add `--explain-config` to show each field's winning source with sensitive values redacted.
- Add `--init-config` to write a starter file from defaults and field help when the schema exposes them.

## Editor completion

- In Zed, set `lsp.rust-analyzer.initialization_options.cargo.features` to `["gdac-example-lua-userdata/lua"]` to include the Lua userdata binary in Rust analysis. Rust-analyzer then completes macro-generated methods such as `ServiceConfig::builder()` and the fields on its parsed result. [Zed Rust support](https://zed.dev/docs/languages/rust)
- LuaLS completes the injected userdata from a `---@meta` definition file and the returned config table from a `---@type` annotation. The two Lua types can expose different members even when they share one Rust struct. [Example definitions](../examples/lua-userdata/types/service.d.lua) · [LuaLS definition files](https://luals.github.io/wiki/definition-files/)
- For future generated stubs, `mlua-extras` can emit definitions from typed userdata registrations. Generating file config shapes needs separate Serde-aware metadata, such as Schemars. [mlua-extras](https://docs.rs/crate/mlua-extras/12.0.0) · [Schemars](https://docs.rs/schemars/latest/schemars/)
