-- Per-connection parameters. The store holds its mutex and a read snapshot for the whole report.
CREATE TEMP TABLE selection(channel TEXT, hide INTEGER, start TEXT, finish TEXT);
INSERT INTO selection VALUES ('stable',1,'','9999');
CREATE TEMP TABLE env_exclusions(pattern TEXT PRIMARY KEY);
CREATE TEMP VIEW exclusions AS
SELECT lower(pattern) pattern FROM excluded_installs UNION SELECT pattern FROM env_exclusions;

CREATE TEMP VIEW selected AS
SELECT i.*, 'flx-'||substr(i.install_id,1,4)||'-'||substr(i.install_id,5,4) AS short_id
FROM installs i, selection s
WHERE (s.channel='all' OR i.channel=s.channel)
AND (NOT s.hide OR (i.install_id NOT IN exclusions AND short_id NOT IN exclusions));

CREATE TEMP VIEW people AS
WITH ranked AS (
 SELECT *,row_number() OVER (PARTITION BY install_id ORDER BY last_at DESC,channel DESC) AS rank,
 min(first_seen_day) OVER w AS first_day, sum(active_minutes) OVER w AS minutes,
 max(engaged) OVER w AS was_engaged
 FROM selected WINDOW w AS (PARTITION BY install_id)
)
SELECT *, (was_engaged OR minutes>=3) AS is_engaged FROM ranked WHERE rank=1;

CREATE TEMP VIEW activity AS
SELECT a.day,a.install_id,a.app_version,a.os,a.arch,max(a.last_at) last_at
FROM daily_active a JOIN selected USING(install_id,channel)
GROUP BY a.day,a.install_id;

CREATE TEMP VIEW recent AS
SELECT p.* FROM people p, selection s WHERE EXISTS (
 SELECT 1 FROM daily_active a JOIN selected USING(install_id,channel)
 WHERE a.install_id=p.install_id AND day BETWEEN s.start AND s.finish
);

CREATE TEMP VIEW metrics AS
SELECT m.* FROM daily_metrics m,selection s
WHERE m.day BETWEEN s.start AND s.finish AND (s.channel='all' OR m.channel=s.channel)
AND (NOT s.hide OR NOT EXISTS(SELECT 1 FROM exclusions) OR
 (m.install_id<>'' AND m.install_id NOT IN exclusions AND
 'flx-'||substr(m.install_id,1,4)||'-'||substr(m.install_id,5,4) NOT IN exclusions));

CREATE TEMP VIEW funnel_steps AS
SELECT DISTINCT m.install_id,m.kind,m.day FROM install_milestones m
JOIN selected USING(install_id,channel),selection s WHERE m.day<=s.finish;

-- Beta 1 also sent the first launch of upgraded installs. Any channel seen before that day gives them away.
CREATE TEMP VIEW launches AS
SELECT p.install_id,p.is_engaged FROM people p JOIN funnel_steps f USING(install_id),selection s
WHERE f.kind='app_first_launch' GROUP BY p.install_id HAVING min(f.day)>=s.start
AND min(f.day)<=(SELECT min(i.first_seen_day) FROM installs i WHERE i.install_id=p.install_id);

CREATE TEMP VIEW minutes_by_bucket AS
SELECT day,kind bucket,sum(n) minutes FROM metrics WHERE kind GLOB 'time_*' GROUP BY day,kind;
