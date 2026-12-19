use crate::repo::Repo;

/// The commit HEAD points to; `None` before the first commit.
pub(crate) fn head_oid(repo: &Repo) -> Option<String> {
    rev_parse(repo, "HEAD")
}

/// The commit a revision names (`rev-parse --verify -q <rev>^{commit}`).
pub(crate) fn rev_parse(repo: &Repo, rev: &str) -> Option<String> {
    repo.git()
        .read_only()
        .args(["rev-parse", "--verify", "-q", &format!("{rev}^{{commit}}")])
        .output_string()
        .ok()
        .map(|oid| oid.trim().to_string())
        .filter(|oid| !oid.is_empty())
}

/// The checked-out branch; `None` — a detached HEAD.
pub(crate) fn current_branch(repo: &Repo) -> Option<String> {
    repo.git()
        .read_only()
        .args(["symbolic-ref", "--short", "-q", "HEAD"])
        .output_string()
        .ok()
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty())
}

/// Whether the index has unmerged entries: files left to resolve.
pub(crate) fn has_unmerged(repo: &Repo) -> bool {
    repo.git()
        .read_only()
        .args(["ls-files", "-u", "-z"])
        .output()
        .is_ok_and(|output| !output.is_empty())
}
