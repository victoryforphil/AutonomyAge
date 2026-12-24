# AshPlume

Standalone UE 5.8 shader study for ASH. Run `./plume.sh` on the Linux workstation. Set `UE_ENGINE` to the directory containing Binaries and Build on other Linux installs. The launcher builds the editor target and runs the project in game mode. In Unreal Editor, press Play in the empty Entry map.

## Controls

| Keys | Action |
| --- | --- |
| 1–4 | Ignition, brush, wind-driven fire, rising column |
| ↑ ↓ / ← → | Growth / signed crosswind |
| A D / W S | Orbit / camera elevation |
| Z X | Move closer / farther |
| G / Space | Automatic growth / freeze time |
| Q / H | Cycle integration samples / toggle help |

## Reproduce the captures

From the project directory, run `./plume.sh capture -Growth=1 -Wind=.09 -Range=1.35 -PlumeSteps=192` for the tower. The output is Saved/Screenshots/LinuxEditor/Plume.png. Growth is normalized from 0.01 to 1, wind from -1 to 1. Additional flags are -OrbitYaw and -Elevation in radians. Run the normal launcher with -PlumeTime=14 to freeze at a specific second.

For the 10-second camera move, run the following. These commands replace numbered Ash frames in the project's screenshot folder. Video timing is synthetic, independent of runtime frame rate.

```sh
./plume.sh capture -Reel -PlumeSteps=144
ffmpeg -framerate 24 -i Saved/Screenshots/LinuxEditor/Ash%04d.png -frames:v 240 -c:v libx264 -crf 16 -pix_fmt yuv420p -movflags +faststart Growth.mp4
```

## Scope

Source/AshPlume/Plume.cpp submits a global pixel shader to Unreal's render graph and draws its floating-point render target through the HUD. Shaders/Plume.usf synthesizes the terrain, sky, irregular burning edge, and a bounded 3D density field. The ray march clips to terrain and estimates sun attenuation with three additional samples inside the smoke. Q varies the primary march count. GPU profiling event name is AshPlume.

This is an isolated look-development scene. It uses normalized units, procedural terrain and its own camera. It does not composite against UE scene depth or feed a drone SceneCapture. Changing wind reshapes the whole plume immediately. Growth scales the source and plume together, without historical advection, fuel modeling or physical calibration. Fine flames can shimmer at low sample counts. No Blender assets are needed to reproduce the Unreal renders.
