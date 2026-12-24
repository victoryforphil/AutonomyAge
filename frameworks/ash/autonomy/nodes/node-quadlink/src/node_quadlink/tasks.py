"""Background telemetry tasks for the Gen 1 Quad application."""

from __future__ import annotations

import logging
from collections.abc import AsyncGenerator, Callable
from contextlib import aclosing
from dataclasses import dataclass
from typing import TypeVar

from mavsdk import System
from mavsdk.telemetry import (
    Battery,
    GpsInfo,
    Health,
    Position,
    PositionVelocityNed,
    StatusText,
)

log = logging.getLogger(__name__)

T = TypeVar("T")


@dataclass
class Telemetry:
    health: Health | None = None
    position: Position | None = None
    position_ned: PositionVelocityNed | None = None
    battery: Battery | None = None
    gps_info: GpsInfo | None = None
    in_air: bool | None = None
    status_text: StatusText | None = None


@dataclass
class QuadContext:
    mav_system: System
    telemetry: Telemetry


async def collect(
    stream: AsyncGenerator[T, None], consume: Callable[[T], None]
) -> None:
    async with aclosing(stream):
        async for value in stream:
            consume(value)


def record_status(state: Telemetry, message: StatusText) -> None:
    state.status_text = message
    log.info("ArduPilot %s: %s", message.type.name, message.text)


class LoggingTask:
    async def run(self, context: QuadContext) -> None:
        """Reserved for a future telemetry recorder."""
