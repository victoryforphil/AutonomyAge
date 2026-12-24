"""Publish MAVLink messages from the existing QuadLink connection."""

import json
import logging
from contextlib import aclosing
from dataclasses import dataclass

import zenoh
from ash_packet import Packet
from mavsdk.mavlink_direct import MavlinkMessage

from .tasks import QuadContext

log = logging.getLogger(__name__)

DEFAULT_ZENOH_LISTEN = "tcp/127.0.0.1:7447"


def mavlink_packet(message: MavlinkMessage) -> tuple[str, bytes]:
    fields = json.loads(message.fields_json, parse_constant=lambda _: None)
    if not isinstance(fields, dict):
        raise ValueError("MAVLink fields must be a JSON object")
    packet = Packet.from_value(
        message.message_name,
        {
            "system_id": message.system_id,
            "component_id": message.component_id,
            "fields": fields,
        },
    )
    key = f"ash/mavlink/{message.system_id}/{message.component_id}/{packet.kind}"
    return key, packet.to_bytes()


@dataclass(frozen=True)
class ZenohPublisher:
    listen: str = DEFAULT_ZENOH_LISTEN

    async def run(self, context: QuadContext) -> None:
        config = zenoh.Config()
        config.insert_json5("scouting/multicast/enabled", "false")
        config.insert_json5("listen/endpoints", json.dumps([self.listen]))
        messages = context.mav_system.mavlink_direct.message("")

        with zenoh.open(config) as session:
            log.info("Publishing MAVLink JSON on ash/mavlink/** via %s", self.listen)
            async with aclosing(messages):
                async for message in messages:
                    try:
                        key, payload = mavlink_packet(message)
                    except (TypeError, ValueError) as exc:
                        log.debug("Skipping MAVLink %s: %s", message.message_name, exc)
                        continue
                    session.put(
                        key,
                        payload,
                        encoding=zenoh.Encoding.APPLICATION_JSON,
                        congestion_control=zenoh.CongestionControl.DROP,
                    )
            raise ConnectionError("MAVLink message stream closed")
