"""Connect to MAVLink and supervise the Gen 1 Python tasks."""

from __future__ import annotations

import asyncio
import json
import logging
from collections.abc import Iterable
from contextlib import aclosing
from dataclasses import dataclass
from math import isfinite
from typing import Protocol

from mavsdk import System
from mavsdk.mavlink_direct import MavlinkDirectError, MavlinkMessage
from mavsdk.telemetry import Health, TelemetryError

from .tasks import LoggingTask, QuadContext, Telemetry, collect, record_status
from .waypoints import WaypointSystem

log = logging.getLogger(__name__)
MAV_DATA_STREAM_ALL = 0
MAV_COMP_ID_AUTOPILOT1 = 1


class Mission(Protocol):
    async def run(self, context: QuadContext, waypoints: WaypointSystem) -> None: ...


class QuadTask(Protocol):
    async def run(self, context: QuadContext) -> None: ...


@dataclass(frozen=True)
class QuadOptions:
    connection_string: str = "tcpout://127.0.0.1:15760"
    telemetry_rate_hz: float = 20.0
    connect_timeout: float = 15.0
    mavsdk_port: int = 50051
    mavlink_stream_rate_hz: int | None = None

    def __post_init__(self) -> None:
        if (
            not isinstance(self.connection_string, str)
            or not self.connection_string.strip()
        ):
            raise ValueError("connection_string must be a non-empty MAVSDK endpoint")
        if not isfinite(self.telemetry_rate_hz) or self.telemetry_rate_hz <= 0:
            raise ValueError("telemetry_rate_hz must be positive and finite")
        if not isfinite(self.connect_timeout) or self.connect_timeout <= 0:
            raise ValueError("connect_timeout must be positive and finite")
        if type(self.mavsdk_port) is not int or not 1 <= self.mavsdk_port <= 65535:
            raise ValueError("mavsdk_port must be an integer from 1 to 65535")
        rate = self.mavlink_stream_rate_hz
        if rate is not None and (type(rate) is not int or not 1 <= rate <= 32767):
            raise ValueError("mavlink_stream_rate_hz must be an integer from 1 to 32767")


