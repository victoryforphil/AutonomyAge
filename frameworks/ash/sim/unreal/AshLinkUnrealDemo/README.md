# AshLinkUnrealDemo

A UE 5.8 example project for the [`AshZenoh` plugin](../AshLinkUnrealPlugin/README.md).
The project and its game module keep the name `AshSim` (`AshSim.uproject`), so
existing asset references load.

`Plugins/` carries `AshZenohDiagnostics` and `ImGui`. The setup script adds
`Plugins/AshZenoh`, a copy of `../AshLinkUnrealPlugin` that Git ignores. The
demo does not open until that copy exists.

## Set up and build

Requirements: Linux x86-64, UE 5.8, Git LFS, `git`, `rustup`, `objdump`, and
network access for the first zenoh-c build.

From the repository root:

```sh
export UE_ROOT=/path/to/Linux_Unreal_Engine_5.8   # default: /mnt/data/engines/Linux_Unreal_Engine_5.8.4
./cli.sh moon run ash:unreal-build      # deploy the plugin, then build the editor target
"$UE_ROOT/Engine/Binaries/Linux/UnrealEditor" "$PWD/frameworks/ash/sim/unreal/AshLinkUnrealDemo/AshSim.uproject"
```

| Moon task | Command without Moon | What it does |
| --- | --- | --- |
| `ash:unreal-deploy` | `frameworks/ash/sim/unreal/demo.py deploy` | Fetches LFS files if needed, updates the plugin copy, provisions zenoh-c in it. |
| `ash:unreal-build` | `frameworks/ash/sim/unreal/demo.py build` | Deploys, then builds `AshSimEditor` Linux Development. |
| `ash:unreal-package` | `frameworks/ash/sim/unreal/demo.py package` | Builds, then cooks and packages Linux Development into `Saved/Package/`. |

Each command is safe to repeat. Run `demo.py --help` for `--output` and the
environment variables. `ASH_UBT_ARGS` adds UnrealBuildTool arguments.

```sh
./cli.sh moon run ash:unreal-package
frameworks/ash/sim/unreal/AshLinkUnrealDemo/Saved/Package/Linux/AshSim.sh /AshZenoh/Demo/L_AshZenohDemo
```

## Edit the plugin in its source folder

Change files in `../AshLinkUnrealPlugin`, then run a command above with the
editor closed. Changed and removed files follow into the copy. `ImGui` and
`AshZenohDiagnostics` are left alone.

The editor saves changes to `/AshZenoh` assets into the copy. The script stops
when a file in the copy was changed there, and lists it. Copy what you want to
keep into `../AshLinkUnrealPlugin`, then run
`demo.py deploy --force` to discard the rest.
