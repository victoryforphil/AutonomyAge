---
title: ArduPilot SITL image on GHCR
type: task
key: sitl-ghcr
branch: vfp/agent/feature/sitl-ghcr
pr:
desc: Publish and verify the ArduPilot SITL container and use it from Compose.
status: active
update: Image workflow and Compose changes are ready for verification.
last_updated: 2026-12-23
---

## Todos

- [x] Add GHCR publishing, commit tags, and a clean-pull smoke test.
- [x] Use the image from Compose and the Moon start task.
- [ ] Verify the first GHCR build, pull, and MAVLink smoke test.

## Links

- [Issue #66](https://github.com/victoryforphil/AutonomyAge/issues/66)
- [Python and container distribution plan](../designs/package-distribution.design.md)
