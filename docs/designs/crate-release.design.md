---
title: Crate releases
type: design
status: active
tags:
  - release
  - rust
---

# Crate releases

Merge ordinary work to `main`. Release-plz opens or updates one release PR with
the changed public crates, their versions, dependency requirements, and
changelogs. Merge that PR to publish to crates.io and create a tag and GitHub
release per crate.

## Why merge a release PR

| Trigger | Tradeoff |
| --- | --- |
| Every merge to `main` | Ships fixes immediately. Each code merge also commits to publishing the resulting package versions. |
| Release PR merge | Batches several code PRs and gives the maintainer a reviewable list of versions and notes. The merge is the publish approval. |
| Maintainer-pushed release tag | Gives an explicit trigger. Someone still has to coordinate the version, tag, commit, and sibling dependencies. |

Use the release PR option. Tags are created by the publish job and use the
`<crate>-v<version>` format. [Release-plz configuration](https://release-plz.dev/docs/config#the-release_always-field)

## Crate selection and versions

- Set `publish = ["crates-io"]` in the Cargo manifest once a crate is ready.
  Keep internal crates and pending releases on `publish = false`.
- PR CI tests edited crates in one Cargo invocation and adds one all-feature
  test job for each edited public crate. Files inside a nested crate belong
  to that crate.
  Root manifest, lockfile, and release configuration edits select all opted-in
  crates on ordinary PRs. On the release PR the generated lockfile stays out
  of crate selection, and CI checks the changed crate archives together so
  Cargo can resolve new siblings in the same batch.
- Release-plz compares package contents and registry state. The first release
  uses the manifest version, and ordinary changes to a published crate
  get a patch bump. Use a Conventional Commit breaking change marker
  such as `feat(time)!: change the epoch type` for intentional breaking changes.
  Release-plz also checks for detectable API breaks. Review the generated
  version and dependency changes before merging.
- Group crates that share a compatibility contract with `version_group`.
  GDAC and its derive crate use the `gdac` group. Release-plz aligns the
  next versions of group members when they are updated, including required
  dependent updates. Directory membership alone leaves versions independent.
- The publish job uses the approved release snapshot and publishes in dependency
  order. A batch can partially publish if a later crate fails.

[Release-plz version groups](https://release-plz.dev/docs/config#the-version_group-field)

## Request a major or minor bump

Run **Crate Release** on `main` from the Actions tab and select `major` or
`minor`. A major bump such as `0.0.1` to `1.0.0` resets the minor and patch.
A minor bump such as `0.0.1` to `0.1.0` resets the patch.

Optionally enter comma-separated public crate names. An empty field uses the
pending release set, or every opted-in crate when the set is empty. The job
keeps other pending changes, updates workspace dependencies, and respects
version groups. It opens the replacement before closing the previous release
PR.

Automatic planning leaves a manual release PR in place. Rerun the bump after
new work lands on `main` to include that work without losing the selected bump.
Merging the replacement is the publish approval.

## CI cost controls

- Draft PRs defer Rust jobs until ready. Documentation
  outside a crate can merge without a Rust build. Ordinary merges do not
  duplicate the PR's Rust test run.
- Use `ci:full` for workspace-wide Rust tests or run the **Rust** workflow
  from Actions. Use `ci:coverage` to generate an optional coverage artifact.
- Release feature tests and packaging checks remain part of **Rust checks**
  on release PRs.

## Enable the first batch

1. Complete the readiness work for the first dependency-closed batch. Set the
   intended initial versions, add descriptions and approved license metadata,
   and add registry versions to any sibling path dependencies. Test the
   normalized archives together with `cargo package --locked --all-features -p
   <crate> -p <dependent>`.
2. For automatic PR checks, install a repository-scoped GitHub App with
   **Contents** and **Pull requests** read/write. Set the repository variable
   `RELEASE_APP_CLIENT_ID` and secret `RELEASE_APP_PRIVATE_KEY`. You can also
   allow GitHub Actions to create PRs in repository settings and use the
   built-in token. Approve workflow runs on the bot PR when GitHub prompts.
   Keep edits to the release PR on the bot branch automated so release-plz
   can update it in place.
3. Require the **Rust checks** status and an up-to-date branch before merging
   into `main`. Create a GitHub environment named `crates-io` for the
   publishing job. Allow `vfp/agent/release-plz-*` in its deployment branch
   policy. GitHub uses the PR head branch for this environment check.
4. Add an expiring crates.io API token to that environment as
   `CARGO_BOOTSTRAP_TOKEN`. Scope it to the first batch and `publish-new`.
   Include `publish-update` if the same batch also updates existing crates.
5. After merging the enrollment changes, set `CRATE_RELEASE_ENABLED` to
   `true` and run **Crate Release** on `main`. Review the generated PR
   and merge it when CI passes.
6. Once the crates exist, configure each crate's Trusted Publisher with this
   repository, `crate-release.yaml`, and the `crates-io` environment.
   Remove and revoke the bootstrap token. Later publish jobs use OIDC.

You can also bootstrap locally by running
`release-plz update --registry crates-io` on a fresh
`vfp/agent/release-plz-` branch based on `main` and opening a PR from that branch.

For subsequent new crates, use the bootstrap token for the enrollment batch
while it is needed. If existing crates are configured to require Trusted
Publishing, bootstrap new names in a batch without updates to those existing
crates, or bootstrap the new names separately before enrollment.

[Release-plz GitHub App setup](https://release-plz.dev/docs/github/token#use-a-github-app)
· [crates.io Trusted Publishing](https://crates.io/docs/trusted-publishing)

## Recover a failed release

For a transient registry or authentication problem, fix the cause and rerun the
failed publishing job from the same merged PR. Versions already in the registry
are skipped. If a crate uploaded before its tag or GitHub release was created,
restore the missing tag and release from the approved commit and the crate's
changelog. If code or packaging needs to change after an upload, fix forward with
a new version for the affected crate. Keep the previous release's retry resolved
before merging the next release PR.

## Readiness audit

The first batch is `vs-dir` and `vs-logging` at `0.0.1` under Apache-2.0.
Prepare GDAC and its derive crate together after their license is resolved.
Release `vs-wtf` once its public time
semantics are defined and tested. Follow with datastore, then broker, as their
dependencies and behavior become ready. All eight library names returned 404
from crates.io during the audit. The first batch's lockfile update replaced the
yanked Serde and pin-project-lite versions found during package verification.

| Package | Work before enrollment |
| --- | --- |
| `vs-dir` | Enrolled. Apache-2.0 metadata, single dot-prefixed directory validation, and standalone usage are in place. [Config](../../common/vs-dir/src/config.rs) · [README](../../common/vs-dir/README.md) |
| `vs-logging` | Enrolled. Apache-2.0 metadata, a versioned `vs-dir` dependency, and the logging quickstart are in place. [Manifest](../../common/vs-logging/Cargo.toml) · [README](../../common/vs-logging/README.md) |
| `vs-wtf` | Add release metadata for the checked-in Apache-2.0 license. Make equality and ordering agree with normalized nanoseconds, define overflow and reversed-span behavior, and preserve nanosecond arithmetic at modern epochs. Update the README and test constructor, serde, and arithmetic boundaries. [Timecode](../../common/vs-wtf/src/timecode.rs) · [Timespan](../../common/vs-wtf/src/timespan.rs) |
| `gdac`, `gdac-derive` | Resolve MIT manifest metadata versus the bundled GPLv3 text. Version the optional `vs-dir` dependency. Correct the registry quickstart, the exact `conf` pin, and struct-level validation instructions. Discovery should handle a non-file candidate without hiding a valid lower-priority file. [GDAC manifest](../../common/gdac/Cargo.toml) · [README](../../common/gdac/README.md) · [Discovery](../../common/gdac/src/config/mod.rs) |
| `gdac-build` | Keep the Protobuf adapter private during the first wave. For a later release, settle license and public metadata and add a standalone build-script example with the supported Proto2 subset. [Manifest](../../common/gdac/gdac-build/Cargo.toml) · [Proto2 experiment](../../common/gdac/docs/proto-config-experiment.md) |
| `vs-data-store` | Version the sibling dependencies and reconcile metadata with the GPLv3 file. Fix duplicate raw batch callbacks, callbacks for deduplicated writes, retention at max age and row limits, and stale or missing typed `Option` values. Add a typed read/write example with listener and retention semantics. Verify which dependencies are used before trimming the demo and heavy unused dependencies. [Store](../../frameworks/victory-suite/crates/vs-data-store/src/database/mod.rs) · [Retention](../../frameworks/victory-suite/crates/vs-data-store/src/buckets/mod.rs) · [Deserializer](../../frameworks/victory-suite/crates/vs-data-store/src/primitives/serde/deserializer.rs) |
| `vs-broker` | Confirm the license and version its sibling dependencies. Cover idle ticks that must advance time and run due work. Fix subscription cursor timing and define whether `NewValues` delivers history or latest values. Add an in-process channel example and update the transport docs and obsolete Protobuf commands. [Tick and subscriptions](../../frameworks/victory-suite/crates/vs-broker/src/broker/mod.rs) · [README](../../frameworks/victory-suite/crates/vs-broker/README.md) |

Existing runtime tests pass despite the behavioral gaps. The audit reproduced
the time ordering and precision issues and the datastore notification,
retention, and typed-option failures through public APIs.

### Reuse to carry into release fixes

- The active broker and datastore already use `vs-wtf` timestamps. Once
  arithmetic preserves precision, reuse a typed elapsed operation for manual
  broker trigger arithmetic. Keep Tokio deadlines on its monotonic clock.
- The four broker CLIs already use GDAC and `vs-logging`. Use `tracing` for
  new instrumentation where spans are already in use. The existing `log`
  bridge covers older callers.
- The broker-insight apps still parse with Clap directly. Bring them onto GDAC
  when they need shared argument, environment, or file precedence. Share the
  two Zenoh CLIs' common settings when the roles can keep their defaults and
  prefixes.
