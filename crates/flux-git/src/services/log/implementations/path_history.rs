use crate::cli::GitError;
use crate::repo::Repo;
use crate::services::log::{FileRevision, LOG_FORMAT, parse_commit, records};
use crate::status::{FileStatus, parse_name_status};

/// The history of a file (relative path), through renames (`--follow`), newest first; a page.
pub fn file_history(
    repo: &Repo,
    path: &str,
    skip: usize,
    limit: usize,
) -> Result<Vec<FileRevision>, GitError> {
    if crate::ops::head_oid(repo).is_none() {
        return Ok(Vec::new());
    }
    let output = repo
        .git()
        .read_only()
        .literal_pathspecs()
        .args([
            "log",
            "--follow",
            "-M",
            "--name-status",
            "-z",
            "--no-show-signature",
            "--no-color",
            LOG_FORMAT,
            &format!("--skip={skip}"),
            &max_count(limit),
            "HEAD",
            "--",
            path,
        ])
        .output_string()?;
    // A commit without a file list (a merge) keeps the path of the newer one.
    let mut current = path.to_string();
    let mut revisions = Vec::new();
    for (header, files) in records(&output) {
        let Some(commit) = parse_commit(header) else {
            continue;
        };
        let change = parse_name_status(files).into_iter().next();
        let revision = match change {
            Some(change) => FileRevision {
                commit,
                path: change.path,
                orig_path: change.orig_path,
                status: change.status,
            },
            None => FileRevision {
                commit,
                path: current.clone(),
                orig_path: None,
                status: FileStatus::Modified,
            },
        };
        current = revision
            .orig_path
            .clone()
            .unwrap_or_else(|| revision.path.clone());
        revisions.push(revision);
    }
    Ok(revisions)
}

/// The commits that changed lines `start..=end` (1-based) of a file as HEAD has them
/// (`git log -L`), newest first, at most `limit`.
pub fn line_history(
    repo: &Repo,
    path: &str,
    start: u32,
    end: u32,
    limit: usize,
) -> Result<Vec<FileRevision>, GitError> {
    // `-L` always prints the patch: the file's path in each commit is read from its header.
    let output = repo
        .git()
        .read_only()
        .args([
            "log",
            "--no-show-signature",
            "--no-color",
            LOG_FORMAT,
            &max_count(limit),
            &format!("-L{start},{end}:{path}"),
            "HEAD",
        ])
        .output_string()?;
    let mut current = path.to_string();
    let mut revisions = Vec::new();
    for (header, patch) in records(&output) {
        let Some(commit) = parse_commit(header) else {
            continue;
        };
        let (mut old, mut new) = (None, None);
        for line in patch.lines() {
            if line.starts_with("@@") {
                break;
            }
            if let Some(name) = line.strip_prefix("--- ") {
                old = patch_path(name, "a/");
            } else if let Some(name) = line.strip_prefix("+++ ") {
                new = patch_path(name, "b/");
            }
        }
        let (path, orig_path, status) = match (old, new) {
            (None, Some(new)) => (new, None, FileStatus::Added),
            (Some(old), Some(new)) if old != new => (new, Some(old), FileStatus::Renamed),
            (_, Some(new)) => (new, None, FileStatus::Modified),
            (Some(old), None) => (old, None, FileStatus::Deleted),
            (None, None) => (current.clone(), None, FileStatus::Modified),
        };
        current = orig_path.clone().unwrap_or_else(|| path.clone());
        revisions.push(FileRevision {
            commit,
            path,
            orig_path,
            status,
        });
    }
    Ok(revisions)
}

/// A path from a patch header (`a/src/x.rs`, `"b/odd\tname"`); `None` — `/dev/null`.
fn patch_path(name: &str, prefix: &str) -> Option<String> {
    let name = name.trim_end();
    if name == "/dev/null" {
        return None;
    }
    let name = name
        .strip_prefix('"')
        .and_then(|name| name.strip_suffix('"'))
        .unwrap_or(name);
    Some(name.strip_prefix(prefix).unwrap_or(name).to_string())
}

/// git reads the number as a signed 32-bit one: a larger limit is no limit.
fn max_count(limit: usize) -> String {
    format!("--max-count={}", limit.min(i32::MAX as usize))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Sandbox, commit_all, git, write};

    #[test]
    fn a_limit_git_cannot_read_is_no_limit() {
        assert_eq!(max_count(5), "--max-count=5");
        assert_eq!(max_count(usize::MAX), "--max-count=2147483647");
    }

    #[test]
    fn file_history_follows_renames() {
        let sandbox = Sandbox::new();
        let repo = sandbox.repo("r");
        write(&repo, "old.txt", "one\ntwo\nthree\nfour\n");
        let added = commit_all(&repo, "Add");
        write(&repo, "other.txt", "x\n");
        commit_all(&repo, "Unrelated");
        write(&repo, "old.txt", "one\nTWO\nthree\nfour\n");
        let changed = commit_all(&repo, "Change");
        git(&repo, &["mv", "old.txt", "new.txt"]);
        let renamed = commit_all(&repo, "Rename");
        write(&repo, "new.txt", "one\nTWO\nthree\nFOUR\n");
        let last = commit_all(&repo, "Last");

        let history = file_history(&repo, "new.txt", 0, 10).unwrap();
        let oids: Vec<&str> = history.iter().map(|rev| rev.commit.oid.as_str()).collect();
        assert_eq!(oids, [&last, &renamed, &changed, &added]);
        assert_eq!(history[0].path, "new.txt");
        assert_eq!(history[0].status, FileStatus::Modified);
        assert_eq!(history[1].status, FileStatus::Renamed);
        assert_eq!(history[1].orig_path.as_deref(), Some("old.txt"));
        assert_eq!(history[2].path, "old.txt");
        assert_eq!(history[3].status, FileStatus::Added);
        let page = file_history(&repo, "new.txt", 1, 2).unwrap();
        assert_eq!(page.len(), 2);
        assert_eq!(page[0].commit.oid, renamed);
    }

    #[test]
    fn line_history_finds_the_commits_of_lines() {
        let sandbox = Sandbox::new();
        let repo = sandbox.repo("r");
        write(&repo, "old.txt", "one\ntwo\nthree\nfour\nfive\n");
        let added = commit_all(&repo, "Add");
        write(&repo, "old.txt", "one\nTWO\nthree\nfour\nfive\n");
        let second = commit_all(&repo, "Second line");
        write(&repo, "old.txt", "one\nTWO\nthree\nfour\nFIVE\n");
        commit_all(&repo, "Fifth line");
        git(&repo, &["mv", "old.txt", "new.txt"]);
        commit_all(&repo, "Rename");

        let history = line_history(&repo, "new.txt", 1, 2, 10).unwrap();
        let oids: Vec<&str> = history.iter().map(|rev| rev.commit.oid.as_str()).collect();
        assert_eq!(oids, [&second, &added]);
        assert_eq!(history[0].path, "old.txt");
        assert_eq!(history[1].status, FileStatus::Added);
        assert_eq!(history[0].commit.summary, "Second line");
    }
}
