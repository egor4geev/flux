//! Update Project's report: a line of what came in, the lines of a notification.

use crate::i18n::{trf, trn};

/// A notification lists at most this many lines (refs fetched, repositories updated).
const MAX_SUMMARY_LINES: usize = 6;

/// "5 files updated in 3 commits".
pub(in crate::git) fn updated_line(files: u32, commits: u32) -> String {
    format!(
        "{} {}",
        trn(files as usize, "{n} file updated", "{n} files updated"),
        trn(commits as usize, "in {n} commit", "in {n} commits")
    )
}

/// Lines of a notification: at most a few, then "and N more".
pub(in crate::git) fn summary_body(lines: &[String]) -> Option<String> {
    if lines.is_empty() {
        return None;
    }
    let mut shown: Vec<String> = lines.iter().take(MAX_SUMMARY_LINES).cloned().collect();
    if lines.len() > MAX_SUMMARY_LINES {
        shown.push(trf("and {0} more", &[&(lines.len() - MAX_SUMMARY_LINES)]));
    }
    Some(shown.join("\n"))
}
