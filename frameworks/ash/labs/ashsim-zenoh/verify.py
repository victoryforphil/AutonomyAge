"""Drive the running AshZenoh demo Blueprint from Python and check what comes back.

Start the demo level (PIE, -game or a packaged build) before or shortly after this script.
Exits non-zero if any check fails.
"""

import argparse
import json
import queue
import sys
import time

import zenoh
from ashsim_peer import add_endpoint_arguments, open_session

DOCUMENT = {
    "text": 'héllo 世界 🚀 "quoted" \\ \n tab\t',
    "items": [{"name": "first"}, {"name": "second", "values": [1, 2.5, -3]}],
    "nested": {"deeper": {"flag": True, "count": 3, "empty": {}, "none": None}},
    "nothing": None,
    "samples": [0.5, 1.5, 2.5, -4.0],
}
INVALID = [
    b"{not json",
    b'{"a": NaN}',
    b'{"a": 1} trailing',
    b'{"a": "\xff\xfe"}',
    b"",
    b"[1, 2, 3]",  # valid JSON, but the demo expects an object
]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    add_endpoint_arguments(parser)
    parser.add_argument("--timeout", type=float, default=90, help="seconds to wait for the demo")
    parser.add_argument("--heartbeats", type=int, default=2, help="heartbeat summaries to require")
    parser.add_argument(
        "--synthetic",
        action="store_true",
        help="publish a QuadLink-shaped HEARTBEAT here instead of relying on SITL and QuadLink",
    )
    parser.add_argument("--reconnects", type=int, default=3, help="Close/Open cycles to request")
    args = parser.parse_args()

    inbox: queue.Queue[tuple[str, dict]] = queue.Queue()
    failures: list[str] = []

    def receive(sample: zenoh.Sample) -> None:
        inbox.put((str(sample.encoding), json.loads(sample.payload.to_string())))

    def check(condition: bool, name: str, detail: object = "") -> None:
        print(f"{'PASS' if condition else 'FAIL'}  {name}  {detail}", flush=True)
        if not condition:
            failures.append(name)

    with open_session(args.connect, args.listen) as session:
        session.declare_subscriber("ash/sim/demo", receive)
        publisher = session.declare_publisher("ash/sim/in", encoding=zenoh.Encoding.APPLICATION_JSON)

        def expect(kind: str, timeout: float = 10) -> tuple[str, dict] | None:
            deadline = time.monotonic() + timeout
            while (remaining := deadline - time.monotonic()) > 0:
                try:
                    encoding, message = inbox.get(timeout=remaining)
                except queue.Empty:
                    break
                if message.get("kind") == kind:
                    return encoding, message
            return None

        # Zenoh does not queue for peers that are still connecting, so retry until the echo
        # returns. Publisher matching cannot tell: Broker Insight may subscribe the same key.
        def echoes(document: dict, timeout: float) -> bool:
            deadline = time.monotonic() + timeout
            while time.monotonic() < deadline:
                publisher.put(json.dumps(document))
                echo = expect("echo", timeout=0.5)
                if echo is not None and echo[1]["payload"] == document:
                    return True
            return False

        def peers() -> set[str]:
            return {str(zid) for zid in session.info.peers_zid()}

        if not echoes({"probe": True}, args.timeout):
            check(False, "Unreal answers on ash/sim/in")
            return 1
        check(True, "Unreal answers on ash/sim/in")
        time.sleep(1)  # let late probe echoes arrive, then discard them
        while not inbox.empty():
            inbox.get()

        publisher.put(json.dumps(DOCUMENT, ensure_ascii=False))
        echoed = expect("echo")
        check(echoed is not None, "Python -> Unreal -> Python echo")
        if echoed:
            encoding, echo = echoed
            check(encoding == "application/json", "outbound encoding", encoding)
            check(echo["payload"] == DOCUMENT, "nested object, arrays, null and Unicode round-trip", json.dumps(echo, ensure_ascii=False))
            check(echo["text"] == DOCUMENT["text"], "Try Get JSON String with Unicode")
            check(echo["first_item"] == "first", "path through an array", echo["first_item"])
            check(echo["nested"] == DOCUMENT["nested"]["deeper"], "Try Get JSON Object")
            check(echo["missing_is_null"] is True, "Is JSON Null")
            check(echo["sample_count"] == 4 and echo["samples"] == DOCUMENT["samples"], "Epic Get/Set Field with an array")
            check(echo["sample_max"] == 2.5, "Get Field array feeding a typed Blueprint node", echo["sample_max"])
            check("explicit_null" in echo and echo["explicit_null"] is None, "Set JSON Null")

        for payload in INVALID:
            publisher.put(payload)
        time.sleep(1)
        check(inbox.empty() or all(m.get("kind") != "echo" for _, m in list(inbox.queue)), "invalid payloads are not echoed")
        publisher.put(json.dumps({"after": "invalid"}))
        after = expect("echo")
        check(after is not None and after[1]["payload"] == {"after": "invalid"}, "delivery continues after invalid payloads")

        if args.synthetic:
            mavlink = session.declare_publisher("ash/mavlink/9/1/HEARTBEAT", encoding=zenoh.Encoding.APPLICATION_JSON)
        seen = []
        for _ in range(args.heartbeats):
            if args.synthetic:
                fields = {"type": 2, "autopilot": 3, "base_mode": 81, "system_status": 3}
                mavlink.put(json.dumps({"kind": "HEARTBEAT", "payload": {"system_id": 9, "component_id": 1, "fields": fields}}))
            heartbeat = expect("heartbeat_seen", timeout=15)
            if heartbeat:
                seen.append(heartbeat[1]["payload"])
        source = "synthetic" if args.synthetic else "live"
        check(len(seen) == args.heartbeats, f"{source} HEARTBEAT decoded by the Blueprint", seen[:2])

        for cycle in range(1, args.reconnects + 1):
            before = peers()
            publisher.put(json.dumps({"command": "reconnect"}))
            # The reopened session is a new Zenoh peer, so a new ID must replace an old one.
            deadline = time.monotonic() + 20
            while time.monotonic() < deadline and not (peers() - before and before - peers()):
                time.sleep(0.05)
            reopened = bool(peers() - before and before - peers())
            check(reopened and echoes({"cycle": cycle}, 10), f"Close/Open cycle {cycle}: new peer and echo")

    print(f"{len(failures)} failed", flush=True)
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
