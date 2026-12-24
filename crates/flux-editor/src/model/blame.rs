//! The labels: the heat of age, dates, surnames.
//! Tracking annotations through edits and limiting selection history to committed lines.

use flux_core::Rope;
use flux_core::transaction::Operation;
use flux_git::BlameCommit;

use flux_base::i18n::tr;

/// How much of the accent the newest commit of a file has, how much less each older one, and the least.
const HEAT: (f32, f32, f32) = (0.2, 0.04, 0.04);

/// Each commit's share of the accent by how new it is among the file's commits: 20 % the newest, then 16 %, 12 %…, and
/// 4 % all the old ones.
pub fn heat(commits: &[BlameCommit]) -> Vec<f32> {
    let (newest, step, least) = HEAT;
    let mut times: Vec<i64> = commits.iter().map(|commit| commit.author_time).collect();
    times.sort_unstable_by(|a, b| b.cmp(a));
    times.dedup();
    let rank = |time: i64| times.iter().take_while(|&&newer| newer > time).count();
    commits
        .iter()
        .map(|commit| (newest - step * rank(commit.author_time) as f32).max(least))
        .collect()
}

/// A local time as its day, for a label: "Today", "20 Dec", "Dec 2025" in another year. Seconds since the epoch, both
/// already shifted to the local zone.
pub fn short_day(now: i64, time: i64) -> String {
    let (year, month, day) = civil_date(time.div_euclid(86_400));
    if now.div_euclid(86_400) == time.div_euclid(86_400) {
        return tr("Today").to_string();
    }
    match civil_date(now.div_euclid(86_400)).0 == year {
        true => format!("{day} {}", month_name(month)),
        false => format!("{} {year}", month_name(month)),
    }
}

/// "20 Dec 2026, 14:05" of a local time.
pub fn full_day(time: i64) -> String {
    let (year, month, day) = civil_date(time.div_euclid(86_400));
    let minutes = time.rem_euclid(86_400) / 60;
    let (hours, minutes) = (minutes / 60, minutes % 60);
    format!(
        "{day} {} {year}, {hours:02}:{minutes:02}",
        month_name(month)
    )
}

fn month_name(month: u32) -> &'static str {
    match month {
        1 => tr("Jan"),
        2 => tr("Feb"),
        3 => tr("Mar"),
        4 => tr("Apr"),
        5 => tr("May"),
        6 => tr("Jun"),
        7 => tr("Jul"),
        8 => tr("Aug"),
        9 => tr("Sep"),
        10 => tr("Oct"),
        11 => tr("Nov"),
        _ => tr("Dec"),
    }
}

