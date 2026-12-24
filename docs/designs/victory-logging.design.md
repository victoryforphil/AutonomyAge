---
title: Victory Logging
type: design
status: active
tags:
  - design
  - logging
---

# Victory Logging

`vs-logging` gives the Victory Suite binaries one process-wide `tracing`
subscriber. The default `log` feature forwards events from crates that still
use the `log` facade.

## Output and filters

- Console: a padded level badge, innermost span (or shortened event target),
  and a message with named fields. Errors present the message, fields, and any
  `hint` or `guidance` in a panel. The [formatter module](../../common/vs-logging/src/pretty.rs)
  shows both layouts. Only badges are colored, and only on a terminal without
  `NO_COLOR`. Set `LogArgs::stdout_enabled` to `false` for TUIs.
- File: timestamps and diagnostic metadata without ANSI. By default, files are
  named `<app>-<unix-ms>-<pid>.log` under `vs-dir`'s `.vs/logs` directory. Set
  `VS_DIR_BASE` to change the directory **base**, or `VS_LOG` to append to an
  exact file, relative to the launch directory or absolute.
- Both sinks use the first valid, nonempty filter from `RUST_LOG`, `VS_LOG_LEVEL`,
  the application's default, then `info`. Target directives use Rust module
  names, e.g. `RUST_LOG=warn,vs_broker=debug`.

## Setup and shutdown

Call `init_logging(LogArgs::new("app-name"))` once at the binary entrypoint,
not from libraries. The returned guard exposes the file path and must stay alive
until the application finishes emitting events. Normal guard drop drains the
file worker; an abrupt exit can lose buffered output. A full queue applies
backpressure rather than dropping records. Files are not rotated.

Tests can call `init_logging_test()` repeatedly, including from parallel tests.
It uses libtest capture, creates no files, and must not be mixed with other
process-global initializers.

## Examples

```sh
RUST_LOG=debug cargo run -p vs-logging --example pretty
VS_LOG=/tmp/vs-file-only.log cargo run -p vs-logging --example file_only
```

The console format comes from Tinyverse; the file path override follows Dark
Factory, and the caller-owned guard follows MAD Game. Directory discovery stays
in [Victory Dir](victory-dir.design.md).
