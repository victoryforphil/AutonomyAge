"""Apply a manual version bump on top of a Release-plz release plan."""

import argparse
from datetime import date
import json
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory
import tomllib


def cargo_packages():
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--no-deps", "--format-version", "1"]
    ))
    members = set(metadata["workspace_members"])
    return {
        package["name"]: package
        for package in metadata["packages"]
        if package["id"] in members and package["publish"] == ["crates-io"]
    }


def version_tuple(version):
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
        raise SystemExit(f"Manual bumps require a stable version, got {version}")
    return tuple(map(int, version.split(".")))


def next_version(version, bump):
    major, minor, patch = version_tuple(version)
    if bump == "major":
        return major + 1, 0, 0
    if bump == "minor":
        return major, minor + 1, 0
    return major, minor, patch + 1


def read_text(path):
    return path.read_text(encoding="utf-8") if path.exists() else ""


def add_changelog_entry(path, version, bumped_dependencies):
    """Record a version-only release without changing published notes."""
    text = read_text(path) or "# Changelog\n\n## [Unreleased]\n"
    heading = re.search(r"^## (?!\[Unreleased\])", text, re.MULTILINE)
    position = heading.start() if heading else len(text)
    note = (
        "Update requirements for related workspace crates."
        if bumped_dependencies else "Prepare a manual version bump."
    )
    entry = f"## [{version}] - {date.today()}\n\n### Changed\n\n- {note}\n\n"
    path.write_text(text[:position].rstrip() + "\n\n" + entry + text[position:], encoding="utf-8")


def rename_changelog_entry(path, previous, version):
    text = read_text(path)
    title = re.search(rf"^## \[{re.escape(previous)}\].*$", text, re.MULTILINE)
    if title is None:
        raise SystemExit(f"{path}: expected a proposed changelog entry for {previous}")
    updated = title[0].replace(previous, version)
    path.write_text(text[:title.start()] + updated + text[title.end():], encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bump", choices=["major", "minor"])
    parser.add_argument("--crates", default="", help="comma-separated public crate names")
    args = parser.parse_args()
    packages = cargo_packages()
    if not packages:
        raise SystemExit("There are no crates opted into crates.io publishing")

    requested = {name.strip() for name in args.crates.split(",") if name.strip()}
    if unknown := requested - packages.keys():
        raise SystemExit(f"These crates are not opted in: {', '.join(sorted(unknown))}")

    config = tomllib.loads(Path("release-plz.toml").read_text(encoding="utf-8"))
    defaults = config["workspace"]
    overrides = {entry["name"]: entry for entry in config.get("package", [])}
    settings = {name: defaults | overrides.get(name, {}) for name in packages}
    directories = {Path(package["manifest_path"]).parent: name for name, package in packages.items()}
    changelogs = {
        name: Path(settings[name].get("changelog_path", directory / "CHANGELOG.md"))
        for directory, name in directories.items()
    }
    previous_changelogs = {name: read_text(path) for name, path in changelogs.items()}
    groups = {
        name: {other for other in packages if settings[other].get("version_group") == group}
        if (group := settings[name].get("version_group")) else {name}
        for name in packages
    }

    subprocess.run(["release-plz", "update", "--registry", "crates-io"], check=True)
    planned = cargo_packages()
    pending = {
        name for name in packages
        if packages[name]["version"] != planned[name]["version"]
        or previous_changelogs[name] != read_text(changelogs[name])
    }
    selected = set().union(*(groups[name] for name in (requested or pending or packages.keys())))
    affected = selected | pending
    while True:
        dependents = {
            name for name, package in packages.items()
            if any(
                dependency["kind"] != "dev"
                and (path := dependency.get("path"))
                and directories.get(Path(path)) in affected
                for dependency in package["dependencies"]
            )
        }
        expanded = affected.union(*(groups[name] for name in dependents))
        if expanded == affected:
            break
        affected = expanded

    versions = {}
    for name in affected:
        current = planned[name]["version"]
        if name in selected or name not in pending:
            bump = args.bump if name in selected else "patch"
            versions[name] = max(version_tuple(current), next_version(packages[name]["version"], bump))
        else:
            versions[name] = version_tuple(current)

    changes = []
    for name in sorted(versions):
        version = ".".join(map(str, max(versions[member] for member in groups[name] & affected)))
        current = planned[name]["version"]
        if version == current:
            continue
        if settings[name].get("changelog_update", True):
            if name in pending:
                rename_changelog_entry(changelogs[name], current, version)
            else:
                add_changelog_entry(changelogs[name], version, name not in selected)
        changes.append(f"{name}@{version}")

    if changes:
        # The changelog edits above preserve existing releases even when the
        # requested crate had no pending changes.
        with TemporaryDirectory() as directory:
            config_path = Path(directory) / "release-plz.toml"
            config_path.write_text("[workspace]\nchangelog_update = false\n", encoding="utf-8")
            subprocess.run(
                ["release-plz", "set-version", "--config", config_path, *changes],
                check=True,
            )
        locks = subprocess.check_output(["git", "ls-files", "-z", "*Cargo.lock"])
        names = {change.split("@")[0] for change in changes}
        for entry in locks.decode().split("\0"):
            lock = Path(entry)
            if lock == Path("Cargo.lock") or not lock.is_file():
                continue
            contents = tomllib.loads(lock.read_text(encoding="utf-8"))
            if names.intersection(package["name"] for package in contents["package"]):
                subprocess.run(
                    ["cargo", "update", "--workspace", "--manifest-path", lock.with_name("Cargo.toml")],
                    check=True,
                )


if __name__ == "__main__":
    main()
