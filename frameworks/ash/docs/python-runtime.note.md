---
title: Ash Python runtime
type: note
status: active
---

# Ash Python runtime

- `ash-logging.configure_logging(name, log_file=...)` writes timestamped records to the console and optionally appends plain text to a file. Interactive terminals use level colors unless `NO_COLOR` is set. `ASH_LOG_LEVEL` supplies the default level.
- `ash-dir` uses `DirLocator.locate()` to resolve `ASH_DIR_BASE/.ash`, the nearest ancestor's existing `.ash`, or `~/.ash` in that order. An explicit relative base resolves against the starting directory. `logs_dir()` and `data_dir()` create subdirectories on demand.
- `ash-config.load_config()` applies defaults, a YAML mapping, environment values, and explicitly supplied CLI values in that order. Mapping layers merge recursively. Environment variables address known top-level keys, with a caller-selected prefix.
- `ash-packet.Packet.from_value(kind, value)` wraps a dataclass or serializable value. Use `to_json()` and `from_json()` for text, or `to_bytes()` and `from_bytes()` for transport. `to_model(factory)` reconstructs a typed payload with a caller-supplied constructor. Implement `PacketCodec` and pass it to both byte methods to use a different wire encoding.

The runtime utilities follow the design of AutonomyAge's logging, directory locator, and layered configuration. [AutonomyAge runtime libraries](https://github.com/victoryforphil/AutonomyAge/tree/11f7f23ad697e082e4428e6ff9a913337542d5dc/libs)

## Zenoh hello world

```sh
../../cli.sh moon run ash:uv-sync
cd frameworks/ash  # if at the repository root
proto run uv -- run --no-sync zenoh-hello
```

The lab declares a subscriber and publishes one JSON-encoded Ash packet on `ash/labs/hello`. It decodes the payload back into a Python dataclass and prints `ash/labs/hello: Hello, Zenoh!`. The publisher and subscriber share a local session, so the example runs without a router. [Zenoh's first Python app](https://zenoh.io/docs/getting-started/first-app/)
