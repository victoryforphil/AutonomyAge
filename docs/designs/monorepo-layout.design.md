---
title: Autonomy tooling monorepo layout
type: design
status: active
tags:
  - layout
  - rust
---

# Autonomy tooling monorepo layout

Use directory ownership to show where a component belongs. Keep crate names and
registry versions stable when moving directories.

```text
common/
  vs-dir/
  vs-logging/
  vs-wtf/
  gdac/
    gdac-derive/
    gdac-build/
    examples/
frameworks/
  arrowhead/
    crates/       # Node and message crates, with the umbrella crate at the root
  ash/
    crates/       # Framework, node, and message crates
  victory-suite/
    crates/
      vs-broker/
      vs-data-store/
    tools/
      broker-insight/
labs/
  lab-zenoh-poc/
tools/
  ardupilot-sitl/
```

Victory Suite owns the current runtime bundle. Ash and Arrowhead are separate
frameworks. Arrowhead's original Rust starter and GPLv3 license came from
`project-arrowhead`.

| Area | Owns | Dependency boundary |
| --- | --- | --- |
| `common/` | Components with an independent use case, public contract, and quickstart. | May depend on other common crates. |
| `frameworks/<name>/` | A runtime bundle with crates, tools, examples, and other framework assets. | May depend on common and its own components. Put shared cross-framework contracts in common when they have a clear owner. |
| `labs/<name>/` | Independently runnable experiments with their own setup and dependencies. | Labs can consume the libraries they are testing. Keep maintained crates free of lab dependencies. |
| `tools/` | Repository-wide tooling, such as simulator setup. | Framework-specific tools live with the framework that owns them. |

## Workspaces

The root Cargo workspace owns maintained Rust code and framework starters.
It declares shared first-party dependencies for members to inherit with
`workspace = true`. The Zenoh lab owns a separate workspace and lockfile.

Moon exposes focused `check`, `build`, and `test` tasks at `ash`,
`arrowhead`, `victory-suite`, and `zenoh-lab`. Run the maintained workspace
with `./cli.sh cargo test` or one project with
`./cli.sh moon run arrowhead:test`.

Promote a framework component into `common/` when another consumer can use it
through a framework-neutral API. Extract the smallest usable contract and keep
the framework's adapter next to its runtime.

Release enrollment follows Cargo manifests across folder moves. Keep
framework and common crate versions independent by default. Use an explicit
version group for a bundle with a shared compatibility contract. A later split
into standalone repositories can retain the existing crate names, public
versions, changelogs, and registry ownership.
