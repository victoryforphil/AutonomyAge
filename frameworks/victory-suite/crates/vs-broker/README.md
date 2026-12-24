# vs-broker

The Victory Suite broker. A broker node system with commanders, task
definitions, and TCP, channel, and Zenoh adapters, built on `vs-data-store` and
`vs-wtf`.

Part of the [Victory Suite](../) workspace (under `libs/`).

## TCP binaries

`broker_tcp_server` and `broker_tcp_client` accept `-a` / `--address` and
`-p` / `--port`. The server binds to `0.0.0.0:3000` by default and the client
connects to `127.0.0.1:3000`. Use `--help` to see all options.

Set `BROKER_TCP_SERVER_ADDRESS` and `BROKER_TCP_SERVER_PORT` for the server, or
`BROKER_TCP_CLIENT_ADDRESS` and `BROKER_TCP_CLIENT_PORT` for the client.
Command-line flags take precedence.

## Zenoh talker and listener

Run these commands from the workspace root in separate terminals. The server
runs the broker and a local listener node, connected through a channel adapter
as in the TCP demo. The client runs a talker node over Zenoh. The broker
schedules the talker at one-second intervals and delivers each value to the
listener.

```sh
cargo build --locked -p vs-broker --bin broker_zenoh_server --bin broker_zenoh_client

# Terminal 1 — listener
RUST_LOG=broker_zenoh_server=info target/debug/broker_zenoh_server

# Terminal 2 — talker
RUST_LOG=broker_zenoh_client=info target/debug/broker_zenoh_client
```

Both processes use multicast discovery by default. Match `--node-id` and
`--key-prefix` within each pair, and use a distinct combination for every
pair running on the same network. Pass `--endpoint tcp/127.0.0.1:17447` to
both processes for explicit TCP peering on one machine. The server listens
on that endpoint and the client connects to it.

Each outbound message waits up to 30 seconds for a matching subscription.
Use `--match-timeout-secs` to change that wait. The broker's deadline for a
blocking task response is 500 ms. Restart both processes to register the
demo tasks again.
Each terminal logs its role and the incrementing `test/topic/a` value through
`vs-logging`.

Use [broker-insight](../../tools/broker-insight/) to inspect the traffic in a
third terminal.

Each broker adapter serves one configured node. `ZenohBrokerConfig` exposes
`queue_capacity`, `match_timeout`, and `match_poll_interval`.

The same startup fields are available as environment variables with the
`BROKER_ZENOH_SERVER_` or `BROKER_ZENOH_CLIENT_` prefix. For example, set
`BROKER_ZENOH_CLIENT_MATCH_TIMEOUT_SECS` to change the client's timeout.

## Admin protocol generation

```sh
protoc --proto_path=../admin-proto pubsub_admin.proto --grpc-web_out=import_style=typescript,mode=grpcwebtext:src --js_out=import_style=commonjs,binary:src
```
