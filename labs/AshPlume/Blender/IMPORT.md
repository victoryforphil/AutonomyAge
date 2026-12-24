# ASH | Sunlit brush smoke

Import `ASH_Smoke_8x8.png` as a 2D texture. The 4096 × 4096 sheet holds 64 square frames. Each frame is 512 × 512 pixels. Read left to right from the top row, then down. Frame indices run from 0 to 63.

`ASH_Preview.png` shows frame 32 over a sky gradient. `ASH_Hero_RGBA.png` is the same frame without the sky. `ASH_Motion.apng` shows a four-second playback with an opacity fade. The sheet contains neither the sky nor the playback fade.

## UE5 Niagara setup

1. Enable sRGB for the texture. Retain alpha. Use BC7 where supported, or Default with alpha. Set both address modes to Clamp. For the first inspection, use NoMipmaps and a maximum texture size of 4096.
2. Create a Surface material. Set Blend Mode to Translucent and Shading Model to Unlit. Enable Used with Niagara Sprites if the editor does not set it automatically.
3. Add a Particle SubUV node. Assign the sheet and enable blending. Multiply its RGB by Particle Color RGB. Connect the result to Emissive Color. Multiply its alpha by Particle Color alpha and connect that result to Opacity.
4. Do not multiply RGB by alpha. The sheet uses straight alpha: color and opacity are separate. Sunlight from the upper left and cool sky fill are already in the RGB channels.
5. Assign the material to a Niagara Sprite Renderer. Set Sub Image Size to X = 8 and Y = 8. Enable Sub UV Blending. Use a square, camera-facing sprite with a centered pivot. Start with white particle color and zero rotation.
6. Set particle lifetime to 4 seconds. In Particle Update, set `Particles.SubImageIndex` to `clamp(Particles.NormalizedAge * 63, 0, 63)`. Keep the renderer binding on `Particles.SubImageIndex`. Do not also animate the UVs in the material.
7. Use an opacity curve at normalized ages `0 / 0.12 / 0.78 / 1` with values `0 / 1 / 1 / 0`. Use smooth interpolation. The source is a single rising plume, not a seamless loop. For continuous smoke, spawn overlapping particles at different times instead of wrapping frame 63 to frame 0.

The base starts about one third of the way across the card. The crown drifts right. Avoid random rotation because it also rotates the sunlight. For distant smoke, test mipmaps on the target platform. Clamp protects the sheet edges, not the internal tile boundaries. Inspect the smallest visible sizes for bleed.

## Blender source

Keep `ASH.blend` beside `Volumes/`. Frames 1–64 use the relative sequence `//Volumes/Ash_0001.vdb` through `Ash_0064.vdb`. Each file contains a `density` fog grid. The scene opens at frame 33. The orthographic camera looks along +Y. Z is up and the wind moves toward +X.

The scene uses a filtered 256 × 192 × 256 copy of the density field for scrubbing and relighting in Cycles. The sheet uses the original 512 × 384 × 512 field. Its separate volume integration pass computes sun and sky extinction without random sampling. A Cycles render will not match the sheet pixel for pixel.

## Rebuild on this Mac

Use Blender 5.3 with its bundled `openvdb` and NumPy modules, plus Apple Clang from the Xcode command line tools. Run the commands from the asset folder. The full build replaces the generated files, including `ASH.blend`. Save any manual scene edits under a different name first.

```sh
cd ~/Projects/AshBlenderSmoke
export TMPDIR="$PWD/" BLENDER_USER_CONFIG="$PWD/.config" CLANG_MODULE_CACHE_PATH="$PWD/.modules"
BLENDER=/Applications/Blender.app/Contents/MacOS/Blender
"$BLENDER" -b --factory-startup --python-exit-code 1 -P ash.py -- draft
"$BLENDER" -b --factory-startup --python-exit-code 1 -P ash.py
```

The first command that runs Blender writes `Draft.png` with the start, middle, and end poses. The second writes the full set. `ash.py` compiles `plume.cpp` locally and runs the bake inside headless Blender. No downloads or simulation cache from a previous run are required.
