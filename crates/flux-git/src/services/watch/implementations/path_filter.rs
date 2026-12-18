use std::path::Path;

/// Whether a change inside the git directory matters to the status or HEAD.
pub(in crate::services::watch) fn relevant_git_path(rest: &Path) -> bool {
    let rest = rest.to_string_lossy();
    if rest.ends_with(".lock") || rest.starts_with("flux-index") {
        return false;
    }
    matches!(
        rest.as_ref(),
        "HEAD"
            | "index"
            | "packed-refs"
            | "config"
            | "MERGE_HEAD"
            | "CHERRY_PICK_HEAD"
            | "REVERT_HEAD"
            | "BISECT_LOG"
    ) || rest.starts_with("refs/")
        || rest.starts_with("rebase-merge")
        || rest.starts_with("rebase-apply")
}
