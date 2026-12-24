---
title: Ash Python, Zenoh, and Unreal import
type: task
key: ash-framework-import
branch: codex/ash-framework-import
pr: none yet, pushes are held
desc: Import Ash's Python runtime, Zenoh labs, and UE 5.8 plugin and demo into frameworks/ash.
status: active
update: Imported and verified in local commits; waiting on the plugin consumption decision before push
last_updated: 2026-12-23
---

## Context

- Source: the `ash` repository at `6a3b6eb` (`6a3b6ebf8f8305c10c9937127a4750a41ecef2de`), tracked files and checked-out LFS assets. The source was not edited.
- Additive import. Rust crates, `Cargo.*`, root Moon and Proto files, CI, and SITL tooling are unchanged.
- Not imported: Broker Insight, Ash's SITL image and Compose file, `.agents/`, general notes, and ROS 2 work.

## What was copied

| From `ash` | To `frameworks/ash/` | Files |
| --- | --- | --- |
| `autonomy/` | `autonomy/` | 17 |
| `labs/` | `labs/` | 5 |
| `pyproject.toml`, `uv.lock` | same names | 2 |
| `sim/AshSim/Plugins/AshZenoh/` | `sim/unreal/AshLinkUnrealPlugin/` | 27 |
| `sim/AshSim/` without `AshZenoh` | `sim/unreal/AshLinkUnrealDemo/` | 115 |

- 166 files in total; the demo's 115 include 85 for `ImGui` and 6 for `AshZenohDiagnostics`. All matched the source byte for byte before the edits below.
- `docs/ashsim-zenoh*.md`, `docs/python-runtime.note.md`, and `docs/quadlink.note.md` were ported with paths, port, and commands updated. The verification note and plan are marked as historical.

## Edits to copied files

- QuadLink's default MAVSDK port is `15760` (was `5760`), matching AutonomyAge SITL (`quad.py`, `cli.py`).
- `ZenohC.Build.cs`: the missing-library message names the new script location.
- `Config/DefaultEngine.ini`: the generated `AndroidFileServer` `SecurityToken` value is blank.

## Decisions

- Plugin, module, class, and Blueprint names stay `AshZenoh`, mounted at `/AshZenoh`. Unreal takes these from the `.uplugin` name, so the folder can be `AshLinkUnrealPlugin` and saved assets load without redirects.
- The demo keeps the project and module name `AshSim` for the same reason.
- The uv workspace root is `frameworks/ash`, so `uv.lock` is unchanged.
- Python `3.12.13` and uv `0.13.8` are pinned in `frameworks/ash/.prototools`. `./cli.sh setup` does not install them; `ash:uv-tools` does.
- Unreal packages use Git LFS through `frameworks/ash/.gitattributes`.

## State

Ports: SITL MAVLink `127.0.0.1:15760` (container `5760`), QuadLink Zenoh `tcp/127.0.0.1:7447`, MAVSDK server `50051`. No test service was left running.

### Python and SITL

| Check | Result |
| --- | --- |
| `./cli.sh moon run ash:uv-check` from a new virtualenv | Sync from the lockfile and all 7 imports passed |
| `./cli.sh moon run ash:uv-build` | Built 7 source distributions and 7 wheels |
| `node-quadlink --help`, `zenoh-hello` | Passed |
| `labs/ashsim-zenoh/receiver.py` with a stand-in peer | JSON round trip in both directions passed |
| `node-quadlink --duration 18` against `ghcr.io/victoryforphil/ardupilot-sitl:main` | Connected on the new default port; a subscriber got 351 messages of 7 types, including `HEARTBEAT` |
| `./cli.sh moon run ash:test` | Passed; the Rust crates have no tests |
| `release_packages.py --changed-since origin/main`, CI script tests | No crates flagged; 17 tests passed |

The SITL run used `docker compose -p ash-import-check -f tools/ardupilot-sitl/compose.yaml up --detach --pull never`, then `down`.

The first `ash:uv-check` run stopped while proto fetched Moon's plugin from `ghcr.io` (`Not authorized`). Later runs passed.

### Unreal

UE 5.8.4 on Linux, on copies staged outside the repository. Builds used `-NoDumpSyms -NoStripSymbols`.

| Check | Result |
| --- | --- |
| `Scripts/provision_zenoh_c.sh` | zenoh-c 1.10.2, glibc 2.28, library SHA-256 `7c7cbd25…9c90ce0`, the same as the source record |
| Plugin alone in an empty host project (`Build.sh … -plugin=`) | Editor Development, Game Development, and Game Shipping compiled |
| `AshZenoh.Runtime` automation tests, link and external-directory layouts | 4 of 4 passed in each |
| `AshZenoh.PIE.Lifecycle -AshZenohRequireData` on live SITL | Passed |
| `AshZenoh.PIE.Overlay`, rendered offscreen | Passed; a screenshot showed the ImGui panels with live MAVLink |
| `-game` with `labs/ashsim-zenoh/verify.py --reconnects 3` on live SITL | 17 of 17 passed |
| `-run=CompileAllBlueprints` | 0 errors, 0 warnings, 0 load failures; editor runs changed no config or assets |
| Development package, link layout with `-NoUBA`; `verify.py --synthetic` | 17 of 17 passed |
| Development package, external plugin folder holding only the plugin; `verify.py --synthetic` | 17 of 17 passed |

The `-game`, PIE, and Blueprint checks used the `AdditionalPluginDirectories: [".."]` editor layout.

### Packaging limitations

- The demo has no `AshZenoh` plugin as checked out, so it does not open yet. [Options and results](../../frameworks/ash/sim/unreal/AshLinkUnrealDemo/README.md)
- zenoh-c must be built in the plugin before the first Unreal build.
- `RunUAT BuildPlugin` was not run. It cannot take the link flags this session needed, so the host-project build stood in for it.
- Not run here: Shipping package, a visible window, a glibc 2.28 machine, any platform other than Linux x86-64.

## Human help

- Choose how the demo consumes the plugin. Recommended: move the plugin files down to `AshLinkUnrealPlugin/AshZenoh/` and set `"AdditionalPluginDirectories": ["../AshLinkUnrealPlugin"]`. It needs no link, copy, or script. The mechanism passed with a folder holding only the plugin; this exact path was not run.

## Todos

- [ ] Apply the consumption choice and rerun the demo build and package.
- [ ] At push time, upload the LFS objects. This clone has no LFS hooks, so run `git lfs push origin codex/ash-framework-import` before `git push`.
- [ ] Source cleanup in `ash`, after coordination.

## Risks

- This adds the repository's first LFS files. About 3 MB counts against the GitHub LFS quota, and clones without Git LFS get pointer files.
- The vendored ImGui is an unmerged upstream pull request with one local change. [Provenance](../../frameworks/ash/sim/unreal/AshLinkUnrealDemo/Plugins/ImGui/PROVENANCE.md)
- CI does not build or test the Python or Unreal code.
