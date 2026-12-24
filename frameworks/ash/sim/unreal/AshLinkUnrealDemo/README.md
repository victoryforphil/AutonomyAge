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
| `AdditionalPluginDirectories` naming a folder that holds only the plugin | Editor build, Development package, and packaged run pass. Needs the plugin one folder level down, for example `AshLinkUnrealPlugin/AshZenoh/`. |
| `AdditionalPluginDirectories: [ ".." ]` with the current layout | Builds and packages, but the packaged game does not start, because the folder also holds this project. |
| `AdditionalPluginDirectories` naming the plugin folder itself | The plugin is not found. |
| Link at `Plugins/AshZenoh` | Editor build fails with Unreal Build Accelerator on, at the `libzenohc.so` copy step. With `-NoUBA` the editor build, package, and packaged run pass. |
| Real copy at `Plugins/AshZenoh` | Editor build passes. It duplicates the source. |

See the [import task note](../../../../../docs/tasks/ash-framework-import.task.md)
for how these were checked.
