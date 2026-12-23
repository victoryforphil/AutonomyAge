---
title: Crate release CI
type: task
key: crate-release-ci
branch: codex/crate-release-ci
pr:
desc: Automate batched GitHub and crates.io releases from the Cargo workspace.
status: active
update: Release workflow and local smoke tests complete. First batch still needs enrollment.
last_updated: 2026-12-23
---

## Todos

- [x] Audit the current library packages.
- [x] Add an opt-in release PR workflow and crate validation in Rust CI.
- [x] Sketch common, framework, and lab ownership.
- [ ] Prepare the first dependency-closed release batch and set up publishing credentials.

## State

- The workflow is ready for review. Current crates are private pending their readiness fixes.

## Human help

- Confirm intended crate licenses, install the release GitHub App, and configure the first crates.io token.

## Links

- [Release design, setup, and audit](../designs/crate-release.design.md)
- [Proposed monorepo layout](../designs/monorepo-layout.design.md)
