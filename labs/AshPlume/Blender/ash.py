"""Run inside Blender in background mode. All output paths are relative to this file."""
import ctypes as ct
import math
import os
from pathlib import Path
import struct
import subprocess
import sys
import time
import zlib

import bpy
from mathutils import Vector
import numpy as np
import openvdb as vdb

ROOT = Path(__file__).resolve().parent
os.chdir(ROOT)


def compile_field():
    lib = ROOT / 'plume.dylib'
    subprocess.run(['clang++', '-std=c++17', '-O3', '-ffast-math', '-fblocks', '-dynamiclib',
                    'plume.cpp', '-o', str(lib)], check=True, env={**os.environ, 'TMPDIR': str(ROOT)})
    engine = ct.CDLL(str(lib))
    engine.plume.argtypes = [ct.c_void_p, ct.c_int, ct.c_float]
    engine.plume.restype = None
    engine.expose_card.argtypes = [ct.c_void_p, ct.c_void_p, ct.c_void_p, ct.c_int]
    engine.expose_card.restype = None
    return engine


def fog_grid(data):
    n = len(data)
    grid = vdb.FloatGrid()
    grid.name = 'density'
    grid.gridClass = vdb.GridClass.FOG_VOLUME
    transform = vdb.createLinearTransform(voxelSize=1/n)
    transform.postTranslate((.5/n-.5, .5/n-.375, .5/n))
    grid.transform = transform
    grid.copyFromArray(data, tolerance=.0001)
    return grid