class Quad:
    def __init__(
        self,
        options: QuadOptions,
        *,
        logging_task: LoggingTask | None = None,
        tasks: Iterable[QuadTask] = (),
    ) -> None:
        self.options = options
        self.waypoints = WaypointSystem()
        self.logging_task = LoggingTask() if logging_task is None else logging_task
        self.tasks = tuple(tasks)

    async def run(
        self, *, duration: float | None = None, mission: Mission | None = None
    ) -> Telemetry:
        if duration is not None and (not isfinite(duration) or duration <= 0):
            raise ValueError("duration must be positive and finite")

        system = System(port=self.options.mavsdk_port)
        state = Telemetry()
        try:
            await self._connect(system)
            await self._run_tasks(QuadContext(system, state), duration, mission)
        finally:
            # MAVSDK 3.10.2 exposes this cleanup only through its destructor.
            system._stop_mavsdk_server()
        return state

    async def _connect(self, system: System) -> None:
        log.info("Connecting to %s", self.options.connection_string)
        try:
            async with asyncio.timeout(self.options.connect_timeout):
                await system.connect(system_address=self.options.connection_string)
                async with aclosing(system.core.connection_state()) as states:
                    async for state in states:
                        if state.is_connected:
                            break
                    else:
                        raise ConnectionError(
                            "MAVSDK stopped reporting connection state"
                        )
        except TimeoutError as exc:
            raise TimeoutError(
                "No MAVLink heartbeat received before the connection timeout"
            ) from exc
        log.info("MAVLink connected")

        if self.options.mavlink_stream_rate_hz is not None:
            await self._request_all_streams(system, self.options.mavlink_stream_rate_hz)
            return

        telemetry = system.telemetry
        for set_rate in (
            telemetry.set_rate_health,
            telemetry.set_rate_position,
            telemetry.set_rate_position_velocity_ned,
            telemetry.set_rate_battery,
            telemetry.set_rate_in_air,
            telemetry.set_rate_gps_info,
        ):
            try:
                async with asyncio.timeout(2):
                    await set_rate(self.options.telemetry_rate_hz)
            except (TelemetryError, TimeoutError) as exc:
                log.debug(
                    "%s could not set the telemetry rate: %s", set_rate.__name__, exc
                )

    async def _request_all_streams(self, system: System, rate: int) -> None:
        direct = system.mavlink_direct
        try:
            async with asyncio.timeout(self.options.connect_timeout):
                async with aclosing(direct.message("HEARTBEAT")) as messages:
                    async for heartbeat in messages:
                        if heartbeat.component_id == MAV_COMP_ID_AUTOPILOT1:
                            break
                    else:
                        raise ConnectionError("MAVLink heartbeat stream closed")

                await direct.send_message(
                    MavlinkMessage(
                        message_name="REQUEST_DATA_STREAM",
                        system_id=0,
                        component_id=0,
                        target_system_id=heartbeat.system_id,
                        target_component_id=heartbeat.component_id,
                        fields_json=json.dumps({
                            "target_system": heartbeat.system_id,
                            "target_component": heartbeat.component_id,
                            "req_stream_id": MAV_DATA_STREAM_ALL,
                            "req_message_rate": rate,
                            "start_stop": 1,
                        }),
                    )
                )
        except (MavlinkDirectError, TimeoutError) as exc:
            raise ConnectionError(
                f"Could not request all MAVLink streams at {rate} Hz"
            ) from exc
        log.info("Requested all MAVLink stream groups at %d Hz", rate)

    async def _run_tasks(
        self, context: QuadContext, duration: float | None, mission: Mission | None
    ) -> None:
        telemetry = context.mav_system.telemetry
        state = context.telemetry
        ready = asyncio.Event()

        def record_health(health: Health) -> None:
            state.health = health
            if (
                health.is_local_position_ok
                and health.is_global_position_ok
                and health.is_home_position_ok
            ):
                ready.set()
            else:
                ready.clear()

        async with asyncio.TaskGroup() as group:
            running = [
                group.create_task(collect(telemetry.health(), record_health)),
                group.create_task(
                    collect(
                        telemetry.position(),
                        lambda value: setattr(state, "position", value),
                    )
                ),
                group.create_task(
                    collect(
                        telemetry.position_velocity_ned(),
                        lambda value: setattr(state, "position_ned", value),
                    )
                ),
                group.create_task(
                    collect(
                        telemetry.battery(),
                        lambda value: setattr(state, "battery", value),
                    )
                ),
                group.create_task(
                    collect(
                        telemetry.gps_info(),
                        lambda value: setattr(state, "gps_info", value),
                    )
                ),
                group.create_task(
                    collect(
                        telemetry.in_air(),
                        lambda value: setattr(state, "in_air", value),
                    )
                ),
                group.create_task(
                    collect(
                        telemetry.status_text(),
                        lambda value: record_status(state, value),
                    )
                ),
                group.create_task(self.logging_task.run(context)),
                group.create_task(self.waypoints.run(context)),
            ]
            running.extend(group.create_task(task.run(context)) for task in self.tasks)
            if mission is not None:
                running.append(
                    group.create_task(self._run_mission(context, mission, ready))
                )

            try:
                if duration is None:
                    await asyncio.Future()
                else:
                    await asyncio.sleep(duration)
            finally:
                for task in running:
                    task.cancel()

    async def _run_mission(
        self, context: QuadContext, mission: Mission, ready: asyncio.Event
    ) -> None:
        try:
            async with asyncio.timeout(60):
                await ready.wait()
        except TimeoutError as exc:
            raise TimeoutError(
                "SITL did not report local, global, and home position readiness"
            ) from exc
        await mission.run(context, self.waypoints)
