---
title: Crate release CI
type: task
key: crate-release-ci
branch: codex/crate-release-ci
pr: https://github.com/victoryforphil/AutonomyAge/pull/67
desc: Automate batched GitHub and crates.io releases from the Cargo workspace.
status: active
update: vs-dir and vs-logging 0.0.1 published. Trusted Publishing setup is pending.
last_updated: 2026-12-23
---

## Todos

- [x] Audit the current library packages.
- [x] Add an opt-in release PR workflow and crate validation in Rust CI.
- [x] Sketch common, framework, and lab ownership.
- [x] Prepare the first dependency-closed release batch.
- [x] Publish the first batch.
- [ ] Configure Trusted Publishing.

## State

- Both 0.0.1 versions are available on crates.io with matching GitHub releases.

## Human help

- Configure each crate's Trusted Publisher before revoking the bootstrap token.

## Links

- [Release design, setup, and audit](../designs/crate-release.design.md)
- [Proposed monorepo layout](../designs/monorepo-layout.design.md)