def bake(engine, n, phase, path=None):
    data = np.empty((n, n*3//4, n), dtype=np.float32)
    engine.plume(data.ctypes.data, n, phase)
    volume = fog_grid(data)
    volume.copyToArray(data)
    if path:
        # A compact, filtered sequence for interactive scrubbing and relighting.
        proxy = sum(data[i::2, j::2, k::2] for i in range(2) for j in range(2) for k in range(2))
        proxy *= .125
        grid = fog_grid(proxy)
        grid.saveFloatAsHalf = True
        vdb.write(str(path), grids=[grid])
    sun_depth = np.zeros_like(data)
    rgba = np.zeros((n, n, 4), dtype=np.float32)
    engine.expose_card(data.ctypes.data, sun_depth.ctypes.data, rgba.ctypes.data, n)
    return rgba


def chunk(tag, payload):
    crc = zlib.crc32(payload, zlib.crc32(tag))
    return struct.pack('>I', len(payload)) + tag + payload + struct.pack('>I', crc)


def png(path, pixels, frames=1):
    # APNG preview uses independent RGB frames. Atlas stays a standard RGBA PNG.
    h, w, channels = pixels.shape[:3] if frames == 1 else pixels.shape[1:]
    header = struct.pack('>2I5B', w, h, 8, 6 if channels == 4 else 2, 0, 0, 0)
    rows = np.empty((h, w*channels+1), dtype=np.uint8)
    rows[:, 0] = 1  # PNG Sub filter
    with path.open('wb') as out:
        out.write(b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', header) + chunk(b'sRGB', b'\0'))
        if frames > 1:
            out.write(chunk(b'acTL', struct.pack('>II', frames, 0)))
        for i in range(frames):
            if frames > 1:
                control = struct.pack('>5I2H2B', i*2 if i == 0 else i*2-1, w, h, 0, 0, 1, FPS, 0, 0)
                out.write(chunk(b'fcTL', control))
            frame = pixels if frames == 1 else pixels[i]
            filtered = rows[:, 1:].reshape(h, w, channels)
            filtered[:, 0] = frame[:, 0]
            np.subtract(frame[:, 1:], frame[:, :-1], out=filtered[:, 1:])
            data = zlib.compress(rows, 4)
            out.write(chunk(b'fdAT', struct.pack('>I', i*2) + data) if i else chunk(b'IDAT', data))
        out.write(chunk(b'IEND', b''))


def srgb(linear):
    rgb = np.where(linear <= .0031308, 12.92*linear, 1.055*linear**(1/2.4)-.055)
    return np.rint(255*np.clip(rgb, 0, 1)).astype(np.uint8)


def preview(card, opacity=1):
    y = np.linspace(0, 1, len(card), dtype=np.float32)[:, None, None]
    sky = (1-y)*np.array([.076,.198,.365]) + y*np.array([.78,.676,.55])
    return srgb(card[:,:,:3]*opacity + (1-card[:,:,3:]*opacity)*sky)


def straight_rgba(card):
    alpha = card[:, :, 3:]
    rgb = srgb(card[:, :, :3] / np.maximum(alpha, 1e-8))
    # Extend color under transparent pixels for bilinear sampling, not opacity.
    known = alpha[:, :, 0] > 0
    for _ in range(8):
        grown = known.copy()
        for axis in (0, 1):
            for step in (-1, 1):
                fill = np.roll(known, step, axis) & ~grown
                rgb[fill] = np.roll(rgb, step, axis)[fill]
                grown |= fill
        known = grown
    return np.concatenate((rgb, np.rint(255*alpha).astype(np.uint8)), axis=2)


def sun(name, direction, color, energy, angle):
    light = bpy.data.lights.new(name, 'SUN')
    light.energy = energy
    light.color = color
    light.angle = math.radians(angle)
    obj = bpy.data.objects.new(name, light)
    bpy.context.collection.objects.link(obj)
    obj.location = direction
    obj.rotation_euler = Vector(direction).to_track_quat('Z', 'Y').to_euler()


def scene_for(path, size, samples):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = 'CYCLES'
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.cycles.volume_bounces = 1
    scene.frame_start = 1
    scene.frame_end = COUNT
    scene.render.fps = FPS
    scene.cycles.volume_step_rate = .8
    scene.cycles.volume_biased = True
    scene.render.film_transparent = True
    scene.render.resolution_x = scene.render.resolution_y = size
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = 'PNG'
    scene.render.image_settings.color_mode = 'RGBA'
    scene.render.image_settings.color_depth = '8'
    scene.view_settings.view_transform = 'AgX'
    scene.view_settings.look = 'AgX - Medium High Contrast'
    scene.render.use_compositing = False
    camera = bpy.data.cameras.new('Orthographic card')
    camera.type = 'ORTHO'
    camera.ortho_scale = 1
    obj = bpy.data.objects.new('Niagara view', camera)
    scene.collection.objects.link(obj)
    obj.location = (0, -2, .5)
    obj.rotation_euler = (math.pi/2, 0, 0)
    scene.camera = obj
    sun('Canyon light', (-1, -.32, .84), (1, .704, .424), 11, 4)
    sun('Sky', (.55, -.85, 1), (.59, .73, 1), 2.3, 40)
    volume = bpy.data.volumes.new('ASH • rolling convection')
    volume.filepath = '//' + path.as_posix()
    volume.is_sequence = True
    volume.frame_start = 1
    volume.frame_duration = COUNT
    volume.sequence_mode = 'CLIP'
    volume.display.density = 1.5
    smoke = bpy.data.objects.new('Wind shear', volume)
    scene.collection.objects.link(smoke)
    mat = bpy.data.materials.new('Dry brush • ochre ash')
    mat.use_nodes = True
    nodes = mat.node_tree.nodes
    nodes.clear()
    output = nodes.new('ShaderNodeOutputMaterial')
    output.location = (340, 0)
    shader = nodes.new('ShaderNodeVolumePrincipled')
    shader.inputs['Color'].default_value = (.74, .665, .57, 1)
    shader.inputs['Anisotropy'].default_value = .12
    mat.node_tree.links.new(shader.outputs[0], output.inputs['Volume'])
    volume.materials.append(mat)
    scene.frame_set(HERO+1)
    for area in bpy.context.screen.areas:
        if area.type == 'VIEW_3D':
            area.spaces.active.region_3d.view_perspective = 'CAMERA'
            area.spaces.active.overlay.show_overlays = False
    return scene


SIDE, SIZE, FPS = 8, 512, 16
COUNT = SIDE**2
HERO = COUNT//2
CACHE = Path('Volumes')


def build(engine):
    start = time.monotonic()
    CACHE.mkdir(exist_ok=True)
    atlas = np.empty((SIDE*SIZE, SIDE*SIZE, 4), dtype=np.uint8)
    motion = np.empty((COUNT, SIZE, SIZE, 3), dtype=np.uint8)
    for i in range(COUNT):
        phase = i/(COUNT-1)
        card = bake(engine, SIZE, phase, CACHE / f'Ash_{i+1:04}.vdb')
        row, col = divmod(i, SIDE)
        tile = straight_rgba(card)
        atlas[row*SIZE:(row+1)*SIZE, col*SIZE:(col+1)*SIZE] = tile
        fade = min(1, phase/.12, (1-phase)/.22)
        motion[i] = preview(card, fade*fade*(3-2*fade))
        if i == HERO:
            png(ROOT / 'ASH_Preview.png', motion[i])
            png(ROOT / 'ASH_Hero_RGBA.png', tile)
        print(f'Baked {i+1}/{COUNT} in {time.monotonic()-start:.1f}s', flush=True)
    png(ROOT / 'ASH_Smoke_8x8.png', atlas)
    png(ROOT / 'ASH_Motion.apng', motion, COUNT)
    scene = scene_for(CACHE / 'Ash_0001.vdb', SIZE, 64)
    scene.render.filepath = '//Cycles/'
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=str(ROOT / 'ASH.blend'), relative_remap=False)
    print(f'Finished in {time.monotonic()-start:.1f}s', flush=True)


engine = compile_field()
if '--' in sys.argv and 'draft' in sys.argv[sys.argv.index('--')+1:]:
    frames = [preview(bake(engine, 384, t)) for t in (0, .5, 1)]
    png(ROOT / 'Draft.png', np.concatenate(frames, axis=1))
else:
    build(engine)
