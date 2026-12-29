ALTER TABLE raw_events ADD COLUMN channel TEXT NOT NULL DEFAULT 'stable';
ALTER TABLE installs RENAME TO installs_v1;
CREATE TABLE installs (
    install_id TEXT NOT NULL, channel TEXT NOT NULL,
    first_seen_day TEXT NOT NULL, last_seen_day TEXT NOT NULL,
    last_app_version TEXT NOT NULL, os TEXT NOT NULL, arch TEXT NOT NULL,
    last_at INTEGER NOT NULL DEFAULT 0,
    system_profile TEXT, environment TEXT, profile_at INTEGER, environment_at INTEGER,
    active_minutes INTEGER NOT NULL DEFAULT 0, engaged INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (install_id,channel)
) WITHOUT ROWID;
INSERT INTO installs (install_id,channel,first_seen_day,last_seen_day,last_app_version,os,arch,last_at)
SELECT install_id,'stable',first_seen_day,last_seen_day,last_app_version,os,arch,unixepoch(last_seen_day)
FROM installs_v1;
DROP TABLE installs_v1;
CREATE INDEX idx_installs_first_seen_day ON installs(first_seen_day);

ALTER TABLE daily_active RENAME TO active_v1;
CREATE TABLE daily_active (
    day TEXT NOT NULL, install_id TEXT NOT NULL, channel TEXT NOT NULL,
    app_version TEXT NOT NULL, os TEXT NOT NULL, arch TEXT NOT NULL,
    last_at INTEGER NOT NULL,
    PRIMARY KEY(day,install_id,channel)
) WITHOUT ROWID;
INSERT INTO daily_active SELECT day,install_id,'stable',app_version,os,arch,unixepoch(day) FROM active_v1;
DROP TABLE active_v1;
CREATE INDEX idx_daily_active_install_day ON daily_active(install_id,day);

CREATE TABLE excluded_installs (
    pattern TEXT PRIMARY KEY NOT NULL, note TEXT NOT NULL DEFAULT '', added_at INTEGER NOT NULL
);
CREATE TABLE install_plugins (
    install_id TEXT NOT NULL, channel TEXT NOT NULL, plugin_id TEXT NOT NULL,
    PRIMARY KEY(install_id,channel,plugin_id)
) WITHOUT ROWID;
CREATE TABLE install_milestones (
    install_id TEXT NOT NULL, channel TEXT NOT NULL, kind TEXT NOT NULL, day TEXT NOT NULL,
    PRIMARY KEY(install_id,channel,kind)
) WITHOUT ROWID;
CREATE TABLE daily_metrics (
    day TEXT NOT NULL, install_id TEXT NOT NULL, channel TEXT NOT NULL,
    kind TEXT NOT NULL, dimensions TEXT NOT NULL, n INTEGER NOT NULL,
    PRIMARY KEY(day,install_id,channel,kind,dimensions)
) WITHOUT ROWID;
INSERT INTO daily_metrics SELECT day,install_id,'stable',kind,'{}',count(*)
FROM raw_events GROUP BY day,install_id,kind;

-- Recover pre-TTL counts. A single active install makes attribution unambiguous.
WITH totals(day,kind,n) AS (
    SELECT * FROM daily_time_buckets UNION ALL SELECT * FROM daily_features
    UNION ALL SELECT * FROM daily_errors
), recovered AS (SELECT day,kind,sum(n) AS n FROM daily_metrics GROUP BY day,kind),
owners AS (SELECT day, min(install_id) AS owner FROM daily_active GROUP BY day HAVING count(*)=1)
INSERT INTO daily_metrics
SELECT day,coalesce(owner,''),'stable',kind,'{}',t.n-coalesce(r.n,0)
FROM totals t LEFT JOIN recovered r USING(day,kind) LEFT JOIN owners USING(day)
WHERE t.n>coalesce(r.n,0)
ON CONFLICT DO UPDATE SET n=n+excluded.n;

WITH lifetime AS (
    SELECT install_id,sum(iif(kind GLOB 'time_*',n,0)) AS minutes,
           max(kind IN ('agent_claude','agent_gemini','agent_chatgpt','agent_other')) AS turn
    FROM daily_metrics GROUP BY install_id
)
UPDATE installs SET active_minutes=minutes, engaged=(minutes>=3 OR turn)
FROM lifetime WHERE installs.install_id=lifetime.install_id;
PRAGMA user_version=2;
