---
title: QuadLink
type: note
status: active
---

# QuadLink

The node adapts SkyCanvas Gen 1's Python MAVSDK connection, background telemetry tasks, and NED waypoint task. Loki's Showtime setup provides the SITL reference. The CLI publishes incoming MAVLink messages over Zenoh alongside the Gen 1 telemetry tasks. Calling `Quad.run(mission=...)` lets an application supply its own mission task and queue waypoints after MAVSDK reports local, global, and home position readiness. [SkyCanvas Gen 1](https://github.com/AndreasLabs/SkyCanvas/tree/2c444740f6e86cbe409a5259f0fd02ac25a28078/quad_app) · [Loki Showtime](https://github.com/AndreasLabs/loki/tree/9aa5800d009562b2dcb0bdd920bbf4b011cd054b/showtime)

```sh
# from frameworks/ash
../../cli.sh moon run ash:uv-sync
../../cli.sh sitl up
proto run uv -- run --no-sync node-quadlink --duration 10 --save-log
../../cli.sh sitl down
```

The default MAVSDK connection is `tcpout://127.0.0.1:15760`, the host port of AutonomyAge's [ArduPilot SITL](../../../tools/ardupilot-sitl/README.md). Change `--connection` to match an overridden `AUTONOMYAGE_SITL_PORT`. `--mavsdk-port` controls the separate local SDK server port.

Local north-east-down telemetry arrives once ArduPilot has a valid position and velocity estimate. Use a longer capture or start SITL with `AUTONOMYAGE_SITL_SPEEDUP=4` to observe it after startup. [ArduPilot telemetry behavior](https://docs.foxglove.dev/docs/getting-started/frameworks/ardupilot/)

Select a YAML file with `--config` or `ASH_QUADLINK_CONFIG`. YAML uses names such as `connection_string`, `telemetry_rate_hz`, and `save_log`. Environment variables such as `ASH_QUADLINK_TELEMETRY_RATE_HZ` override YAML. CLI arguments override both sources. `--save-log` writes `quadlink.log` to the Ash logs directory. Use `--log-file` for an explicit path.

## Live MAVLink over Zenoh

QuadLink listens on `tcp/127.0.0.1:7447` by default. It publishes on `ash/mavlink/<system_id>/<component_id>/<message_name>`. Each JSON packet has the message name as `kind` and a `payload` with the source IDs and MAVLink `fields`. The MAVSDK connection supplies messages it can decode. Use `--zenoh-listen` to change the endpoint and point subscribers at it. Use `--no-zenoh` to run telemetry without publishing.

For a SITL throughput test, run `proto run uv -- run --no-sync node-quadlink --mavlink-stream-rate-hz 100`. This requests 100 Hz for every ArduPilot MAVLink stream group on the link and replaces QuadLink's usual per-message rate setup. ArduPilot schedules those groups subject to its own limits. Heartbeats and other separately scheduled messages retain their own cadence. QuadLink publishes the complete field object MAVSDK returns for each decoded message. [ArduPilot stream requests](https://docs.ardupilot.org/dev/docs/mavlink-requesting-data.html)
