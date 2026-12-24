---
title: AshSim Zenoh plugin
type: note
status: active
---

# AshSim Zenoh plugin

`AshZenoh` gives Unreal Blueprints a Zenoh peer session with JSON publish and subscribe. `AshZenohDiagnostics` adds Dear ImGui panels for development builds. The design is in the [plan](ashsim-zenoh.plan.md), and the observed test results are in the [verification note](ashsim-zenoh-verification.note.md).

| Path under `sim/unreal/` | Contents |
| --- | --- |
| `AshLinkUnrealPlugin` (plugin `AshZenoh`) | Runtime module, editor module for the demo and PIE tests, demo content |
| `AshLinkUnrealDemo/Plugins/AshZenohDiagnostics` | ImGui panels, excluded from Shipping |
| `AshLinkUnrealDemo/Plugins/ImGui` | Vendored UnrealImGui, see its [provenance](../sim/unreal/AshLinkUnrealDemo/Plugins/ImGui/PROVENANCE.md) |

Linux x86-64 is the only supported platform. Commands on this page run from `frameworks/ash/`, except `./cli.sh`, which is at the repository root. The demo needs the plugin supplied to it first. See the [demo README](../sim/unreal/AshLinkUnrealDemo/README.md).

## Build

zenoh-c is not committed. Build the pinned 1.10.2 source once, before the first Unreal build. It needs `git`, `rustup`, network access, and the engine's Linux toolchain.

```sh
UE_ROOT=/mnt/data/engines/Linux_Unreal_Engine_5.8.4
sim/unreal/AshLinkUnrealPlugin/Scripts/provision_zenoh_c.sh
"$UE_ROOT/Engine/Build/BatchFiles/Linux/Build.sh" AshSimEditor Linux Development -project="$PWD/sim/unreal/AshLinkUnrealDemo/AshSim.uproject"
```

The upstream release binary needs glibc 2.34, while UE 5.8 targets glibc 2.28. The script therefore compiles commit `363554eef1a52b1c59a37fc2c8aa87ec1aa8e52e` with Rust 1.97.1 and the engine's sysroot, with the TCP and UDP transports only. It writes headers, the library, its license, and `provisioned.txt` with the library checksum to `Source/ThirdParty/ZenohC/` in the plugin. Rerunning it reproduces the inputs; the library's bytes can differ between machines because build paths are embedded.

## Demo

`/AshZenoh/Demo/L_AshZenohDemo` holds one actor, `BP_AshZenohDemo`. Enable **Show Plugin Content** in the Content Browser to open them. Start telemetry, open the level, and press Play.

```sh
../../cli.sh sitl up
proto run uv -- run --no-sync node-quadlink     # separate terminal
```

The Blueprint opens a session to `tcp/127.0.0.1:7447`, then:

- subscribes to `ash/mavlink/**` for the diagnostics panels, and decodes heartbeats to print them and publish a `heartbeat_seen` envelope on `ash/sim/demo`;
- echoes any JSON object sent to `ash/sim/in` back on `ash/sim/demo`, exercising nesting, arrays, null and Unicode;
- closes and reopens the session when it receives `{"command": "reconnect"}`.

Watch and drive it from Python:

```sh
proto run uv -- run --no-sync python labs/ashsim-zenoh/receiver.py --send '{"text":"héllo","samples":[1,2.5]}'
proto run uv -- run --no-sync python labs/ashsim-zenoh/verify.py       # pass/fail checks
```

Without QuadLink, let the script be the listener: add `--connect "" --listen tcp/127.0.0.1:7447`, and `--synthetic` for `verify.py`.

The demo assets are generated. After changing the generator, rebuild and run `UnrealEditor-Cmd sim/unreal/AshLinkUnrealDemo/AshSim.uproject -run=AshZenohDemo -unattended -nullrhi`, with absolute paths. This overwrites both assets, including hand edits.

## Blueprint API

Get the **AshZenoh** game instance subsystem. All events run on the game thread.

| Node | Behaviour |
| --- | --- |
| Open Zenoh Session | Async, with `Opened` and `Failed` pins. Fails if already open, or if the connect endpoints are unreachable within the timeout |
| Close Zenoh Session | Async, with a `Closed` pin. Cancels an open that is still in flight |
| Subscribe | Takes a key expression and an event. The session must be open |
| Unsubscribe | Takes the handle from Subscribe. Queued samples for it are discarded |
| Publish JSON, Publish JSON String | Encoding `application/json`. Wildcard or malformed keys, invalid JSON and non-finite numbers return an error |
| Get Stats, Get Session State | Counters and state. `Received > 0` means data is flowing |
| On Session State Changed, On Error | Events. On Error also reports rejected incoming samples |

A message has `Key`, `Json`, `Encoding`, `Subscription` and `Received At`. Only UTF-8 JSON reaches events; other samples are counted and reported.

