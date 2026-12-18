//! The labels: the shades of age, dates, short authors.

use flux_git::BlameCommit;

/// The author's name in a label is cut to this many characters.
const AUTHOR_MAX_CHARS: usize = 16;

/// The oldest commit of a file gets this share of the newest one's shade.
pub(in crate::editor::ui::blame) const OLDEST_SHADE: f32 = 0.12;

/// Each commit's shade by how new it is among the file's commits: the newest 1, the oldest
/// [`OLDEST_SHADE`].
pub(in crate::editor::ui::blame) fn shades(commits: &[BlameCommit]) -> Vec<f32> {
    let mut times: Vec<i64> = commits.iter().map(|commit| commit.author_time).collect();
    times.sort_unstable();
    times.dedup();
    let steps = times.len().saturating_sub(1).max(1) as f32;
    commits
        .iter()
        .map(|commit| {
            let rank = times.partition_point(|&time| time < commit.author_time) as f32;
            OLDEST_SHADE + (1. - OLDEST_SHADE) * rank / steps
        })
        .collect()
}

/// "2026-10-09" (UTC) from seconds since the epoch.
pub(crate) fn date(seconds: i64) -> String {
    let (year, month, day) = civil_date(seconds.div_euclid(86_400));
    format!("{year:04}-{month:02}-{day:02}")
}

/// "2026-10-09 14:05" (UTC).
pub(in crate::editor::ui::blame) fn date_time(seconds: i64) -> String {
    let minutes = seconds.rem_euclid(86_400) / 60;
    format!("{} {:02}:{:02}", date(seconds), minutes / 60, minutes % 60)
}

/// Year, month, day of a day number since 1970-01-01 (Howard Hinnant's `civil_from_days`).
fn civil_date(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// The author as the column shows them: the name, cut with "…" when long.
pub(in crate::editor::ui::blame) fn short_author(author: &str) -> String {
    let author = author.trim();
    if author.chars().count() <= AUTHOR_MAX_CHARS {
        return author.to_string();
    }
    let mut short: String = author.chars().take(AUTHOR_MAX_CHARS - 1).collect();
    short.push('…');
    short
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_civil() {
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(1_791_504_000), "2026-10-09");
        assert_eq!(date(951_782_400), "2000-02-29");
        assert_eq!(
            date_time(1_791_504_000 + 14 * 3600 + 5 * 60),
            "2026-10-09 14:05"
        );
    }

    #[test]
    fn newer_commits_are_brighter() {
        let commit = |time| BlameCommit {
            oid: String::new(),
            author: String::new(),
            author_email: String::new(),
            author_time: time,
            summary: String::new(),
            path: String::new(),
        };
        let shades = shades(&[commit(30), commit(10), commit(20)]);
        assert_eq!(shades[0], 1.);
        assert_eq!(shades[1], OLDEST_SHADE);
        assert!(shades[2] > shades[1] && shades[2] < shades[0]);
    }

    #[test]
    fn long_authors_are_cut() {
        assert_eq!(short_author("Egor"), "Egor");
        assert_eq!(
            short_author("Someone With A Long Name").chars().count(),
            AUTHOR_MAX_CHARS
        );
    }
}
