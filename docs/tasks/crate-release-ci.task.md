---
title: Crate release CI
type: task
key: crate-release-ci
branch: codex/crate-release-ci
pr: https://github.com/victoryforphil/AutonomyAge/pull/67
desc: Automate batched GitHub and crates.io releases from the Cargo workspace.
status: active
update: Release CI merged. The first batch is being verified for publication.
last_updated: 2026-12-23
---

## Todos

- [x] Audit the current library packages.
- [x] Add an opt-in release PR workflow and crate validation in Rust CI.
- [x] Sketch common, framework, and lab ownership.
- [x] Prepare the first dependency-closed release batch.
- [ ] Publish the first batch and configure Trusted Publishing.

## State

- Release CI passed GitHub checks and merged. Both local crate archives verify together.

## Human help

- Add the first crates.io token and install the GitHub App for automatic release PR updates.

## Links

- [Release design, setup, and audit](../designs/crate-release.design.md)
- [Proposed monorepo layout](../designs/monorepo-layout.design.md)
