# syntax=docker/dockerfile:1

FROM rust:1-slim-bookworm AS builder
WORKDIR /build

RUN apt-get update \
    && apt-get install -y --no-install-recommends pkg-config \
    && rm -rf /var/lib/apt/lists/*

COPY Cargo.toml Cargo.lock ./
COPY src ./src

RUN cargo build --release --locked

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates sqlite3 \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --create-home --home-dir /home/telemetry telemetry \
    && mkdir -p /data \
    && chown telemetry:telemetry /data

COPY --from=builder /build/target/release/flux-telemetry-server /usr/local/bin/flux-telemetry-server
COPY scripts/backup.sh /usr/local/bin/telemetry-backup.sh
RUN chmod +x /usr/local/bin/telemetry-backup.sh

USER telemetry
WORKDIR /data

ENV FLUX_TELEMETRY_BIND=127.0.0.1:8787 \
    FLUX_TELEMETRY_DB_PATH=/data/telemetry.db \
    FLUX_TELEMETRY_RAW_TTL_DAYS=90 \
    RUST_LOG=flux_telemetry_server=info

EXPOSE 8787

ENTRYPOINT ["/usr/local/bin/flux-telemetry-server"]
