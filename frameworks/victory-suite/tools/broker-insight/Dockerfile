# syntax=docker/dockerfile:1
# Build from the repository root, because the bridge uses the root Cargo workspace:
#   docker build -f frameworks/victory-suite/tools/broker-insight/Dockerfile -t broker-insight .
FROM oven/bun:1.3.14-debian AS frontend
WORKDIR /app
COPY frameworks/victory-suite/tools/broker-insight/package.json frameworks/victory-suite/tools/broker-insight/bun.lock ./
RUN bun install --frozen-lockfile
COPY frameworks/victory-suite/tools/broker-insight/index.html frameworks/victory-suite/tools/broker-insight/tsconfig.json frameworks/victory-suite/tools/broker-insight/vite.config.ts ./
COPY frameworks/victory-suite/tools/broker-insight/shared ./shared
COPY frameworks/victory-suite/tools/broker-insight/src ./src
RUN bun run build

FROM rust:1.95-bookworm AS bridge
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY common ./common
COPY frameworks ./frameworks
RUN cargo build --locked --release -p broker-insight -p vs-broker --bins

FROM debian:bookworm-slim AS demo
WORKDIR /tmp
COPY --from=bridge /app/target/release/broker_zenoh_server /app/target/release/broker_zenoh_client /usr/local/bin/
# vs-logging writes its log files under the home directory.
ENV HOME=/tmp
USER 65534:65534

FROM debian:bookworm-slim AS app
WORKDIR /app
COPY --from=bridge /app/target/release/broker-insight /usr/local/bin/
COPY --from=frontend /app/dist ./dist
ENV HOST=0.0.0.0 PORT=3030
EXPOSE 3030
USER 65534:65534
ENTRYPOINT ["broker-insight", "serve"]
