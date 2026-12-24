---
title: AshSim Zenoh plugin verification
type: note
status: complete
---

# AshSim Zenoh plugin verification

> Historical record from the source repository `ash`, before the import. Its paths (`sim/AshSim`), SITL port and Broker Insight checks describe that repository. Checks run here are in the [import task note](../../../docs/tasks/ash-framework-import.task.md).


Run on 2026-12-23, on one Linux x86-64 machine: Manjaro, kernel 6.18.63, glibc 2.44, UE 5.8.4 at `/mnt/data/engines/Linux_Unreal_Engine_5.8.4`. How to build and use the plugin is in the [usage note](ashsim-zenoh.note.md).

The live checks used the ArduPilot SITL compose service and `node-quadlink`, started with `./cli.sh sitl up` and `proto run uv -- run --no-sync node-quadlink`.

## Commands

From the repository root:

```sh
UE=/mnt/data/engines/Linux_Unreal_Engine_5.8.4/Engine
P=$PWD/sim/AshSim/AshSim.uproject
MAP=/AshZenoh/Demo/L_AshZenohDemo
OUT=/a/directory/outside/the/repo

sim/AshSim/Plugins/AshZenoh/Scripts/provision_zenoh_c.sh
$UE/Build/BatchFiles/Linux/Build.sh AshSimEditor Linux Development -project=$P -NoHotReloadFromIDE -NoDumpSyms -NoStripSymbols
$UE/Binaries/Linux/UnrealEditor-Cmd $P -run=AshZenohDemo -unattended -nullrhi

# Editor tests
T="-testexit=Automation Test Queue Empty"
$UE/Binaries/Linux/UnrealEditor-Cmd $P -ExecCmds="Automation RunTests AshZenoh.Runtime; Quit" "$T" -unattended -nosplash -nosound -nullrhi
$UE/Binaries/Linux/UnrealEditor-Cmd $P -ExecCmds="Automation RunTests AshZenoh.PIE.Lifecycle; Quit" "$T" -unattended -nosplash -nosound -nullrhi -AshZenohRequireData
$UE/Binaries/Linux/UnrealEditor-Cmd $P -ExecCmds="Automation RunTests AshZenoh.PIE.Overlay; Quit" "$T" -unattended -nosplash -nosound -RenderOffscreen -AshZenohShots=$OUT/shots

# End to end: start the game, then drive it
$UE/Binaries/Linux/UnrealEditor $P $MAP -game -unattended -nullrhi -nosound -nosplash
proto run uv -- run --no-sync python labs/ashsim-zenoh/verify.py --reconnects 5

# Packages (again with -clientconfig=Shipping)
$UE/Build/BatchFiles/RunUAT.sh BuildCookRun -project=$P -platform=Linux -clientconfig=Development -build -cook -stage -pak -archive \
  -archivedirectory=$OUT -map=$MAP -ubtargs="-NoDumpSyms -NoStripSymbols" -nocompileeditor -unattended -utf8output -nop4

# Packaged Development
$OUT/Linux/AshSim.sh $MAP -nullrhi -unattended -nosound
$OUT/Linux/AshSim.sh $MAP -nullrhi -unattended -nosound -ExecCmds="Automation RunTests AshZenoh.Runtime; Quit" "$T"
$OUT/Linux/AshSim.sh $MAP -RenderOffscreen -windowed -ResX=1280 -ResY=800 -unattended -nosound \
  -ExecCmds="Automation RunTests AshZenoh.Diagnostics; Quit" "$T" -AshZenohShots=$OUT/shots
```

The overlay tests also ran with a second Python peer publishing to `ash/sim/in`. Stop it before `verify.py`, which counts every echo.

The Shipping run used a scratch copy with `GameDefaultMap` set to the demo level. AshSim now uses that tested setting in the project config. Shipping ignores a map given on the command line.

## Results

| Check | Result |
| --- | --- |
| zenoh-c provisioning | Built 1.10.2 at `363554ee`; newest glibc symbol 2.28; library SHA-256 `7c7cbd25…9c90ce0` on this machine |
| Editor target build | Succeeded |
| `AshZenoh.Runtime`, editor and packaged Development | 4 of 4 passed: JSON validation, bounded queue, transport (invalid keys, oversize drop, burst capped with drops, publisher restart), lifecycle (missing and malformed endpoints, 25 open/close cycles with samples in flight) |
| `AshZenoh.PIE.Lifecycle` with live data | Passed: 5 play/stop cycles; missing endpoint reported in 1.52 s; close during open settled; stop during a slow open blocked 3.03 s, within the timeout |
| `AshZenoh.PIE.Overlay` | Passed. Screenshots showed F7 showing both panels, counters and rows updating, F6 input, a selected row's JSON, pause (skipped count rising), key filter and clear |
| `verify.py`, editor `-game` | All passed, 5 reconnects |
| `verify.py`, packaged Development | All passed, 8 reconnects |
| `verify.py`, Shipping | All passed, 5 reconnects with `-nullrhi`, 1 with `-RenderOffscreen` |
| `verify.py`, packaged Development in `rockylinux:8` (glibc 2.28, host network, `-nullrhi`) | All passed, 3 reconnects; `libzenohc.so` resolved from the package |
| Isolated network namespace, packaged Development | No listener: Open failed with a clear error and the game kept running. Python as the only listener with `--synthetic`: all passed |
| `AshZenoh.Diagnostics.Overlay`, packaged Development | Passed. Screenshots showed both panels updating and a selected row |
| Shipping excludes ImGui | 0 ImGui and diagnostics symbols (942 ImGui symbols in Development), no ImGui entry in the package manifests |
| Game exit | Log: `Session closed by game instance shutdown (2 subscriptions released)` |
| Broker Insight, `ash/sim/**` | Showed `demo_ready` and `heartbeat_seen` from the packaged game |

`verify.py` checks, against the demo Blueprint: echo with `application/json`; nested objects, arrays, null and Unicode unchanged; the `Try Get`, `Is JSON Null` and `Set JSON Null` nodes; Epic's array Get and Set Field; five invalid payloads rejected with reasons and a top-level array refused by the Blueprint; delivery continuing afterwards; a live `HEARTBEAT` decoded (system 1, component 1, type 2, autopilot 3, base mode 81, status 3); and a new peer plus echo after each Blueprint Close and Open.

## Found and fixed during verification

- The upstream zenoh-c release needs glibc 2.34, so the plugin builds it from the pinned source.
- A packaged game with a renderer asserted at startup inside UnrealImGui. `-nullrhi` and editor runs did not show it. See the [provenance](../sim/unreal/AshLinkUnrealDemo/Plugins/ImGui/PROVENANCE.md) for the one-line local change.
- UE's Linux link scripts hung on the `rm` guard that a Claude Code session puts on `PATH`. `-NoDumpSyms -NoStripSymbols` avoids those steps.

## Not verified

- A person using the panels or demo in a visible window. Keys, clicks and typing were synthetic Slate events, and rendering was offscreen.
- A renderer on a glibc 2.28 system, and any other distribution, GPU or machine.
- Restarting QuadLink under a running game. Publisher restart is covered between two plugin sessions in the transport test.
- The receiving side of a sustained telemetry burst through a Blueprint. The queue budget is covered by the transport test.

## Observed limits

- ImGui's default font shows CJK and emoji as `?`.
- The cook warns that `/Game/Main` is missing. This predates the plugin.
