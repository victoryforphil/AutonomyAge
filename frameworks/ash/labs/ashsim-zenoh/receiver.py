"""Print what Unreal publishes, and optionally send it one JSON message."""

import argparse
import json
import time

import zenoh
from ashsim_peer import add_endpoint_arguments, open_session


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    add_endpoint_arguments(parser)
    parser.add_argument("--key", default="ash/sim/demo")
    parser.add_argument("--send", metavar="JSON", help="publish this to ash/sim/in once Unreal subscribes")
    parser.add_argument("--duration", type=float, default=0, help="seconds to run; 0 runs until Ctrl+C")
    args = parser.parse_args()

    def show(sample: zenoh.Sample) -> None:
        print(f"{sample.key_expr} [{sample.encoding}] {sample.payload.to_string()}", flush=True)

    with open_session(args.connect, args.listen) as session:
        session.declare_subscriber(args.key, show)
        publisher = session.declare_publisher("ash/sim/in", encoding=zenoh.Encoding.APPLICATION_JSON)
        pending = args.send
        deadline = time.monotonic() + args.duration if args.duration else None
        try:
            while deadline is None or time.monotonic() < deadline:
                if pending is not None and publisher.matching_status.matching:
                    json.loads(pending)
                    publisher.put(pending)
                    pending = None
                time.sleep(0.1)
        except KeyboardInterrupt:
            pass


if __name__ == "__main__":
    main()
