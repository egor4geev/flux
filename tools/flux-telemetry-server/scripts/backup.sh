#!/usr/bin/env sh
# Safe online SQLite WAL backup script with gzip compression and rotation.
# Usage: ./scripts/backup.sh [db_path] [backup_dir] [keep_count]

set -eu

DB_PATH="${1:-${FLUX_TELEMETRY_DB_PATH:-./data/telemetry.db}}"
BACKUP_DIR="${2:-./backups}"
KEEP_COUNT="${3:-14}"

if [ ! -f "$DB_PATH" ]; then
    echo "error: database file not found: $DB_PATH" >&2
    exit 1
fi

mkdir -p "$BACKUP_DIR"

TIMESTAMP="$(date -u +%Y%m%dT%H%M%SZ)"
TMP_DB="$BACKUP_DIR/telemetry-${TIMESTAMP}.db.tmp"
OUT_GZ="$BACKUP_DIR/telemetry-${TIMESTAMP}.db.gz"

cleanup() {
    rm -f "$TMP_DB"
}
trap cleanup EXIT

if command -v flux-telemetry-server >/dev/null 2>&1; then
    flux-telemetry-server backup --db "$DB_PATH" --output "$TMP_DB"
elif command -v sqlite3 >/dev/null 2>&1; then
    sqlite3 "$DB_PATH" ".timeout 5000" ".backup '$TMP_DB'"
else
    echo "error: neither flux-telemetry-server nor sqlite3 found in PATH" >&2
    exit 1
fi

gzip -9 -c "$TMP_DB" > "$OUT_GZ"
rm -f "$TMP_DB"

# Verify archive integrity before pruning older backups.
gzip -t "$OUT_GZ"

# Retain only the newest KEEP_COUNT backups.
OLD_FILES="$(ls -1t "$BACKUP_DIR"/telemetry-*.db.gz 2>/dev/null | awk "NR > ${KEEP_COUNT}")"
if [ -n "$OLD_FILES" ]; then
    printf '%s\n' "$OLD_FILES" | while IFS= read -r old_file; do
        rm -f "$old_file"
    done
fi

echo "backup created: $OUT_GZ"
