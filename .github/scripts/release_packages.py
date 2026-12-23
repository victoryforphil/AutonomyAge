"""List workspace or release crates, optionally limited to a PR diff."""

import argparse
import json
import os
from pathlib import Path
import subprocess


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--changed-since", metavar="BASE")
    parser.add_argument("--release-pr", action="store_true", help="ignore the generated lockfile change")
    parser.add_argument("--workspace", action="store_true", help="include private crates")
    args = parser.parse_args()
    metadata = json.loads(
        subprocess.check_output(["cargo", "metadata", "--no-deps", "--locked", "--format-version", "1"])
    )
    root = Path(metadata["workspace_root"])
    members = set(metadata["workspace_members"])
    packages_by_dir = {}
    opted_in = set()

    for package in metadata["packages"]:
        if package["id"] not in members:
            continue

        name = package["name"]
        packages_by_dir[Path(package["manifest_path"]).parent.relative_to(root)] = name
        if package["publish"] == ["crates-io"]:
            opted_in.add(name)
        elif package["publish"] != []:
            raise SystemExit(f'{name}: set publish = false or publish = ["crates-io"]')

    selected = set(packages_by_dir.values()) if args.workspace else opted_in
    if args.changed_since:
        changed = subprocess.check_output(
            ["git", "diff", "--name-only", "--no-renames", "-z", args.changed_since, "HEAD", "--"],
            cwd=root,
        )
        shared_inputs = {Path("Cargo.toml"), Path("release-plz.toml")}
        if not args.release_pr:
            shared_inputs.add(Path("Cargo.lock"))
        affected = set()

        for filename in os.fsdecode(changed).split("\0"):
            if not filename:
                continue
            path = Path(filename)
            if path in shared_inputs or Path(".cargo") in path.parents:
                affected.update(selected)
                break
            for directory in path.parents:
                if directory in packages_by_dir:
                    affected.add(packages_by_dir[directory])
                    break

        selected &= affected

    print(json.dumps(sorted(selected), separators=(",", ":")))


if __name__ == "__main__":
    main()
