"""The Gen 1 local NED waypoint task."""

from __future__ import annotations

import asyncio
import logging
from collections.abc import Iterable
from dataclasses import dataclass
from enum import Enum, auto
from math import dist, isfinite

from mavsdk.offboard import OffboardError, PositionNedYaw

from .tasks import QuadContext

log = logging.getLogger(__name__)


@dataclass(frozen=True)
class Waypoint:
    north_m: float
    east_m: float
    down_m: float
    yaw_deg: float = 0.0
    hold_s: float = 1.0

    def __post_init__(self) -> None:
        if not all(
            map(
                isfinite,
                (self.north_m, self.east_m, self.down_m, self.yaw_deg, self.hold_s),
            )
        ):
            raise ValueError("waypoint values must be finite")
        if self.hold_s < 0:
            raise ValueError("waypoint hold time must be non-negative")


class WaypointState(Enum):
    HOLD = auto()
    COMMAND_GOTO = auto()
    GOTO = auto()
    REACHED = auto()


class WaypointSystem:
    def __init__(self, *, arrival_timeout: float = 30.0) -> None:
        if not isfinite(arrival_timeout) or arrival_timeout <= 0:
            raise ValueError("arrival timeout must be positive and finite")
        self.arrival_timeout = arrival_timeout
        self.state = WaypointState.HOLD
        self._paths: asyncio.Queue[tuple[Waypoint, ...]] = asyncio.Queue(maxsize=1)
        self._idle = asyncio.Event()
        self._idle.set()

    async def run_path(self, path: Iterable[Waypoint]) -> None:
        if not self._idle.is_set():
            raise RuntimeError("a waypoint path is already active")
        waypoints = tuple(path)
        if waypoints:
            self._idle.clear()
            self._paths.put_nowait(waypoints)

    async def wait_until_disabled(self) -> None:
        await self._idle.wait()

    async def run(self, context: QuadContext) -> None:
        while True:
            path = await self._paths.get()
            try:
                await self._follow_path(context, path)
            finally:
                self.state = WaypointState.HOLD
                self._idle.set()

    async def _follow_path(
        self, context: QuadContext, path: tuple[Waypoint, ...]
    ) -> None:
        offboard = context.mav_system.offboard
        started = False
        try:
            for waypoint in path:
                self.state = WaypointState.COMMAND_GOTO
                target = (waypoint.north_m, waypoint.east_m, waypoint.down_m)
                await offboard.set_position_ned(
                    PositionNedYaw(*target, waypoint.yaw_deg)
                )
                if not started:
                    await offboard.start()
                    started = True

                self.state = WaypointState.GOTO
                async with asyncio.timeout(self.arrival_timeout):
                    await self._wait_for_position(context, target)
                self.state = WaypointState.REACHED
                await asyncio.sleep(waypoint.hold_s)
        finally:
            if started:
                try:
                    await offboard.stop()
                except OffboardError as exc:
                    log.warning("Could not stop offboard mode: %s", exc)

    @staticmethod
    async def _wait_for_position(
        context: QuadContext, target: tuple[float, float, float]
    ) -> None:
        while True:
            sample = context.telemetry.position_ned
            if sample is not None:
                position = sample.position
                current = (position.north_m, position.east_m, position.down_m)
                if dist(current, target) < 0.25:
                    return
            await asyncio.sleep(0.1)