/// "2026-10-09" (UTC) from seconds since the epoch.
pub fn date(seconds: i64) -> String {
    let (year, month, day) = civil_date(seconds.div_euclid(86_400));
    format!("{year:04}-{month:02}-{day:02}")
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

/// The author as the column shows them: the surname. The card has the whole name.
pub fn surname(author: &str) -> &str {
    author.split_whitespace().last().unwrap_or(author)
}

/// The commit of each line after an edit (`ops` over `old`): lines that the edit touched are not
/// committed (until git says otherwise), inserted lines are new, deleted lines go.
pub fn shift_lines(lines: &[Option<usize>], old: &Rope, ops: &[Operation]) -> Vec<Option<usize>> {
    let mut shifted = Vec::with_capacity(lines.len() + 8);
    let at = |line: usize| lines.get(line).copied().flatten();
    let mut pos = 0;
    let mut line = 0;
    // The commit of the line being put together in the new text.
    let mut current = at(0);
    for op in ops {
        match op {
            Operation::Retain(n) => {
                let end = (pos + n).min(old.len_chars());
                let breaks = old.char_to_line(end) - old.char_to_line(pos);
                for _ in 0..breaks {
                    shifted.push(current);
                    line += 1;
                    current = at(line);
                }
                pos = end;
            }
            Operation::Delete(n) => {
                let end = (pos + n).min(old.len_chars());
                line += old.char_to_line(end) - old.char_to_line(pos);
                // Whole lines deleted (from a line start to a line start): the line after them is
                // untouched.
                let at_start = |at: usize| at == 0 || old.char(at - 1) == '\n';
                current = match at_start(pos) && at_start(end) && end < old.len_chars() {
                    true => at(line),
                    false => None,
                };
                pos = end;
            }
            Operation::Insert(text) => {
                current = None;
                for _ in text.matches('\n') {
                    shifted.push(None);
                }
            }
        }
    }
    // What the operations didn't cover is kept as it was.
    let rest = old.len_chars().saturating_sub(pos);
    if rest > 0 {
        let breaks = old.char_to_line(old.len_chars()) - old.char_to_line(pos);
        for _ in 0..breaks {
            shifted.push(current);
            line += 1;
            current = at(line);
        }
    }
    shifted.push(current);
    shifted
}

/// Lines `start..=end` (1-based) cut to the file as HEAD has it (`base`; unknown — as they are);
/// `None` — none of them is there.
pub fn clamp_lines(start: u32, end: u32, base: Option<&str>) -> Option<(u32, u32)> {
    let Some(base) = base else {
        return Some((start, end));
    };
    let count = base.lines().count().max(1) as u32;
    (start <= count).then(|| (start, end.min(count)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_core::ChangeSet;

    #[test]
    fn dates_are_civil() {
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(1_791_504_000), "2026-10-09");
        assert_eq!(date(951_782_400), "2000-02-29");
        assert_eq!(
            full_day(1_791_504_000 + 14 * 3600 + 5 * 60),
            "9 Oct 2026, 14:05"
        );
    }

    #[test]
    fn a_label_has_the_day_as_short_as_it_can_be() {
        let now = 1_791_504_000 + 3600;
        assert_eq!(short_day(now, now - 3600), "Today");
        assert_eq!(short_day(now, now - 86_400), "8 Oct");
        assert_eq!(short_day(now, 1_791_504_000 - 365 * 86_400), "Oct 2025");
    }

    #[test]
    fn newer_commits_are_warmer() {
        let commit = |time| BlameCommit {
            oid: String::new(),
            author: String::new(),
            author_email: String::new(),
            author_time: time,
            summary: String::new(),
            path: String::new(),
        };
        let percent = |times: &[i64]| -> Vec<u32> {
            let commits: Vec<_> = times.iter().map(|&time| commit(time)).collect();
            let heat = heat(&commits);
            heat.iter()
                .map(|share| (share * 100.).round() as u32)
                .collect()
        };
        assert_eq!(percent(&[30, 10, 20]), [20, 12, 16]);
        // The old ones are all alike, and commits of one moment too.
        assert_eq!(percent(&[7, 6, 5, 4, 3, 2, 2]), [20, 16, 12, 8, 4, 4, 4]);
        assert_eq!(percent(&[5]), [20]);
    }

    #[test]
    fn a_label_has_the_surname() {
        assert_eq!(surname("Anna Maria Fox"), "Fox");
        assert_eq!(surname("anna"), "anna");
        assert_eq!(surname(""), "");
    }

    fn shifted(
        lines: &[Option<usize>],
        text: &str,
        change: (usize, usize, Option<&str>),
    ) -> Vec<Option<usize>> {
        let old = Rope::from_str(text);
        let (from, to, insert) = change;
        let changes =
            ChangeSet::from_changes(old.len_chars(), [(from, to, insert.map(str::to_string))]);
        shift_lines(lines, &old, changes.ops())
    }

    #[test]
    fn labels_follow_their_lines_through_edits() {
        let lines = [Some(0), Some(1), Some(2)];
        let text = "aa\nbb\ncc";
        // A new line typed at the end of the first one: it is new, the first is touched.
        assert_eq!(
            shifted(&lines, text, (2, 2, Some("\nxx"))),
            [None, None, Some(1), Some(2)]
        );
        // The second line deleted with its break.
        assert_eq!(shifted(&lines, text, (3, 6, None)), [Some(0), Some(2)]);
        // A character typed in the last line.
        assert_eq!(
            shifted(&lines, text, (7, 7, Some("z"))),
            [Some(0), Some(1), None]
        );
        // Two lines joined.
        assert_eq!(shifted(&lines, text, (2, 3, None)), [None, Some(2)]);
    }

    #[test]
    fn selection_history_stays_within_the_committed_file() {
        assert_eq!(clamp_lines(2, 9, Some("a\nb\nc\n")), Some((2, 3)));
        assert_eq!(clamp_lines(5, 9, Some("a\nb\n")), None);
        assert_eq!(clamp_lines(5, 9, None), Some((5, 9)));
    }
}
