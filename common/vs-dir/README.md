# vs-dir

Resolve and create one application's project and user directories.

`DirLocator` keeps one resolution path for an application and its subdirectories:

```text
configured ENV base/.dot
→ cwd/.dot
→ Git root/.dot
→ Cargo crate root/.dot
→ HOME/.dot
```

An explicit environment override takes precedence even if the directory needs
to be created. Otherwise, the first existing project directory wins, with
`HOME` and then `USERPROFILE` as the home base. `app_dir_path()` only resolves
the path. `app_dir()`, `logs_dir()`, and `data_dir()` create directories on demand.

## Usage

```sh
cargo add vs-dir
```

```rust,no_run
use std::path::Path;
use anyhow::Result;
use vs_dir::{DirConfig, DirLocator};

fn main() -> Result<()> {
    let config = DirConfig::new(".vs").with_env("VS_DIR_BASE");
    let locator = DirLocator::new(config, Path::new("."))?;

    println!("app={}", locator.app_dir()?.display());
    println!("logs={}", locator.logs_dir()?.display());
    println!("data={}", locator.data_dir()?.display());
    Ok(())
}
```

Use one dot-prefixed name such as `.vs` for the application directory.
An environment value supplies the base directory. Empty values are ignored
and relative values resolve against the directory passed to `DirLocator::new`.

Use `with_exact_path(path)` to override the final application path, including
for callers whose command-line flag names the app directory itself. It wins
over the environment base and does not append the dot component. Relative
overrides resolve against the locator's working directory. Use `resolve()` to
inspect the path and its source without creating it.

## Cargo features

| Feature | Default | Behavior |
| --- | --- | --- |
| None | — | Directory lookup and creation are available in every build. |
