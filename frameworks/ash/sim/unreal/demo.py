#!/usr/bin/env python3
"""Set up, build, and package AshLinkUnrealDemo.

The demo uses a generated copy of ../AshLinkUnrealPlugin at Plugins/AshZenoh.
Git ignores the copy. Every command first brings it up to date, so edit the
plugin in AshLinkUnrealPlugin. Close the Unreal editor before running.

commands:
  deploy   hydrate Git LFS files, update the copy, and provision zenoh-c in it
  build    deploy, then build the AshSimEditor target (default)
  package  build, then cook and package Linux Development

environment:
  UE_ROOT       Unreal Engine 5.8 directory
                (default: /mnt/data/engines/Linux_Unreal_Engine_5.8.4)
  ASH_UBT_ARGS  extra UnrealBuildTool arguments for build and package
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shlex
import shutil
import subprocess
import sys
from pathlib import Path

UNREAL = Path(__file__).resolve().parent
PLUGIN = UNREAL / "AshLinkUnrealPlugin"
DEMO = UNREAL / "AshLinkUnrealDemo"
DEPLOYED = DEMO / "Plugins" / "AshZenoh"
DEFAULT_UE_ROOT = "/mnt/data/engines/Linux_Unreal_Engine_5.8.4"
DEMO_MAP = "/AshZenoh/Demo/L_AshZenohDemo"

ZENOHC = "Source/ThirdParty/ZenohC"
MANIFEST = ".ash-deploy.json"
STAMP = f"{ZENOHC}/.provision-stamp"
# Build and provisioning output. It is never copied, compared, or removed.
GENERATED_DIRS = {
    "Binaries",
    "Intermediate",
    "Saved",
    "DerivedDataCache",
    f"{ZENOHC}/include",
    f"{ZENOHC}/lib",
}
GENERATED_FILES = {
    MANIFEST,
    STAMP,
    f"{ZENOHC}/LICENSE.zenoh-c",
    f"{ZENOHC}/NOTICE.zenoh-c.md",
    f"{ZENOHC}/provisioned.txt",
}
LFS_SUFFIXES = {".uasset", ".umap", ".ubulk", ".uexp", ".fbx", ".blend", ".psd", ".exr"}
LFS_POINTER = b"version https://git-lfs.github.com/spec/"


class SetupError(Exception):
    pass


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def source_files(root: Path) -> dict[str, Path]:
    """Map relative POSIX paths to files, leaving out generated output."""
    found = {}
    for directory, subdirectories, names in os.walk(root):
        relative = Path(directory).relative_to(root)
        subdirectories[:] = [
            name
            for name in subdirectories
            if name != "__pycache__" and (relative / name).as_posix() not in GENERATED_DIRS
        ]
        for name in names:
            key = (relative / name).as_posix()
            if key not in GENERATED_FILES and name != MANIFEST.replace(".json", ".tmp"):
                found[key] = Path(directory) / name
    return found


def lfs_pointers(roots: list[Path]) -> list[Path]:
    pointers = []
    for root in roots:
        for path in source_files(root).values():
            if path.suffix in LFS_SUFFIXES:
                with path.open("rb") as stream:
                    if stream.read(len(LFS_POINTER)) == LFS_POINTER:
                        pointers.append(path)
    return pointers


def hydrate() -> None:
    """Replace Git LFS pointer files in the plugin and demo with their content."""
    roots = [PLUGIN, DEMO / "Content"]
    if not lfs_pointers(roots):
        return
    print("Fetching Git LFS files...", flush=True)
    top = Path(
        subprocess.check_output(
            ["git", "-C", str(UNREAL), "rev-parse", "--show-toplevel"], text=True
        ).strip()
    )
    include = f"{UNREAL.relative_to(top).as_posix()}/**"
    run(["git", "-C", str(top), "lfs", "pull", f"--include={include}", "--exclude="])
    if remaining := lfs_pointers(roots):
        raise SetupError(
            f"{len(remaining)} files are still Git LFS pointers, such as {remaining[0]}. "
            "Run 'git lfs install' and 'git lfs pull', then retry."
        )


def sync(source: Path, destination: Path, *, force: bool = False) -> tuple[int, int]:
    """Make destination match source. Return the copied and removed file counts."""
    if destination.is_symlink():
        raise SetupError(f"{destination} is a link. Remove it, then retry.")
    manifest = destination / MANIFEST
    present = source_files(destination)
    if present and not manifest.is_file() and not force:
        raise SetupError(
            f"{destination} was not made by this script. Move it away, or pass --force "
            "to replace its contents."
        )
    deployed = json.loads(manifest.read_text()) if manifest.is_file() else {}
    wanted = source_files(source)
    if not wanted:
        raise SetupError(f"no plugin files in {source}")
    wanted_hashes = {key: digest(path) for key, path in wanted.items()}
    present_hashes = {key: digest(path) for key, path in present.items()}

    # A file that matches neither the source nor the last deploy was changed in place.
    edited = sorted(
        key
        for key, value in present_hashes.items()
        if value != wanted_hashes.get(key) and value != deployed.get(key)
    )
    if edited and not force:
        listed = "\n  ".join(edited)
        raise SetupError(
            f"these files were changed in {destination}:\n  {listed}\n"
            f"Copy the changes you want into {source}, then pass --force."
        )

    removed = present.keys() - wanted.keys()
    for key in removed:
        present[key].unlink()
        parent = present[key].parent
        while parent != destination and not any(parent.iterdir()):
            parent.rmdir()
            parent = parent.parent

    copied = 0
    for key, path in wanted.items():
        if present_hashes.get(key) == wanted_hashes[key]:
            continue
        target = destination / key
        target.parent.mkdir(parents=True, exist_ok=True)
        # A new modification time makes UnrealBuildTool rebuild what changed.
        shutil.copyfile(path, target)
        shutil.copymode(path, target)
        copied += 1

    destination.mkdir(parents=True, exist_ok=True)
    record = json.dumps(wanted_hashes, indent=1, sort_keys=True) + "\n"
    if not manifest.is_file() or manifest.read_text() != record:
        pending = manifest.with_suffix(".tmp")
        pending.write_text(record)
        pending.replace(manifest)
    return copied, len(removed)


def engine() -> Path:
    root = Path(os.environ.get("UE_ROOT", DEFAULT_UE_ROOT)).expanduser().resolve()
    version_file = root / "Engine" / "Build" / "Build.version"
    if not version_file.is_file():
        raise SetupError(f"no Unreal Engine at {root}. Set UE_ROOT.")
    version = json.loads(version_file.read_text())
    if (version["MajorVersion"], version["MinorVersion"]) != (5, 8):
        raise SetupError(f"{root} is not Unreal Engine 5.8. Set UE_ROOT.")
    return root


def provision(plugin: Path, unreal: Path) -> None:
    """Build zenoh-c in the deployed plugin unless a matching build is there."""
    script = plugin / "Scripts" / "provision_zenoh_c.sh"
    library = plugin / ZENOHC / "lib" / "Linux" / "libzenohc.so"
    record = plugin / ZENOHC / "provisioned.txt"
    stamp = plugin / STAMP
    toolchains = unreal / "Engine/Extras/ThirdPartyNotUE/SDKs/HostLinux/Linux_x64"
    # The script holds the zenoh-c pin; the toolchain supplies the sysroot.
    expected = " ".join([digest(script), *sorted(p.name for p in toolchains.glob("*"))])
    if (
        stamp.is_file()
        and stamp.read_text().strip() == expected
        and library.is_file()
        and record.is_file()
        and digest(library) in record.read_text()
        and (plugin / ZENOHC / "include" / "zenoh.h").is_file()
    ):
        print("zenoh-c is up to date", flush=True)
        return
    stamp.unlink(missing_ok=True)
    print("Provisioning zenoh-c...", flush=True)
    run([str(script)], env={**os.environ, "UE_ROOT": str(unreal)})
    stamp.write_text(expected + "\n")


def run(command: list[str], **options) -> None:
    if (code := subprocess.run(command, **options).returncode) != 0:
        raise SetupError(f"{Path(command[0]).name} failed with exit code {code}")


def build(unreal: Path, ubt_args: list[str]) -> None:
    run(
        [
            str(unreal / "Engine/Build/BatchFiles/Linux/Build.sh"),
            "AshSimEditor",
            "Linux",
            "Development",
            f"-project={DEMO / 'AshSim.uproject'}",
            "-NoHotReloadFromIDE",
            *ubt_args,
        ]
    )


def package(unreal: Path, ubt_args: list[str], output: Path) -> None:
    command = [
        str(unreal / "Engine/Build/BatchFiles/RunUAT.sh"),
        "BuildCookRun",
        f"-project={DEMO / 'AshSim.uproject'}",
        "-platform=Linux",
        "-clientconfig=Development",
        "-build",
        "-cook",
        "-stage",
        "-pak",
        "-archive",
        f"-archivedirectory={output}",
        f"-map={DEMO_MAP}",
        "-nocompileeditor",
        "-unattended",
        "-utf8output",
        "-nop4",
    ]
    if ubt_args:
        command.append(f"-ubtargs={shlex.join(ubt_args)}")
    run(command)
    print(f"Packaged game: {output / 'Linux' / 'AshSim.sh'}")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument(
        "command", nargs="?", default="build", choices=["deploy", "build", "package"]
    )
    parser.add_argument(
        "--force",
        action="store_true",
        help="discard changes made inside the deployed plugin copy",
    )
    parser.add_argument(
        "--output",
        type=Path,
        default=DEMO / "Saved" / "Package",
        help="package directory (default: AshLinkUnrealDemo/Saved/Package)",
    )
    args = parser.parse_args(argv)
    try:
        unreal = engine()
        hydrate()
        copied, removed = sync(PLUGIN, DEPLOYED, force=args.force)
        print(f"AshZenoh copy: {copied} copied, {removed} removed", flush=True)
        provision(DEPLOYED, unreal)
        if args.command != "deploy":
            ubt_args = shlex.split(os.environ.get("ASH_UBT_ARGS", ""))
            build(unreal, ubt_args)
            if args.command == "package":
                package(unreal, ubt_args, args.output.resolve())
    except (OSError, SetupError, subprocess.CalledProcessError) as error:
        print(f"demo.py: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
