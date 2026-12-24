"""Shared Zenoh peer settings for the AshSim lab scripts."""

import json

import zenoh

QUADLINK = "tcp/127.0.0.1:7447"


def open_session(connect: str | None, listen: str) -> zenoh.Session:
    config = zenoh.Config()
    config.insert_json5("mode", '"peer"')
    config.insert_json5("scouting/multicast/enabled", "false")
    config.insert_json5("connect/endpoints", json.dumps([connect] if connect else []))
    config.insert_json5("listen/endpoints", json.dumps([listen]))
    return zenoh.open(config)


def add_endpoint_arguments(parser) -> None:
    parser.add_argument(
        "--connect",
        default=QUADLINK,
        help="endpoint to dial (default: QuadLink's listener); pass an empty string to only listen",
    )
    parser.add_argument(
        "--listen",
        default="tcp/127.0.0.1:0",
        help=f"endpoint to accept peers on; use {QUADLINK} with --connect '' when QuadLink is not running",
    )