`Make AshZenohSessionConfig` sets the endpoints and bounds. Multicast is always off.

| Setting | Default | Meaning |
| --- | --- | --- |
| Connect Endpoints | `tcp/127.0.0.1:7447` | QuadLink's listener |
| Listen Endpoints | `tcp/127.0.0.1:0` | Zenoh peers do not forward for each other. A loopback listener lets QuadLink's other peers, find Unreal through gossip |
| Require Connection, Connect Timeout Ms | true, 3000 | With false, Open succeeds and connects in the background |
| Max Queued Messages, Max Queued Bytes | 1024, 16 MiB | The oldest sample is dropped when full |
| Max Payload Bytes | 1 MiB | Larger samples are dropped |
| Max Messages Per Frame | 64 | Game-thread delivery budget |

Open succeeds as soon as the connect endpoints are reached. Zenoh then discovers the other peers and their subscriptions, and does not queue for them: a message published immediately after Open can be missed by another peer. Publish state periodically, or wait for the other side to speak first.

Ending play closes the session and releases its subscriptions. This waits on the game thread for an open that is in flight, at most the connect timeout.

For JSON, use Epic's **Load Json from String**, **Get Field**, **Set Field**, **Has Field** and **Get Json String**. The **Ash | Json** nodes add `Make Empty Json Object`, `Set Json Null`, `Is Json Null`, and `Try Get` nodes for dotted paths such as `payload.fields.type` or `items.0.name`. `Try Get` returns false for a missing field, null, or another type. Epic's **Get Field** leaves the output unchanged for null, so prefer `Try Get` for MAVLink numbers. Connect an array output of **Get Field** to a typed input first so the pin takes its type.

## Diagnostics panels

Development and Editor builds only. **F7** shows or hides the panels. **F6** gives ImGui the mouse and keyboard, and F6 again returns them to the game. The bindings are `DebugExecBindings` in `Config/DefaultInput.ini`; the console commands are `AshZenoh.ToggleDiagnostics`, `AshZenoh.Diagnostics 0|1` and `ImGui.ToggleInput`.

- **Incoming messages** lists what the subscriptions delivered: arrival time, key, encoding and a preview. Select a row for its JSON. Filter by key, pause, or clear. It keeps the newest 200 messages and 8 KiB of each.
- **Stats and status** shows endpoints, session state, subscriptions, last message age, RX and TX totals and rates, queue depth, drops, rejections and the last error.

For live QuadLink telemetry, start SITL and QuadLink, play the demo level, and press F7. The panels show the entire `ash/mavlink/**` subscription. To test throughput, start QuadLink with `--mavlink-stream-rate-hz 100` and watch the RX rate and drop counters. [QuadLink stream options](quadlink.note.md#live-mavlink-in-broker-insight)

ImGui's default font has no CJK or emoji glyphs, so such text shows as `?`. The data itself is unaffected.

## Tests

| Automation test | Needs |
| --- | --- |
| `AshZenoh.Runtime.*` | Nothing. Runs in the editor and in packaged Development |
| `AshZenoh.PIE.Lifecycle` | A listener on 7447. Add `-AshZenohRequireData` with telemetry running |
| `AshZenoh.PIE.Overlay` | A renderer and telemetry; writes screenshots to `-AshZenohShots=<dir>` |
| `AshZenoh.Diagnostics.Overlay` | The same, in a running game |

```sh
"$UE_ROOT/Engine/Binaries/Linux/UnrealEditor-Cmd" "$PWD/sim/unreal/AshLinkUnrealDemo/AshSim.uproject" -ExecCmds="Automation RunTests AshZenoh.Runtime; Quit" -unattended -nullrhi -nosound
```

## Package

```sh
"$UE_ROOT/Engine/Build/BatchFiles/RunUAT.sh" BuildCookRun -project="$PWD/sim/unreal/AshLinkUnrealDemo/AshSim.uproject" \
  -platform=Linux -clientconfig=Development -build -cook -stage -pak -archive -archivedirectory=/path/outside/the/repo \
  -map=/AshZenoh/Demo/L_AshZenohDemo
```

Pass the map when starting a Development package, `AshSim.sh /AshZenoh/Demo/L_AshZenohDemo`: Shipping ignores a map on the command line and uses `GameDefaultMap`, which names the demo level. The demo level is cooked only when listed in `-map`.

## Known limits

- The vendored ImGui revision is an unmerged pull request with one local fix. Its Linux behaviour has been checked only as recorded in the verification note.
- A Claude Code session puts an `rm` guard script on `PATH`, which hung UE's link scripts here. `-ubtargs="-NoDumpSyms -NoStripSymbols"`, or the same flags on `Build.sh`, leaves those `rm` steps out. A normal shell does not need them.
