---
title: AshSim Zenoh and JSON Blueprints
type: plan
status: proposed
---

# AshSim Zenoh and JSON Blueprints

> Historical design from the source repository `ash`. Paths such as `sim/AshSim/Plugins/AshZenoh/` predate the import; the plugin is now in `sim/unreal/AshLinkUnrealPlugin/`.

Build `AshZenoh` as a UE 5.8 runtime project plugin at `sim/AshSim/Plugins/AshZenoh/`. Start with the installed UE 5.8.4 Linux editor and a packaged Linux build. Unreal discovers project plugins through the capitalized `Plugins` directory next to `AshSim.uproject`. [AshSim project](../sim/unreal/AshLinkUnrealDemo/AshSim.uproject) · [Epic plugin layout](https://dev.epicgames.com/documentation/unreal-engine/plugins-in-unreal-engine#pluginfolders)

## Dependencies

- Wrap Eclipse `zenoh-c` 1.10.2 in a private C++ adapter. This matches the Zenoh versions in Ash's Python lockfile and Broker Insight. Use a pinned Linux x86-64 release artifact with checksum verification and stage the shared library through UnrealBuildTool. Check its dependencies in a packaged build on the target Linux baseline. A pinned source build is the fallback for a binary compatibility issue. `zenoh-cpp` is an optional C++ convenience layer that still needs a native Zenoh backend. [Zenoh C release](https://github.com/eclipse-zenoh/zenoh-c/releases/tag/1.10.2) · [Zenoh C++ binding](https://github.com/eclipse-zenoh/zenoh-cpp) · [Epic third-party integration](https://dev.epicgames.com/documentation/unreal-engine/integrating-third-party-libraries-into-unreal-engine)
- Enable Epic's bundled **Json Blueprint Utilities**. The local 5.8.4 installation marks it Beta and includes a runtime module plus an uncooked graph module. It supplies `Load Json from String`, `Get Json String`, `Get Field`, `Set Field`, `Has Field`, and struct-to-JSON conversion. Validate nested objects and arrays in a packaged Blueprint. Add a small `UBlueprintFunctionLibrary` over `FJsonObjectWrapper` and Unreal's `Json` module for ergonomic gaps such as `Make Empty Object`, nested-object access, or explicit JSON null. [Epic 5.8 Blueprint JSON API](https://dev.epicgames.com/documentation/unreal-engine/API/Plugins/JsonBlueprintUtilities/UJsonBlueprintFunctionLibrary?application_version=5.8)

## Blueprint API and threading

- A `UGameInstanceSubsystem` owns one Zenoh session per game instance. Expose asynchronous `Open Session` and `Close Session`, `Subscribe` and `Unsubscribe` with a subscription handle, and `Publish JSON`. Report session state and operation errors to Blueprints. Keep the private transport API byte-oriented so additional codecs can be added without changing the session model. [Epic 5.8 subsystem lifetimes](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Engine/USubsystem?application_version=5.8)
- Zenoh callbacks copy the key, encoding, and payload into a bounded queue. Deliver message events on the game thread with a per-frame budget and a drop counter. Stop delivery during teardown, close subscriptions and the session, and release native callback state after callbacks have finished. Distinguish session startup from receiving the first sample so the editor can show when telemetry actually arrives.
- Emit the concrete key and raw UTF-8 JSON text in the Blueprint message event. Parse once where the graph needs structured fields. Serialize outgoing JSON objects to UTF-8 and set Zenoh's encoding to `application/json`. Return clear errors for invalid publish keys, invalid subscription expressions, and malformed incoming JSON.

## QuadLink first integration

Use the same peer configuration as Broker Insight. Connect directly to `tcp/127.0.0.1:7447`, with explicit endpoint settings and multicast disabled. QuadLink provides the listener. Subscribe to `ash/mavlink/**` during exploration and narrow the first demo to `ash/mavlink/*/*/HEARTBEAT`. [QuadLink wire format](quadlink.note.md#live-mavlink-in-broker-insight) · [Zenoh deployment](https://zenoh.io/docs/getting-started/deployment/)

The subscriber receives keys in the form `ash/mavlink/<system_id>/<component_id>/<message_name>`. Read `kind`, then descend through `payload` to `fields`. The source IDs are `payload.system_id` and `payload.component_id`. QuadLink can emit JSON null for non-finite MAVLink values, so a Blueprint reading a numeric field should handle missing and null values. For the outbound demo, publish a standalone JSON object or an Ash-style `kind`/`payload` envelope on `ash/sim/demo` and receive it in a Python subscriber. QuadLink currently publishes telemetry only. [QuadLink publisher](../autonomy/nodes/node-quadlink/src/node_quadlink/publish.py) · [Ash packet codec](../autonomy/framework/ash-packet/src/ash_packet/__init__.py)

## Implementation order

1. Get the runtime plugin and pinned native library loading in the Linux editor and in a packaged build. Confirm direct Python-to-Unreal and Unreal-to-Python Zenoh exchange.
2. Wire session and subscription nodes with game-thread delivery. Check repeated Play In Editor start/stop, a missing endpoint, and a publisher restart.
3. Wire the JSON nodes into one sample Blueprint. Decode a real QuadLink heartbeat and publish a nested JSON object back to Python. Exercise arrays, null, Unicode, and invalid JSON.
4. Run the same flow in a packaged Linux build. Check that telemetry bursts respect the queue budget and that closing the game leaves no active subscriptions.

## ImGui diagnostics

Add a toggleable Dear ImGui overlay for development builds. Pin the Unreal integration and retain its license notices. The UnrealImGui 5.8 update is a candidate with published Windows verification. Confirm that the chosen revision works on AshSim's Linux 5.8.4 installation. Keep the overlay separate from the Zenoh runtime and Blueprint API so Shipping can exclude it. [UnrealImGui 5.8 candidate](https://github.com/segross/UnrealImGui/pull/73)

- **Incoming messages** shows arrival time, key, encoding, and payload preview. Select a row to inspect the JSON. Include a key filter, pause, clear, and bounded history.
- **Stats and status** shows the endpoint, session state, active subscriptions, last message age, RX/TX totals and rates, queue drops, and the last error where available. Read from the existing subsystem so the UI shares its session and counters.
- Document the overlay and input toggle and how to view live QuadLink heartbeats. Verify that both panels render and update in Linux PIE and packaged Development. Verify that the Shipping target excludes ImGui and retains Zenoh functionality.
