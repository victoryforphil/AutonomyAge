# AshLinkUnrealDemo

A UE 5.8 example project for the [`AshZenoh` plugin](../AshLinkUnrealPlugin/README.md).
The project and its game module keep the name `AshSim` (`AshSim.uproject`), so
existing asset references load.

`Plugins/` carries `AshZenohDiagnostics` and `ImGui`.

## The plugin is not wired in yet

`AshSim.uproject` enables `AshZenoh`, but this project has no copy of it, so it
will not open or build as checked out. How it should consume
`../AshLinkUnrealPlugin` is an open decision.

| Option | Result on UE 5.8.4 Linux |
| --- | --- |
| `"AdditionalPluginDirectories": [ ".." ]` in `AshSim.uproject` | Editor build and packaging pass. Pointing it at the plugin folder itself finds nothing. |
| Link at `Plugins/AshZenoh` | Fails with Unreal Build Accelerator on, at the `libzenohc.so` copy step. Builds with `-NoUBA`. |
| Real copy at `Plugins/AshZenoh` | Editor build passes. It duplicates the source. |

See the [import task note](../../../../../docs/tasks/ash-framework-import.task.md)
for how these were checked.
