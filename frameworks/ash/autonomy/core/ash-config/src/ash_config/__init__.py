"""Layer defaults, YAML, environment variables, and CLI overrides."""

from __future__ import annotations

import os
from collections.abc import Mapping
from pathlib import Path
from typing import Any

import yaml


class ConfigError(ValueError):
    """A configuration source could not be read or parsed."""


def _overlay(base: Mapping[str, Any], updates: Mapping[str, Any]) -> dict[str, Any]:
    result = dict(base)
    for key, value in updates.items():
        current = result.get(key)
        if isinstance(current, Mapping) and isinstance(value, Mapping):
            result[key] = _overlay(current, value)
        else:
            result[key] = value
    return result


def load_config(
    path: str | Path | None = None,
    *,
    defaults: Mapping[str, Any] | None = None,
    env_prefix: str = "ASH_",
    overrides: Mapping[str, Any] | None = None,
    environ: Mapping[str, str] | None = None,
) -> dict[str, Any]:
    """Apply CLI > environment > YAML > defaults. Environment keys are top-level."""
    config = dict(defaults or {})
    cli_values = overrides or {}
    if path is not None:
        try:
            with Path(path).expanduser().open(encoding="utf-8") as source:
                document = yaml.safe_load(source)
        except (OSError, UnicodeError, yaml.YAMLError) as exc:
            raise ConfigError(f"{path}: {exc}") from exc
        if document is not None:
            if not isinstance(document, dict) or not all(
                isinstance(key, str) for key in document
            ):
                raise ConfigError(f"{path}: expected a YAML mapping with string keys")
            config = _overlay(config, document)

    environment = os.environ if environ is None else environ
    env_values = {}
    for key, default in config.items():
        variable = f"{env_prefix}{key.upper()}"
        if variable not in environment or key in cli_values:
            continue
        raw = environment[variable]
        try:
            env_values[key] = raw if isinstance(default, str) else yaml.safe_load(raw)
        except yaml.YAMLError as exc:
            raise ConfigError(f"{variable}: {exc}") from exc
    return _overlay(_overlay(config, env_values), cli_values)
