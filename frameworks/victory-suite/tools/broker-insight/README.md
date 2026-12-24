# Broker Insight

A desktop and web workbench for `vs-broker` traffic, with a Rust CLI for the
terminal. It is a port of
[ZMQ Insight](https://github.com/victoryforphil/zmq-insight/tree/dd49b53e998536832111ab0e625d5793302324d7)
with the ZeroMQ bridge replaced by Zenoh and the `vs-broker` wire types.

![Broker Insight showing a live task exchange and a decoded TaskResponse](docs/images/workbench.png)

- **Traffic:** Subscribe to a Zenoh key expression, filter by key or decoded content, pause capture, and pin messages.
- **Message:** View each payload as a typed broker message, as generic MessagePack, or as raw text, JSON, or hex.
- **Request and Reply:** Run a captured task on a node and inspect the matching `TaskResponse`.
- **Connections:** Save endpoints and keys.
- **Docking:** Drag tabs to move or stack panes, drag dividers to resize, and reopen panes from the toolbar. Wide and compact layouts are saved separately.

In the traffic pane, press `/` to focus the filter and use the arrow keys to
step through focused rows.

## Web app

Install [Bun](https://bun.com/) and Rust, then run these commands from
`frameworks/victory-suite/tools/broker-insight`.

```sh
bun install --frozen-lockfile
bun run build
bun run start     # http://127.0.0.1:3030
```

**Broker traffic** is selected on first launch. It discovers peers by multicast
and subscribes to `vs-broker/v1/dev/nodes/*/*`. If you have no broker running,
start the demo pair in two more terminals.

```sh
bun run demo:broker
bun run demo:node
```

Use `PORT` to change the port. `INSIGHT_ENDPOINT` and `INSIGHT_KEY_PREFIX`
change where the starter connections point. To work on the frontend, run
`bun run dev:api` and `bun run dev`, then open the Vite address. Set
`BRIDGE_URL` for Vite if the bridge is not on port 3030.

### Docker Compose

```sh
docker compose up --build
```

This runs the web app with its own demo broker and node, connected over
explicit TCP endpoints. Set `INSIGHT_PORT` to change the published port.

## Desktop app

Install the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)
for your platform, then run one of these from `frameworks/victory-suite/tools/broker-insight`.

```sh
bun run desktop dev
bun run desktop build --bundles deb -- --locked
```

The binary embeds the frontend and bridge, listens on a free loopback port, and
stores connections and layouts in the app's data directory. `src-tauri` is its
own Cargo workspace, so building the Rust crates at the repository root does
not need WebKitGTK or a built frontend.

If the window stays blank and the log says `Failed to create GBM buffer`, start
the app with `WEBKIT_DISABLE_DMABUF_RENDERER=1`. This happened under XWayland
with an NVIDIA GPU.

## Connections

| Type | Key | Use |
| --- | --- | --- |
| SUB | Any key expression, such as `vs-broker/v1/dev/nodes/*/*` | Capture publications |
| REQ | One node's inbox, such as `vs-broker/v1/dev/nodes/1/inbox` | Run a task on that node |

Leave the endpoint empty for multicast discovery, or enter a peer such as
`tcp/127.0.0.1:7447`.

### Sending requests

Open a REQ connection for the node, select a captured `ExecuteTask` message,
and choose **Use as request**. You can edit the inputs before sending. The
bridge gives each request a new execution ID outside the range the broker
starts from, so the broker ignores the response.

**A request runs the task on the live node.** Its side effects are real, and
the current node adapter returns an error if the task ID is not registered. The
demo node exits when that happens. Task IDs change when a node restarts, so
capture a new message after a restart.

![A captured task sent to an isolated node, with its reply](docs/images/request-console.png)

## CLI

The CLI writes JSON Lines to stdout and connection status to stderr. Build from
the repository root, then run the broker, inspector, and node in three
terminals, in that order. Wait for the inspector to print `Subscribed to`
before starting the node to capture its task registration.

```sh
cargo build --locked -p broker-insight -p vs-broker

# Terminal 1: broker and local listener
target/debug/broker_zenoh_server --endpoint tcp/127.0.0.1:17447

# Terminal 2: inspector
target/debug/broker-insight zenoh --endpoint tcp/127.0.0.1:17447 | tee capture.jsonl

# Terminal 3: talker
target/debug/broker_zenoh_client --endpoint tcp/127.0.0.1:17447
```

You should see `NewTask` and `TaskResponse` on the node's `outbox` and
`ExecuteTask` on its `inbox`. Each response carries the matching execution ID
and an incrementing `test/topic/a` value. For example, extract the values with
`jq`.

```sh
jq -c '.decoded.TaskResponse.outputs[]? | {
  topic: (.topic.sections | map(.display_name) | join("/")),
  value
}' capture.jsonl
```

Omit `--endpoint` on all three commands to use multicast discovery. Use
`--key-expr` to select a different prefix, node, direction, or arbitrary Zenoh
publication.

### TCP relay

TCP inspection is available in the CLI only. It relays one node connection to the broker and captures both
directions. Point the node at the inspector's listening port.

```sh
# Terminal 1
target/debug/broker_tcp_server --address 127.0.0.1 --port 3000

# Terminal 2
target/debug/broker-insight tcp --listen 127.0.0.1:3001 --upstream 127.0.0.1:3000

# Terminal 3
target/debug/broker_tcp_client --port 3001
```

The relay uses MessagePack boundaries, which can span multiple TCP reads. If
it cannot frame the stream in one direction, it reports the error and keeps
forwarding in both directions. Restart the relay for a new node connection.

### Payload formats

Set `--format broker` (the default) for typed broker messages, `--format msgpack`
for a schema-independent view of any MessagePack value, or `--format json` for JSON
payloads on Zenoh. Use `--format hex` for a hex dump or `--format raw` for the
original frame alone. Each record includes the source, receipt time in Unix
milliseconds, and original frame byte count, base64, and text when UTF-8.
A payload that fails decoding still includes its frame and a `decode_error`
field. Inspection is limited to 64 KiB per frame.

## Scope

- Captures show publications made while the inspector is subscribed. Start it before a node to see that node's `NewTask`.
- Like any Zenoh subscriber, the inspector counts as a match for the adapter's publisher. A node or broker that is waiting for its peer starts publishing once the inspector subscribes.
- The app keeps the latest 300 messages in memory. It drops messages when it falls behind, so it does not hold up the broker, and reports the number dropped.
- Messages are limited to 64 KiB. Larger ones are skipped with a notice.
- The bridge only answers local, same-origin requests. The Zenoh peer itself listens on all interfaces, as Zenoh peers do by default.

## Source layout

- `src`, `shared`: React frontend. `src/components/instrument` comes from the [Instrument UI](https://instrument-ui.victoryforphil.workers.dev) registry and is unmodified.
- `bridge`: Rust library and CLI. `zenoh.rs` and `tcp.rs` own the transports, `decode.rs` owns the payload views, and `server.rs` serves the app.
- `src-tauri`: desktop shell.

Broker Insight keeps ZMQ Insight's [MIT license](LICENSE).
