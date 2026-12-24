"""Run the QuadLink node against an ArduPilot SITL endpoint."""

from __future__ import annotations

import argparse
import asyncio
import os
from dataclasses import asdict
from pathlib import Path

from ash_config import load_config
from ash_dir import DirLocator
from ash_logging import configure_logging

from .publish import DEFAULT_ZENOH_LISTEN, ZenohPublisher
from .quad import Quad, QuadOptions


def main() -> int:
    parser = argparse.ArgumentParser(
        description=__doc__, argument_default=argparse.SUPPRESS
    )
    parser.add_argument("--config", type=Path, help="YAML configuration file")
    parser.add_argument(
        "--connection",
        "--connection-string",
        dest="connection_string",
        help="MAVSDK endpoint (default: tcpout://127.0.0.1:15760)",
    )
    parser.add_argument("--telemetry-rate-hz", type=float)
    parser.add_argument(
        "--mavlink-stream-rate-hz",
        type=int,
        help="request all ArduPilot MAVLink stream groups at this rate for SITL testing",
    )
    parser.add_argument("--connect-timeout", type=float)
    parser.add_argument("--mavsdk-port", type=int, help="local MAVSDK gRPC port")
    parser.add_argument(
        "--zenoh-listen", help=f"Zenoh endpoint (default: {DEFAULT_ZENOH_LISTEN})"
    )
    parser.add_argument(
        "--zenoh",
        action=argparse.BooleanOptionalAction,
        help="publish MAVLink over Zenoh (default: enabled)",
    )
    parser.add_argument(
        "--duration", type=float, help="seconds to run after the first heartbeat"
    )
    parser.add_argument("--log-level")
    parser.add_argument("--log-file", help="append logs to this file")
    parser.add_argument(
        "--save-log",
        action=argparse.BooleanOptionalAction,
        help="save logs in the Ash logs directory",
    )
    values = vars(parser.parse_args())
    config_path = values.pop("config", os.environ.get("ASH_QUADLINK_CONFIG"))

    link_defaults = asdict(QuadOptions())
    defaults = {
        **link_defaults,
        "zenoh": True,
        "zenoh_listen": DEFAULT_ZENOH_LISTEN,
        "duration": None,
        "log_level": None,
        "log_file": None,
        "save_log": False,
    }
    try:
        config = load_config(
            config_path, defaults=defaults, env_prefix="ASH_QUADLINK_", overrides=values
        )
        if unknown := config.keys() - defaults.keys():
            raise ValueError(f"unknown QuadLink settings: {', '.join(sorted(unknown))}")
        if not isinstance(config["save_log"], bool):
            raise ValueError("save_log must be true or false")
        if not isinstance(config["zenoh"], bool):
            raise ValueError("zenoh must be true or false")
        if (
            not isinstance(config["zenoh_listen"], str)
            or not config["zenoh_listen"].strip()
        ):
            raise ValueError("zenoh_listen must be a non-empty Zenoh endpoint")
        options = QuadOptions(**{key: config[key] for key in link_defaults})
        log_file = config["log_file"]
        if log_file is None and config["save_log"]:
            log_file = DirLocator.locate().logs_dir() / "quadlink.log"
        logger = configure_logging(
            "node_quadlink", level=config["log_level"], log_file=log_file
        )
    except (OSError, TypeError, ValueError) as exc:
        parser.error(str(exc))

    try:
        tasks = [ZenohPublisher(config["zenoh_listen"])] if config["zenoh"] else []
        state = asyncio.run(Quad(options, tasks=tasks).run(duration=config["duration"]))
    except KeyboardInterrupt:
        logger.info("QuadLink stopped")
        return 130
    except (OSError, TypeError, ValueError) as exc:
        logger.error("%s", exc)
        return 1
    except ExceptionGroup:
        logger.exception("A QuadLink task failed")
        return 1
    logger.info(
        "Final telemetry | global=%s | local=%s | battery=%s | in_air=%s",
        state.position,
        state.position_ned,
        state.battery,
        state.in_air,
    )
    return 0
