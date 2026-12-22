# vs-broker

The Victory Suite broker. A broker node system with commanders, task
definitions, and TCP/channel adapters, built on `vs-data-store` and `vs-wtf`.

Part of the [Victory Suite](../) workspace (under `libs/`).

## TCP binaries

`broker_tcp_server` and `broker_tcp_client` accept `-a` / `--address` and
`-p` / `--port`. The server binds to `0.0.0.0:3000` by default and the client
connects to `127.0.0.1:3000`. Use `--help` to see all options.

Set `BROKER_TCP_SERVER_ADDRESS` and `BROKER_TCP_SERVER_PORT` for the server, or
`BROKER_TCP_CLIENT_ADDRESS` and `BROKER_TCP_CLIENT_PORT` for the client.
Command-line flags take precedence.

## Protocol files

```sh
protoc --proto_path=../admin-proto pubsub_admin.proto --grpc-web_out=import_style=typescript,mode=grpcwebtext:src --js_out=import_style=commonjs,binary:src
```
