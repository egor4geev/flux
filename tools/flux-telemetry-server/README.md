# flux-telemetry-server

Standalone Flux telemetry v2 receiver and dashboard API (ADR-049).

## Ingestion

`GET /health` checks SQLite. Send `POST /v1/events` as `application/json` with
`Content-Encoding: gzip` (64 KiB compressed, 256 KiB expanded). Direct tests can
also use plain JSON up to 256 KiB. Caddy limits all event requests to 64 KiB.
A new batch returns 202. Repeating its UUID returns 200 without incrementing counters.

The receiver accepts 1–128 events, UUID v4 identifiers, X.Y.Z or X.Y.Z-beta.N[.M]
versions, 54 event kinds, typed dimensions and optional system and environment
profiles. Only unique official plugin IDs are allowed. Unknown fields are rejected.
Omitting the schema version or channel selects v1 or stable respectively.
The service applies global and per-install memory limits without recording IPs or
logging bodies. The default listener is 127.0.0.1:8787. Compose enables non-loopback
binding only on its internal network.

## Reports

All six GET routes require `Authorization: Bearer <FLUX_TELEMETRY_STATS_TOKEN>`.
Use `channel=stable|beta|all` (default stable) and `exclude_internal=1|0|true|false`
(default true). Day windows include today in UTC and accept 1–365 days.

| Path and defaults | Results |
| --- | --- |
| /v1/stats/overview?days=30 | DAU, WAU, MAU, lifetime installs and engagement, daily activity, versions, platforms, minutes and sessions |
| /v1/stats/funnel?days=30 | Ten activation steps for installs with their first `app_first_launch` in the window, plus updates in the window |
| /v1/stats/features?days=30 | Agent, board, Git, flow, run, test, debug and error counts and daily series |
| /v1/stats/system?days=30 | Latest profiles of active installs, official plugins, startup and peak RAM |
| /v1/stats/installs?days=30&limit=100 | Active installs with short IDs and lifetime minutes, newest first, limit 1–500 |
| /v1/stats/retention?weeks=8 | ISO weekly cohorts and exact D1/D7/D30 returns, 1–52 weeks |

Channel history is independent. The all-channel view counts each UUID once and
sums its minutes. Three minutes, opening a first project, completing a first turn
or any provider turn qualifies an install as engaged.

The funnel leaves out an install that any channel saw before the day of its first
launch: it is an upgrade that an early client reported as new.
For the funnel, conversion from the previous step uses the installs that reached
both steps. Both onboarding outcomes and the first project follow first launch.
Retention rates only include installs old enough to have reached the given UTC
day. The rate is `null` if no install in the cohort is eligible.
The environment keeps the peak concurrent agent bucket across sessions per channel.
A missing `project_files_bucket` means the project has not been scanned. It is
omitted from the histogram. Upgrade the receiver before clients that omit it.

Set `FLUX_TELEMETRY_EXCLUDED_INSTALLS` to comma-separated UUID v4 or short IDs
before startup. Short IDs match the first eight hex digits, including collisions.
Invalid environment entries produce a warning and are skipped.
Database exclusions take effect on the next query and combine with environment
exclusions. The CLI lists and edits database entries only. Keep notes anonymous.

```sh
cargo run --release -- exclude --db ./data/telemetry.db --add flx-1234-abcd --note internal
cargo run --release -- exclude --db ./data/telemetry.db --list
cargo run --release -- exclude --db ./data/telemetry.db --remove flx-1234-abcd
```

## Local run

Set a random `FLUX_TELEMETRY_STATS_TOKEN` in the process environment and run
`cargo run --locked --release`. For Compose, copy .env.example to .env and set
both the stats token and an independent random hex BOARD_KEY. Run
`docker compose up --build` for localhost port 8080. For public HTTPS, set
TELEMETRY_SITE to the hostname and publish ports 80 and 443 on Caddy only.
The Caddyfile defaults to a loopback upstream outside Compose. Caddy rewrites
`GET /board/<BOARD_KEY>/<report>` to the corresponding stats path and supplies
the Bearer header for fluxFetch. Treat this URL as a secret. Both read routes
disable compression and caching. Keep proxy logs disabled.

## Storage

Back up v1 with the old binary before upgrading. Startup migrates SQLite WAL
transactionally. Existing history is stable. Raw events and batch markers expire
after 90 days by default. Per-install daily counts and milestones persist.
For already expired v1 events, the legacy global counters can only be attributed
when one install was active that day. Unattributed counts remain available in
unfiltered totals and are omitted when exclusions are active.

## Backup & Manual Retention

```sh
# Online SQLite WAL backup using built-in CLI subcommand
cargo run --release -- backup --db ./data/telemetry.db --output ./backups/snapshot.db

# Or compressed rotating backup via shell script
./scripts/backup.sh ./data/telemetry.db ./backups 14

# Run TTL retention sweep immediately
cargo run --release -- prune --db ./data/telemetry.db --ttl-days 90
```
