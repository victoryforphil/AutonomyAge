---
title: Broker traffic inspection
type: task
key: broker-insight
branch: codex/broker-insight
pr: https://github.com/victoryforphil/AutonomyAge/pull/62
desc: Port the ZMQ Insight web and desktop apps to vs-broker traffic.
status: done
update: Web and desktop port finalized for PR #62.
last_updated: 2026-12-22
---

## Context

- Port the full `zmq-insight` app (React UI, Rust bridge, and Tauri shell) into `frameworks/victory-suite/tools/broker-insight`, with Zenoh in place of ZeroMQ.

## Todos

- [x] Capture and decode the Zenoh talker and listener exchange.
- [x] Reuse broker message types and capture both directions of the TCP demo.
- [x] Open a draft pull request.
- [x] Port the web app and run requests against an isolated node.
- [x] Build and launch the Tauri desktop app.

## State

- Zenoh capture recorded task registrations, executions, and responses with tick values `1` and `2` on `test/topic/a`.
- The web and desktop apps showed live traffic from the multicast demo pair.
- TCP inspection stays in the CLI, because pausing a relay in the app would cut off the node.
- TCP capture recorded registrations, executions, inputs, outputs, and responses.

## Followups

- Consider adding frontend and desktop builds to CI. The existing workspace jobs cover the bridge.

## Links

- [Tool usage](../../frameworks/victory-suite/tools/broker-insight/README.md)
- [Upstream app](https://github.com/victoryforphil/zmq-insight/tree/dd49b53e998536832111ab0e625d5793302324d7)
