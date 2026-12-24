# AutonomyAge

Reusable Rust components and experimental frameworks for autonomy tooling.

| Area | Contents |
| --- | --- |
| [Common](common/) | [Time and transforms](common/vs-wtf/README.md), [directory lookup](common/vs-dir/README.md), [logging](common/vs-logging/README.md), and [GDAC configuration](common/gdac/README.md). |
| [Victory Suite](frameworks/victory-suite/README.md) | Broker, datastore, and Broker Insight. |
| [Ash](frameworks/ash/README.md) | Experimental Rust crates, Python runtime, and Unreal Zenoh plugin. |
| [Arrowhead](frameworks/arrowhead/README.md) | Arrow-based framework starter, node, and message crates. |
| [Labs](labs/) | Independently runnable experiments. |
| [Tools](tools/) | Repository tooling, including ArduPilot SITL. |

## Build and test

```sh
./cli.sh setup
./cli.sh cargo build
./cli.sh cargo test
```

`./cli.sh proto sync` refreshes the pinned toolchain.

The root Cargo workspace contains the shared Rust crates and the maintained
frameworks. Use a focused Moon task when working in one part of the repository.

| Project | Command |
| --- | --- |
| Victory Suite | `./cli.sh moon run victory-suite:check` |
| Ash | `./cli.sh moon run ash:test` |
| Arrowhead | `./cli.sh moon run arrowhead:test` |
| Zenoh lab | `./cli.sh moon run zenoh-lab:test` |

The Zenoh lab owns its Cargo workspace and lockfile.

## ArduPilot SITL

```sh
./cli.sh sitl up
./cli.sh sitl down
```

The first start pulls the simulator image from GHCR. MAVLink is available on
`127.0.0.1:15760`. Override the host
port with `AUTONOMYAGE_SITL_PORT`, the starting location with
`AUTONOMYAGE_SITL_HOME` (latitude, longitude, altitude, heading), or the
simulation speed with `AUTONOMYAGE_SITL_SPEEDUP`.
[Image tags, authentication, and local builds](tools/ardupilot-sitl/README.md)

## CI and releases

Rust CI tests affected crates after a PR is ready. Add `ci:full` for the full
workspace suite or `ci:coverage` for an optional coverage artifact.

Crates opt in with `publish = ["crates-io"]`. The release PR batches version
updates and changelogs. Merging it publishes the approved versions in dependency
order and creates GitHub releases. Framework starters and labs are workspace
projects. [Publishing setup and release readiness](docs/designs/crate-release.design.md)
