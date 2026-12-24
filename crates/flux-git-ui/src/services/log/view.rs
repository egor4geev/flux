//! The log's reading with git: a page of commits (of the repository, a file's history or a range of
//! its lines), a file's lines in HEAD, the user's name. Run in the log's background tasks.

use flux_git::{FileRevision, GitError, LogCommit, LogFilter, Repo};

use crate::model::log::view::{LogScope, split_revisions};

/// A page of the log (`skip`, `limit`) in the scope: the repository's commits with the filter, a
/// file's history, or the history of a range of lines (read at once, clamped to the file's lines in
/// HEAD, none when all of them are below its end); runs in `GitStore::read`'s background task.
pub(crate) fn read_page(
    repo: &Repo,
    scope: &LogScope,
    filter: &LogFilter,
    skip: usize,
    limit: usize,
) -> Result<(Vec<LogCommit>, Vec<FileRevision>), GitError> {
    match scope {
        LogScope::All => {
            flux_git::log::log(repo, filter, skip, limit).map(|commits| (commits, Vec::new()))
        }
        LogScope::File { path } => {
            flux_git::log::file_history(repo, path, skip, limit).map(split_revisions)
        }
        LogScope::Lines { path, start, end } => {
            // `git log -L` reads every revision at once.
            if skip > 0 {
                return Ok((Vec::new(), Vec::new()));
            }
            let (start, last) = (*start, lines_in_head(repo, path).unwrap_or(0));
            if start > last {
                return Ok((Vec::new(), Vec::new()));
            }
            let end = (*end).clamp(start, last);
            flux_git::log::line_history(repo, path, start, end, usize::MAX).map(split_revisions)
        }
    }
}

/// How many lines a file has in HEAD (to keep `git log -L` within it).
pub(crate) fn lines_in_head(repo: &flux_git::Repo, path: &str) -> Option<u32> {
    let text = repo
        .git()
        .read_only()
        .args(["show", &format!("HEAD:{path}")])
        .output_string()
        .ok()?;
    Some(text.lines().count().max(1) as u32)
}

/// `git config user.name` of a repository; runs in `GitStore::read`'s background task.
pub(crate) fn read_user_name(repo: &Repo) -> Result<String, GitError> {
    repo.git()
        .read_only()
        .args(["config", "user.name"])
        .output_string()
}
