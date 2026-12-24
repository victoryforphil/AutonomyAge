ARG ARDUPILOT_REV=2a3dc4b7bf2507120f7378a7b2fde73185e0c325

FROM ubuntu:22.04 AS build
ARG ARDUPILOT_REV

RUN apt-get update && apt-get install -y --no-install-recommends \
    build-essential ca-certificates git pkg-config python3 python3-empy \
    python3-future python3-lxml python3-pexpect python3-setuptools \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /ardupilot
# ArduCopter 4.5.7
RUN git init --quiet . \
    && git remote add origin https://github.com/ArduPilot/ardupilot.git \
    && git fetch --depth 1 origin "$ARDUPILOT_REV" \
    && git -c advice.detachedHead=false checkout FETCH_HEAD \
    && git submodule update --init --recursive --depth 1 --jobs 8

RUN ./waf configure --board sitl --no-submodule-update \
    && ./waf copter -j 8

FROM ubuntu:22.04
ARG ARDUPILOT_REV

LABEL org.opencontainers.image.licenses="GPL-3.0-or-later" \
      io.autonomyage.ardupilot.source="https://github.com/ArduPilot/ardupilot/tree/${ARDUPILOT_REV}"

RUN apt-get update && apt-get install -y --no-install-recommends libstdc++6 \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --create-home sitl

COPY --from=build /ardupilot/build/sitl/bin/arducopter /usr/local/bin/arducopter
COPY --from=build /ardupilot/Tools/autotest/default_params/copter.parm /opt/ardupilot/copter.parm
COPY --from=build /ardupilot/COPYING.txt /usr/share/doc/ardupilot-sitl/COPYING

USER sitl
WORKDIR /home/sitl
EXPOSE 5760/tcp

ENTRYPOINT ["arducopter", "-S", "-w", "--model", "+", "--defaults", "/opt/ardupilot/copter.parm", "--serial0", "tcp:5760"]
