---
hash: "0f156dfe111894732a524fa184201de45915e66f6d97d1d9d8f1de76048dcc37"
name: style-rust
description: Use when implementing, refactoring, testing, or reviewing Rust code in VFP projects.
---

# Rust // Implementation Style

Keep Rust code easy to navigate, change, and verify. Load the linked marker skill first and read amendments as current rules.

---

## Overview

- Defaults for Rust libraries, applications, CLI tools, and refactors. Follow the active repository's documented constraints and the user's intended behavior instead of applying these defaults mechanically.

## Rules

### Shape and ownership

- [MUST] Read applicable `AGENTS.md`, `STYLE.md`, Cargo manifests, and nearby code before editing.
- [PREFER] Make the smallest change that satisfies the actual goal; remove obsolete alternatives after verifying the maintained path.
- [PREFER] Organize code by domain, with one primary type or responsibility per file and clear directory modules when a domain grows.
  - [GOOD] `config.rs`, `loader/mod.rs`, `loader/tests.rs`
  - [BAD] A single utility file owning configuration, parsing, I/O, and application policy.
- [MUST] Keep `lib.rs` and command entrypoints thin; expose stable, deliberate re-exports rather than leaking internals.
- [PREFER] Put behavior beside its owner; consolidate repeated validation and transformations after a common abstraction is proven.
- [NEVER] Introduce parallel implementations, speculative abstractions, or unrelated rewrites merely to make code uniform.

### Rust APIs

- [MUST] Use Rust naming conventions: `snake_case` functions, variables, modules; `PascalCase` types; `SCREAMING_SNAKE_CASE` constants. Respect the repository's edition and toolchain.
- [PREFER] Group imports into std, external, then local; use short, unambiguous imports. Keep lines near 100 columns where practical.
- [PREFER] Borrow slices and strings when ownership is unnecessary; use RAII, avoid accidental copies, and keep public visibility narrow (`pub(crate)` where appropriate).
- [PREFER] Use simple constructors and explicit config/options structs for meaningful settings. Keep shared runtime configuration in its owning domain's `config.rs`.
- [MUST] Return recoverable runtime and input failures as `Result`. Add context on I/O/application boundaries; use typed domain errors when callers need to distinguish failures.
- [NEVER] Panic on external input or use unsafe code without a documented safety invariant.
- [MUST] Document public constraints, errors, and intentional behavior; explain why rather than restating operations.
- [MUST] Preserve public contracts unless their change is intentional and reflected in tests, docs, and examples.

### CLI and logs

- [PREFER] Keep one folder per substantial CLI command, with arguments separate from execution where useful; use a clear `execute(args)` boundary with `anyhow::Result<()>` for app commands.
- [PREFER] Keep ordinary log messages brief and human-readable; reserve diagnostic metadata for debug/trace.
- [NEVER] Log secrets or credentials.

### Validation

- [MUST] Test observable behavior and failure boundaries rather than internal implementation shape.
- [PREFER] Keep a small set of meaningful scenarios near their owning module; extend existing scenarios when behaviors are related.
- [MUST] Run the touched command/example path and focused tests. Use repository-standard checks; otherwise run `cargo fmt --check`, `cargo test`, and `cargo clippy -- -D warnings` (workspace/target flags as applicable).
- [PREFER] Use a configured `cargo nextest run` workflow when available; fall back to `cargo test` when unavailable.
- [MUST] Report commands, outcomes, and unverified paths accurately.

## Additional Notes

- [NOTE] Explicitly authorized redesigns can change APIs or shape; prefer one coherent implementation over preserving deprecated paths without a use case.

---

## Additional Context

- [AutonomyAge Rust style](https://github.com/victoryforphil/AutonomyAge/blob/19a68625e08ae487ca0277f9b27607c632bf85ef/STYLE.md) — module and API conventions.
- [AutonomyAge style skill](https://github.com/victoryforphil/AutonomyAge/blob/19a68625e08ae487ca0277f9b27607c632bf85ef/.agents/skills/style-rust/SKILL.md) — scenario tests and checks.
- [AutonomyAge Rust review lens](https://github.com/victoryforphil/AutonomyAge/blob/19a68625e08ae487ca0277f9b27607c632bf85ef/.agents/reviewer/skills/rust-idioms.md) — API/ownership.
- [tinyverse style](https://github.com/victoryforphil/tinyverse/blob/ff091d42dd8729bfd137d30d569b81017f6cfc57/STYLE.md) and [AGENTS.md](https://github.com/victoryforphil/tinyverse/blob/ff091d42dd8729bfd137d30d569b81017f6cfc57/AGENTS.md) — CLI, logging, test workflow.
- [dark-factory style](https://github.com/victoryforphil/dark-factory/blob/6b9c2596b439c66c03f57c14aa1b630224391cbf/STYLE.md) — one maintained path and practical DRY.
- [bucket-streamer AGENTS.md](https://github.com/victoryforphil/bucket-streamer/blob/273c7f0edb42924cbceaf5f9a8110b24673451e6/AGENTS.md) — Rust import, error, and documentation conventions.
- [Current skill template](https://github.com/victoryforphil/skill_issue/blob/bef852dfb857d3d7d72923dbff100fc27da225e9/meta/vfp-meta-skill-author/skill.template.md) — format.

## Linked Skills

- [ALWAYS] [[meta/vfp-meta-markers/SKILL|vfp-meta-markers]] — Interpret markers. [Source](https://github.com/victoryforphil/skill_issue/blob/bef852dfb857d3d7d72923dbff100fc27da225e9/meta/vfp-meta-markers/SKILL.md).

## Amendments
