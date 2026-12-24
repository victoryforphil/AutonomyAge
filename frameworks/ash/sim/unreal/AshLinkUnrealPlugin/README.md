# AshLinkUnrealPlugin

The standalone UE 5.8 Zenoh plugin, with a runtime module (`AshZenoh`), an
editor module (`AshZenohEditor`), and demo content. Linux x86-64 only.

## Names

The folder is `AshLinkUnrealPlugin`. The plugin inside it is still `AshZenoh`:
`AshZenoh.uplugin`, content mounted at `/AshZenoh`, C++ classes under
`/Script/AshZenoh`, and the `AshZenoh*` module, Blueprint, and test names.

Unreal takes a plugin's name and mount point from the `.uplugin` file name, not
the folder. The saved assets refer to `/AshZenoh/...` and `/Script/AshZenoh`,
so keeping these names loads them unchanged. A rename would need core redirects
and resaved assets.

## Build

This folder is the only tracked copy of the plugin. For the demo, run
`./cli.sh moon run ash:unreal-build` from the repository root. The
[demo README](../AshLinkUnrealDemo/README.md) describes the setup script.

In another project, install the folder as `Plugins/AshZenoh`, then build the
pinned zenoh-c library once, before the first Unreal build. It is not committed.

```sh
UE_ROOT=/path/to/Linux_Unreal_Engine_5.8 Scripts/provision_zenoh_c.sh
```

The plugin depends on the engine's `JsonBlueprintUtilities` plugin. The
diagnostics panels are a separate plugin that lives with the demo.

Use, Blueprint API, and tests are in the
[plugin notes](../../../docs/ashsim-zenoh.note.md).
