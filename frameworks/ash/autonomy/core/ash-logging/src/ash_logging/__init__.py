"""Configure styled console logs and optional plain-text file output."""

from __future__ import annotations

import logging
import os
import sys
import time
from pathlib import Path
from typing import TextIO

_FORMAT = "%(asctime)s.%(msecs)03dZ  %(levelname)-8s  %(name)s  %(message)s"
_COLORS = {
    logging.DEBUG: "\033[36m",
    logging.INFO: "\033[32m",
    logging.WARNING: "\033[33m",
    logging.ERROR: "\033[31m",
    logging.CRITICAL: "\033[1;31m",
}


class _Formatter(logging.Formatter):
    converter = time.gmtime

    def __init__(self, *, color: bool = False) -> None:
        super().__init__(_FORMAT, datefmt="%Y-%m-%dT%H:%M:%S")
        self.color = color

    def format(self, record: logging.LogRecord) -> str:
        text = super().format(record)
        color = _COLORS.get(record.levelno) if self.color else None
        return f"{color}{text}\033[0m" if color else text


def configure_logging(
    name: str,
    *,
    level: int | str | None = None,
    log_file: str | Path | None = None,
    console: bool = True,
    stream: TextIO | None = None,
) -> logging.Logger:
    """Configure a named logger and replace its previous Ash handlers."""
    if not name or name == "root":
        raise ValueError("configure_logging requires a named application logger")
    selected = os.environ.get("ASH_LOG_LEVEL", "INFO") if level is None else level
    if isinstance(selected, str):
        try:
            selected = logging.getLevelNamesMapping()[selected.strip().upper()]
        except KeyError as exc:
            raise ValueError(f"unknown log level {selected!r}") from exc

    logger = logging.getLogger(name)
    handlers: list[logging.Handler] = []
    if log_file is not None:
        path = Path(log_file).expanduser()
        path.parent.mkdir(parents=True, exist_ok=True)
        file_handler = logging.FileHandler(path, encoding="utf-8")
        file_handler.setFormatter(_Formatter())
        handlers.append(file_handler)
    if console:
        output = sys.stderr if stream is None else stream
        console_handler = logging.StreamHandler(output)
        console_handler.setFormatter(
            _Formatter(color=output.isatty() and "NO_COLOR" not in os.environ)
        )
        handlers.append(console_handler)
    if not handlers:
        handlers.append(logging.NullHandler())

    for handler in tuple(logger.handlers):
        if handler.get_name() == "ash-logging":
            logger.removeHandler(handler)
            handler.close()
    for handler in handlers:
        handler.set_name("ash-logging")
        logger.addHandler(handler)
    logger.setLevel(selected)
    logger.propagate = False
    return logger
