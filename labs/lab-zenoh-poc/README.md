# Zenoh broker lab

Run two Zenoh peers to send one real `TaskTicker` output. By default, Zenoh
discovers peers on the local network using UDP multicast and exchanges broker
messages over TCP. The receiver decodes and prints the sender's MessagePack
`TcpBrokerMessage::Outputs` batch.

Build from the lab directory. The lab uses its own Cargo workspace and lockfile.

```sh
cd labs/lab-zenoh-poc
cargo build --locked
```

Run the receiver, then run the sender in a second terminal within 30 seconds.

```sh
# Terminal 1
RUST_LOG=lab_zenoh_poc=info cargo run -p lab-zenoh-poc --locked -- recv

# Terminal 2
RUST_LOG=lab_zenoh_poc=info cargo run -p lab-zenoh-poc --locked -- send --topic test/topic/a
```

The receiver prints an `Outputs` batch with one datapoint at `test/topic/a`
with value `Integer(1)`. The sender waits for a matching subscription before
publishing, then prints a confirmation. Both peers exit after one message.

Use `--endpoint` on both peers to connect directly when multicast is
unavailable. Set the receiver's listen address and point the sender at that
address, for example `--endpoint tcp/127.0.0.1:17447` on the same machine.
This uses explicit TCP peering and disables multicast discovery.

Set the same `--key` on both peers to change the Zenoh key. The sender's
`--topic` sets the datastore topic inside the payload. Use `--timeout-secs` to
change the deadline.

```sh
cargo run -p lab-zenoh-poc --locked -- send --help
cargo run -p lab-zenoh-poc --locked -- recv --help
```

From the repository root, use `./cli.sh moon run zenoh-lab:test` for its checks.

The lab uses `vs-logging` for console and file logs. Set
`RUST_LOG=lab_zenoh_poc=debug` to see session and subscription details, or set
`VS_LOG` to choose a log file path.
