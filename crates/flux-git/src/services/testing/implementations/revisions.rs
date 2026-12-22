use crate::cli::GitCommand;
use crate::repo::Repo;
use crate::services::testing::git;

/// Commits everything; returns the commit.
pub(crate) fn commit_all(repo: &Repo, message: &str) -> String {
    git(repo, &["add", "-A"]);
    git(repo, &["commit", "-q", "-m", message]);
    head(repo)
}

pub(crate) fn head(repo: &Repo) -> String {
    git(repo, &["rev-parse", "HEAD"]).trim().to_string()
}

/// The commit a revision names.
pub(crate) fn oid(repo: &Repo, rev: &str) -> String {
    git(repo, &["rev-parse", rev]).trim().to_string()
}

/// The branch HEAD is on ("" — detached).
pub(crate) fn branch(repo: &Repo) -> String {
    GitCommand::new(&repo.work_dir)
        .args(["symbolic-ref", "--short", "-q", "HEAD"])
        .output_string()
        .map(|name| name.trim().to_string())
        .unwrap_or_default()
}
