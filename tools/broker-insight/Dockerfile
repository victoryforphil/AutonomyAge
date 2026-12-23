# syntax=docker/dockerfile:1
# Build from the repository root, because the bridge depends on libs/:
#   docker build -f tools/broker-insight/Dockerfile -t broker-insight .
FROM oven/bun:1.3.14-debian AS frontend
WORKDIR /app
COPY tools/broker-insight/package.json tools/broker-insight/bun.lock ./
RUN bun install --frozen-lockfile
COPY tools/broker-insight/index.html tools/broker-insight/tsconfig.json tools/broker-insight/vite.config.ts ./
COPY tools/broker-insight/shared ./shared
COPY tools/broker-insight/src ./src
RUN bun run build

FROM rust:1.95-bookworm AS bridge
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY labs ./labs
COPY libs ./libs
COPY tools/broker-insight/bridge ./tools/broker-insight/bridge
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
