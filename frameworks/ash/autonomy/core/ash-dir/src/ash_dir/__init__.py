"""Find an application directory and its runtime subdirectories."""

from __future__ import annotations

import os
from dataclasses import dataclass
from pathlib import Path


@dataclass(frozen=True)
class DirLocator:
    app_dir: Path

    @classmethod
    def locate(
        cls,
        name: str = ".ash",
        *,
        start: Path | None = None,
        env_var: str = "ASH_DIR_BASE",
    ) -> DirLocator:
        """Use an explicit base, the nearest existing ancestor, or home."""
        if (
            not name.startswith(".")
            or name in {".", ".."}
            or any(invalid in name for invalid in ("/", "\\", "\0"))
        ):
            raise ValueError("name must be a single dot-prefixed directory component")

        cwd = (start if start is not None else Path.cwd()).resolve()
        base = os.environ.get(env_var, "").strip()
        if base:
            return cls((cwd / Path(base).expanduser() / name).resolve())

        for parent in (cwd, *cwd.parents):
            candidate = parent / name
            if candidate.is_dir():
                return cls(candidate)
        return cls(Path.home() / name)

    def logs_dir(self) -> Path:
        path = self.app_dir / "logs"
        path.mkdir(parents=True, exist_ok=True)
        return path

    def data_dir(self) -> Path:
        path = self.app_dir / "data"
        path.mkdir(parents=True, exist_ok=True)
        return path
