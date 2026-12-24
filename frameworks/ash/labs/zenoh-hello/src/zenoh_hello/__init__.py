"""Send a hello-world Ash packet through a local Zenoh session."""

from dataclasses import dataclass
from queue import Empty, SimpleQueue

import zenoh
from ash_packet import Packet

KEY = "ash/labs/hello"


@dataclass(frozen=True)
class Greeting:
    message: str


def main() -> None:
    received: SimpleQueue[bytes] = SimpleQueue()
    config = zenoh.Config()
    config.insert_json5("scouting/multicast/enabled", "false")

    greeting = Packet.from_value("greeting", Greeting("Hello, Zenoh!"))
    with zenoh.open(config) as session:
        with session.declare_subscriber(
            KEY, lambda sample: received.put(sample.payload.to_bytes())
        ):
            session.put(
                KEY, greeting.to_bytes(), encoding=zenoh.Encoding.APPLICATION_JSON
            )
            try:
                payload = received.get(timeout=5)
            except Empty as exc:
                raise SystemExit("Timed out waiting for the Zenoh greeting") from exc

    message = Packet.from_bytes(payload).to_model(Greeting)
    print(f"{KEY}: {message.message}")
