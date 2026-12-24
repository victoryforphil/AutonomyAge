# Ash

An experimental robotics framework with Rust crates, a Python runtime, and an
Unreal Engine 5.8 Zenoh integration.

| Path | Contents |
| --- | --- |
| `crates/` | Rust framework, node, and message crates. |
| `autonomy/` | Python packages: shared utilities, packet codec, and the QuadLink node. |
| `labs/` | `zenoh-hello`, and `ashsim-zenoh` scripts that drive the Unreal demo. |
| `sim/unreal/AshLinkUnrealPlugin/` | The [`AshZenoh` plugin](sim/unreal/AshLinkUnrealPlugin/README.md). |
| `sim/unreal/AshLinkUnrealDemo/` | UE 5.8 [example project](sim/unreal/AshLinkUnrealDemo/README.md). |
| `docs/` | [Python runtime](docs/python-runtime.note.md), [QuadLink](docs/quadlink.note.md), and [Unreal plugin](docs/ashsim-zenoh.note.md) notes. |

## Rust

Run `./cli.sh moon run ash:test` from the repository root or start the empty
node with `cargo run --locked -p ash-node`.

- `ash-framework` provides the all-in-one library.
- `ash-node` provides the node library and a starter binary.
- `ash-message` is the package for message storage and serialization.

## Python

The uv workspace lives in this directory. Its `.prototools` pins Python and uv
for Ash only.

```sh
./cli.sh moon run ash:uv-check    # from the repository root: install tools, sync, import
cd frameworks/ash
proto run uv -- run --no-sync zenoh-hello
```

`ash:uv-sync` and `ash:uv-build` sync the locked workspace and build
distributions into `dist/`.

QuadLink connects to the repository's ArduPilot SITL and serves Zenoh on
`tcp/127.0.0.1:7447`.

```sh
./cli.sh sitl up                  # from the repository root; MAVLink on 127.0.0.1:15760
cd frameworks/ash
proto run uv -- run --no-sync node-quadlink --duration 10
../../cli.sh sitl down
```

## Unreal

```sh
./cli.sh moon run ash:unreal-build      # from the repository root
./cli.sh moon run ash:unreal-package
./cli.sh moon run ash:unreal-test       # tests for the setup script
```

The [demo README](sim/unreal/AshLinkUnrealDemo/README.md) covers requirements
and how the plugin copy works. Unreal packages and source art are stored with
Git LFS, as set in `.gitattributes`. The setup script fetches them if needed.
