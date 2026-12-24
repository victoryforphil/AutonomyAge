---
title: Autonomy tooling monorepo layout
type: design
status: todo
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
  victory-suite/
    crates/
      vs-broker/
      vs-data-store/
    tools/
      broker-insight/
    examples/
labs/
  lab-zenoh-poc/
tools/
  ardupilot-sitl/
```

Victory Suite is the home proposed for the current runtime bundle. Ash and
Arrowhead are separate frameworks.

| Area | Owns | Dependency boundary |
| --- | --- | --- |
| `common/` | Components with an independent use case, public contract, and quickstart. | May depend on other common crates. |
| `frameworks/<name>/` | A runtime bundle with crates, tools, examples, and other framework assets. | May depend on common and its own components. Put shared cross-framework contracts in common when they have a clear owner. |
| `labs/<name>/` | Independently runnable experiments with their own setup and dependencies. | Labs can consume the libraries they are testing. Keep maintained crates free of lab dependencies. |
| `tools/` | Repository-wide tooling, such as simulator setup. | Framework-specific tools live with the framework that owns them. |

## Migration

1. Establish release readiness and enrollment by crate before moving paths.
   Choose the first release batch using the
   [readiness audit](crate-release.design.md#readiness-audit).
2. Move the common crates and the runtime bundle in a follow-up with workspace
   paths, manifests, documentation links, and CI checks updated together.
   Keep Cargo at the root for maintained Rust code. Give each lab its own Cargo
   workspace or other build entry point and invoke it separately when needed.
3. Promote a framework component into `common/` when another consumer can
   use it through a framework-neutral API. Extract the smallest usable contract
   and keep the framework's adapter next to its runtime.

Release enrollment follows Cargo manifests across folder moves. Keep
framework and common crate versions independent by default. Use an explicit
version group for a bundle with a shared compatibility contract. A later split
into standalone repositories can retain the existing crate names, public
versions, changelogs, and registry ownership.
