# flux-telemetry-server

Standalone privacy-first telemetry receiver and Read API for Flux (ADR-049).

## Privacy & Security Guarantees

- Never reads, logs, or persists client IP addresses or request bodies.
- Strictly validates event payloads with `deny_unknown_fields`: only UUID v4 IDs, strict semver/`-beta.N[.N]` versions, fixed `os`/`arch` enums, and 22 fixed `kind` enums.
- Binds to loopback (`127.0.0.1:8787`) by default. Non-loopback binding requires explicit `FLUX_TELEMETRY_ALLOW_NON_LOOPBACK=1` (used only on internal Docker networks behind Caddy).
- All `/v1/stats/*` endpoints require `Authorization: Bearer <FLUX_TELEMETRY_STATS_TOKEN>` verified in constant time.
- In-memory rate limiting (global + per-`install_id`) without touching IP addresses or disk.
- SQLite in WAL mode with transactional incremental daily aggregates, 90-day TTL on raw events/dedup records, and permanent daily aggregates.

## Endpoints

- `GET /health` — liveness & SQLite check.
- `POST /v1/events` — gzip-compressed JSON batch (`Content-Encoding: gzip`, `Content-Type: application/json`, ≤ 64 KiB compressed, 1..=128 events). Deduplicated by `batch_id` (returns `202` for new batches, `200` for duplicate `batch_id`).
- `GET /v1/stats/overview?days=14` — Bearer auth. DAU/WAU/MAU, active installs by version/OS/arch, daily series, and active time buckets.
- `GET /v1/stats/features?days=14` — Bearer auth. Agent/provider usage, boards, flows, region guard, plugins, and anonymous error counts.
- `GET /v1/stats/retention?weeks=8` — Bearer auth. Weekly cohort D1/D7/D30 retention by `install_id`.

## Local Run

```sh
export PATH="/opt/homebrew/opt/rustup/bin:$PATH"
FLUX_TELEMETRY_STATS_TOKEN="local-dev-token" \
FLUX_TELEMETRY_DB_PATH="./data/telemetry.db" \
cargo run --release
```

## Backup & Manual Retention

```sh
# Online SQLite WAL backup using built-in CLI subcommand
cargo run --release -- backup --db ./data/telemetry.db --output ./backups/snapshot.db

# Or compressed rotating backup via shell script
./scripts/backup.sh ./data/telemetry.db ./backups 14

# Run TTL retention sweep immediately
cargo run --release -- prune --db ./data/telemetry.db --ttl-days 90
```

## Docker + Caddy (Local Verification)

```sh
FLUX_TELEMETRY_STATS_TOKEN="local-dev-token" docker compose up --build
```
