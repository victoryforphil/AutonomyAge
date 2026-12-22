# vs-config

Define startup settings in one Rust struct and load them from flags, environment
variables, and optional JSON, YAML, or Lua files.

```rust
#[vs_config::config]
struct Args {
    /// Port to listen on
    #[vs_config::field(short, default = 3000)]
    port: u16,
}

fn main() {
    let args: Args = vs_config::parse();
    println!("{}", args.port);
}
```

In a binary named `broker_tcp_server`, `port` accepts `-p`, `--port`, and
`BROKER_TCP_SERVER_PORT`. Doc comments become `--help` text. Applications need
no direct Clap or Serde dependency.

To define settings in a Protobuf schema instead, use [vs-config-build](build).

```sh
HELLO_NAME=Ada cargo run -p vs-config --example hello
cargo run -p vs-config --example layered --all-features -- --help
APP_WORKERS_MAX=20 cargo run -p vs-config --example layered --all-features -- -p 9000
```

## Priority

Flags, then environment variables, later files, earlier files, and Rust defaults.
Maps merge by key. Lists, scalars, and an explicit null replace the earlier value.
Types are checked once, after merging, so a flag also hides an invalid variable.

## Loading

| Call | Files |
| --- | --- |
| `parse()` | `--config FILE` |
| `parse_with_file(Some(path))` | `--config FILE`, else `path` |
| `parse_with_file(None)` | `--config FILE`, else `<PREFIX>CONFIG`, else discovery |
| `from_files(paths)` | `paths` in order, without flags or environment |
| `Loader::new().files(paths)` | `--config FILE`, else `paths` in order |

The parse functions print an error and exit with status 2. `from_files` and
`Loader::try_load` return a typed `Error` with the field and its source. Help
and flag syntax are handled before any file is read. Named files must exist.

| Feature | Adds |
| --- | --- |
| `json`, `yaml`, `lua` | The format, chosen by file suffix, and `--config` |
| `discovery` | The first `.vs/config.{lua,yaml,yml,json}`, located by `vs-dir` |

All are off by default. Discovery checks the resolved `.vs` path without
creating directories. Building Lua needs a C compiler.

**Load trusted Lua only.** Scripts can access files and run programs. Use
`Loader::lua_setup` to give them Rust userdata, as the
[layered example](examples/layered/main.rs) does.

## Struct options

| `#[vs_config::config(...)]` | Effect |
| --- | --- |
| `env_prefix = "APP_"` | Replace the prefix. It defaults to the binary name, or the package name in a library |
| `defaults` | Fill missing values from the struct's `Default`, including inside groups |
| `validate = Self::check` | Check merged settings with `fn(&Self) -> Result<(), E>` |
| `command = \|cmd\| cmd.version("1.0")` | Customize the Clap command |

With `defaults`, nested types must implement `Serialize`. The macro adds it to
config structs that also use `defaults`.

## Field options

| `#[vs_config::field(...)]` | Effect |
| --- | --- |
| `short`, `short = 'x'` | Add a short flag |
| `long = "name"`, `env = "NAME"` | Use this exact name. `false` removes it |
| `default = 3000`, `default = "127.0.0.1"` | Typed expression, or text parsed like a flag |
| `default` | Use the type's `Default` |
| `nested` | Group another config struct as `--listen-port` and `APP_LISTEN_PORT` |
| `nested, prefix = "http"` | Rename the group's flags and variables. `""` removes the segment |
| `file_only` | Accept the field from files only, such as a map |
| `arg = \|arg\| arg.hide(true)` | Customize the Clap argument |

- An absent `bool` is `false`, a `Vec` is empty, and an `Option` is `None`.
- `--verbose` turns a switch on. `--verbose=false` overrides a file or variable.
- Repeat a list's flag for each item. Separate items with commas in a variable.
- For a positional argument, use `long = false, arg = |arg| arg.index(1)`.

Values are parsed by Serde, so custom types work everywhere with `Deserialize`
or `#[serde(deserialize_with = "...")]`. `rename`, `rename_all`, `alias`, `skip`,
and `deny_unknown_fields` are supported. When deriving Serde on another type
without a direct dependency, add `#[serde(crate = "vs_config::serde")]`.

## Tradeoffs

- The frontend is Clap's public builder. `conf` was considered, but its derive
  requires every application to depend on `conf` directly, and locating
  `--config` before reading files needs its hidden parser API.
- A type that accepts any value, such as an untagged enum, sees flags and
  variables as strings. Use `nested, prefix = ""` in place of `serde(flatten)`.
- Flag and environment values must be UTF-8.
- Clap rules added with `arg`, such as `required` or `conflicts_with`, only see
  flags. Use `validate` for rules that cover every source.
- Help shows literal defaults. Describe computed ones, and those from
  `defaults`, in the doc comment.
- Cargo unifies features, so a workspace-wide build with a format enabled adds
  `--config` to every program. The name is always reserved.
- `.env` files are not loaded.
